pub(super) mod export;

use super::{DisplaySettings, Game, Message, Mode};
use crate::locale::{Language, LocalizedText};
use caro_iced::{
    board::{Board, MAX_SIZE, MIN_SIZE, N, Side},
    engine,
};
use iced::Task;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

#[derive(Serialize, Deserialize)]
struct Record {
    #[serde(default)]
    started_at: Option<std::time::SystemTime>,
    #[serde(default)]
    name: String,
    version: u8,
    // Version 1 positions always use a stride of 15. Older clients must reject
    // a different stride instead of silently interpreting moves on a 15×15 board.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    board_size: Option<usize>,
    moves: Vec<usize>,
    mode: Mode,
    human_is_x: bool,
    depth: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SavedGame {
    path: PathBuf,
    name: String,
    modified: std::time::SystemTime,
    played: std::time::SystemTime,
    board_size: usize,
    moves: usize,
}

fn utc_date(time: std::time::SystemTime, language: Language) -> String {
    let seconds = time
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let Some((year, month, day)) = crate::utc_date::calendar_date(seconds) else {
        return language
            .choose("Ngày không xác định", "Unknown date")
            .into();
    };
    let date = match language {
        Language::Vi => format!("{day:02}/{month:02}/{year}"),
        Language::En => format!("{year}-{month:02}-{day:02}"),
    };
    format!(
        "{date} {:02}:{:02} UTC",
        seconds / 3600 % 24,
        seconds / 60 % 60
    )
}

impl SavedGame {
    pub(super) fn title(&self, language: Language) -> String {
        let name = if self.name.is_empty() {
            language.choose("Ván đã lưu (1.1)", "Saved game (1.1)")
        } else {
            &self.name
        };
        if self.is_autosave() {
            format!("{name} ({})", language.choose("tự lưu", "autosave"))
        } else {
            name.to_owned()
        }
    }

    pub(super) fn details(&self, language: Language) -> String {
        format!(
            "{} · {size}×{size} · {} {}",
            utc_date(self.played, language),
            self.moves,
            language.choose("nước", if self.moves == 1 { "move" } else { "moves" }),
            size = self.board_size,
        )
    }

    fn is_autosave(&self) -> bool {
        self.path
            .file_name()
            .and_then(|p| p.to_str())
            .is_some_and(|name| name.starts_with("auto-"))
    }
}

fn unique_suffix() -> String {
    static NEXT_SAVE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let stamp = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = NEXT_SAVE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{stamp}-{}-{sequence}", std::process::id())
}

fn saved_summary(path: PathBuf) -> io::Result<SavedGame> {
    let mut file = fs::File::open(&path)?;
    let metadata = file.metadata()?;
    let modified = metadata.modified()?;
    let (record, moves) = if path.extension().is_some_and(|e| e == "caro") {
        // Read only the fixed prefix and UTF-8 title, even for long matches.
        Record::read_header(&mut file, metadata.len())?
    } else {
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let record: Record = serde_json::from_slice(&bytes)?;
        let count = record.moves.len();
        (record, count)
    };
    let board_size = record.size()?;
    Ok(SavedGame {
        path,
        name: record.name,
        modified,
        played: record.started_at.unwrap_or(modified),
        board_size,
        moves,
    })
}

fn library(legacy: &Path) -> io::Result<Vec<SavedGame>> {
    let mut saves = Vec::new();
    if let Ok(save) = saved_summary(legacy.to_owned()) {
        saves.push(save);
    }
    match fs::read_dir(legacy.with_file_name("games")) {
        Ok(files) => {
            for file in files {
                let path = file?.path();
                if path.extension().is_some_and(|e| e == "json" || e == "caro")
                    && let Ok(save) = saved_summary(path)
                {
                    saves.push(save);
                }
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    saves.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| b.path.cmp(&a.path))
    });
    Ok(saves)
}

fn path() -> io::Result<PathBuf> {
    DisplaySettings::path()
        .map(|p| p.with_file_name("game.json"))
        .ok_or_else(|| {
            io::Error::other(LocalizedText::new(
                "Thiếu thư mục cấu hình",
                "Configuration directory unavailable",
            ))
        })
}

// .caro v1/v2, little endian: magic+version (5), side length, flags, depth,
// title byte length (2), move count (2), Unix seconds (8) and nanoseconds (4).
// After the UTF-8 title, v1 stores row-major indices and v2 stores empty-cell ranks.
const MAGIC: &[u8; 5] = b"CARO\x01";
const RANKED_MAGIC: &[u8; 5] = b"CARO\x02";
const HEADER_LEN: usize = 24;
const HUMAN_X: u8 = 4;
const HAS_TIME: u8 = 8;
const MAX_NAME_BYTES: usize = 80 * 4;

fn invalid_save() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        LocalizedText::new("Định dạng ván không hợp lệ", "Invalid saved-game format"),
    )
}

fn bits_per_move(size: usize) -> usize {
    (size * size - 1).ilog2() as usize + 1
}

fn packed_len(size: usize, moves: usize) -> usize {
    (bits_per_move(size) * moves).div_ceil(8)
}

// A rank identifies one of the remaining empty cells. For each power-of-two
// boundary reached, subsequent ranks need one fewer bit; the last needs zero.
fn rank_width(remaining: usize) -> usize {
    (usize::BITS - (remaining - 1).leading_zeros()) as usize
}

fn ranked_len(size: usize, count: usize) -> usize {
    let mut remaining = size * size;
    let stop = remaining - count;
    let mut bits = 0;
    while remaining > stop && remaining > 1 {
        let width = rank_width(remaining);
        let next = stop.max(1 << (width - 1));
        bits += (remaining - next) * width;
        remaining = next;
    }
    bits.div_ceil(8)
}

impl Record {
    fn size(&self) -> io::Result<usize> {
        match (self.version, self.board_size) {
            (1, None) => Ok(N),
            (2, Some(size @ MIN_SIZE..=MAX_SIZE)) => Ok(size),
            _ => Err(io::Error::other(LocalizedText::new(
                "Kích thước bàn cờ hoặc phiên bản không hợp lệ",
                "Invalid board size or saved-game version",
            ))),
        }
    }

    fn from_game(game: &Game) -> Self {
        let size = game.board.size();
        Self {
            started_at: Some(game.started_at),
            name: if game.save_name.trim().is_empty() {
                game.display.language.choose("Ván Caro", "Caro game").into()
            } else {
                game.save_name.trim().into()
            },
            version: if size == N { 1 } else { 2 },
            board_size: (size != N).then_some(size),
            moves: game.history.iter().map(|m| m.0).collect(),
            human_is_x: game.human == Side::X,
            mode: game.mode,
            depth: game.max_depth,
        }
    }

    fn encode(&self) -> io::Result<Vec<u8>> {
        let size = self.size()?;
        let count = self.moves.len();
        if count > size * size {
            return Err(invalid_save());
        }
        self.encode_moves(ranked_len(size, count) < packed_len(size, count))
    }

    fn encode_moves(&self, ranked: bool) -> io::Result<Vec<u8>> {
        let size = self.size()?;
        if self.name.len() > MAX_NAME_BYTES
            || self.moves.len() > size * size
            || !(1..=engine::MAX_DEPTH).contains(&self.depth)
        {
            return Err(invalid_save());
        }
        let mode = match self.mode {
            Mode::Engine => 0,
            Mode::AiProvider => 1,
            Mode::TwoPlayers => 2,
        };
        let flags = mode
            | (u8::from(self.human_is_x) * HUMAN_X)
            | (u8::from(self.started_at.is_some()) * HAS_TIME);
        let stamp = self
            .started_at
            .unwrap_or(UNIX_EPOCH)
            .duration_since(UNIX_EPOCH)
            .map_err(|_| invalid_save())?;
        let width = bits_per_move(size);
        let payload_len = if ranked {
            ranked_len(size, self.moves.len())
        } else {
            packed_len(size, self.moves.len())
        };
        let mut bytes = Vec::with_capacity(HEADER_LEN + self.name.len() + payload_len);
        bytes.extend_from_slice(if ranked { RANKED_MAGIC } else { MAGIC });
        bytes.extend_from_slice(&[size as u8, flags, self.depth]);
        bytes.extend_from_slice(&(self.name.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&(self.moves.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&stamp.as_secs().to_le_bytes());
        bytes.extend_from_slice(&stamp.subsec_nanos().to_le_bytes());
        bytes.extend_from_slice(self.name.as_bytes());
        // Write low bits first. Unused high bits of the last byte are zero.
        let (mut buffer, mut bits) = (0u32, 0);
        let area = size * size;
        let mut empty: Vec<u16> = if ranked {
            (0..area as u16).collect()
        } else {
            Vec::new()
        };
        let mut slots = empty.clone();
        for &p in &self.moves {
            if p >= size * size {
                return Err(invalid_save());
            }
            let (value, move_bits) = if ranked {
                let slot = usize::from(slots[p]);
                let remaining = empty.len();
                if empty.get(slot) != Some(&(p as u16)) {
                    return Err(invalid_save());
                }
                // Fill the vacated slot with the last empty cell. The decoder
                // performs the same swap, so both maps stay in lockstep.
                empty.swap_remove(slot);
                if let Some(&moved) = empty.get(slot) {
                    slots[usize::from(moved)] = slot as u16;
                }
                (slot, rank_width(remaining))
            } else {
                (p, width)
            };
            buffer |= (value as u32) << bits;
            bits += move_bits;
            while bits >= 8 {
                bytes.push(buffer as u8);
                buffer >>= 8;
                bits -= 8;
            }
        }
        if bits != 0 {
            bytes.push(buffer as u8);
        }
        Ok(bytes)
    }

    fn read_header(reader: &mut impl Read, file_len: u64) -> io::Result<(Self, usize)> {
        let mut header = [0; HEADER_LEN];
        reader.read_exact(&mut header)?;
        let size = usize::from(header[5]);
        let flags = header[6];
        let depth = header[7];
        let name_len = u16::from_le_bytes([header[8], header[9]]) as usize;
        let count = u16::from_le_bytes([header[10], header[11]]) as usize;
        let secs = u64::from_le_bytes(header[12..20].try_into().unwrap());
        let nanos = u32::from_le_bytes(header[20..24].try_into().unwrap());
        let ranked = header.starts_with(RANKED_MAGIC);
        if !(ranked || header.starts_with(MAGIC))
            || !(MIN_SIZE..=MAX_SIZE).contains(&size)
            || flags & !(3 | HUMAN_X | HAS_TIME) != 0
            || !(1..=engine::MAX_DEPTH).contains(&depth)
            || name_len > MAX_NAME_BYTES
            || count > size * size
            || file_len
                != (HEADER_LEN
                    + name_len
                    + if ranked {
                        ranked_len(size, count)
                    } else {
                        packed_len(size, count)
                    }) as u64
            || nanos >= 1_000_000_000
        {
            return Err(invalid_save());
        }
        let mode = match flags & 3 {
            0 => Mode::Engine,
            1 => Mode::AiProvider,
            2 => Mode::TwoPlayers,
            _ => return Err(invalid_save()),
        };
        let started_at = if flags & HAS_TIME != 0 {
            Some(
                UNIX_EPOCH
                    .checked_add(Duration::new(secs, nanos))
                    .ok_or_else(invalid_save)?,
            )
        } else if secs == 0 && nanos == 0 {
            None
        } else {
            return Err(invalid_save());
        };
        let mut name = vec![0; name_len];
        reader.read_exact(&mut name)?;
        Ok((
            Self {
                started_at,
                name: String::from_utf8(name).map_err(|_| invalid_save())?,
                version: 2,
                board_size: Some(size),
                moves: Vec::new(),
                mode,
                human_is_x: flags & HUMAN_X != 0,
                depth,
            },
            count,
        ))
    }

    fn decode(bytes: &[u8]) -> io::Result<Self> {
        let mut payload = bytes;
        let (mut record, count) = Self::read_header(&mut payload, bytes.len() as u64)?;
        let size = record.size()?;
        record.moves.reserve_exact(count);
        let width = bits_per_move(size);
        let ranked = bytes.starts_with(RANKED_MAGIC);
        let mut empty: Vec<u16> = if ranked {
            (0..(size * size) as u16).collect()
        } else {
            Vec::new()
        };
        let (mut buffer, mut bits) = (0u32, 0);
        let mut bytes = payload.iter();
        for _ in 0..count {
            let width = if ranked {
                rank_width(empty.len())
            } else {
                width
            };
            let mask = (1u32 << width) - 1;
            while bits < width {
                buffer |= u32::from(*bytes.next().ok_or_else(invalid_save)?) << bits;
                bits += 8;
            }
            let p = (buffer & mask) as usize;
            buffer >>= width;
            bits -= width;
            if p >= size * size {
                return Err(invalid_save());
            }
            let cell = if ranked {
                if p >= empty.len() {
                    return Err(invalid_save());
                }
                usize::from(empty.swap_remove(p))
            } else {
                p
            };
            record.moves.push(cell);
        }
        if buffer != 0 {
            return Err(invalid_save());
        }
        Ok(record)
    }

    fn load(path: &Path) -> io::Result<Self> {
        if path.extension().is_some_and(|e| e == "caro") {
            let file = fs::File::open(path)?;
            let max = HEADER_LEN + MAX_NAME_BYTES + packed_len(MAX_SIZE, MAX_SIZE * MAX_SIZE);
            let len = usize::try_from(file.metadata()?.len()).map_err(|_| invalid_save())?;
            if !(HEADER_LEN..=max).contains(&len) {
                return Err(invalid_save());
            }
            let mut bytes = Vec::with_capacity(len + 1);
            file.take((len + 1) as u64).read_to_end(&mut bytes)?;
            if bytes.len() != len {
                return Err(invalid_save());
            }
            Self::decode(&bytes)
        } else {
            Ok(serde_json::from_slice(&fs::read(path)?)?)
        }
    }

    fn save(&self, dir: &Path) -> io::Result<PathBuf> {
        let path = dir.join(format!("{}.caro", unique_suffix()));
        self.write_snapshot(&path)?;
        Ok(path)
    }

    fn write_snapshot(&self, path: &Path) -> io::Result<()> {
        fs::create_dir_all(path.parent().ok_or_else(invalid_save)?)?;
        let tmp = path.with_extension(format!("{}.tmp", unique_suffix()));
        let mut file = fs::File::create_new(&tmp)?;
        let write = || -> io::Result<()> {
            file.write_all(&self.encode()?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, path)
        };
        let result = write();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
    fn restore(self) -> io::Result<Game> {
        let size = self.size()?;
        if self.moves.len() > size * size || !(1..=engine::MAX_DEPTH).contains(&self.depth) {
            return Err(invalid_save());
        }
        let mut game = Game {
            board: Board::with_size(size),
            history: Vec::with_capacity(self.moves.len()),
            mode: self.mode,
            human: if self.human_is_x { Side::X } else { Side::O },
            max_depth: self.depth,
            ..Game::default()
        };
        for p in self.moves {
            if !game.place(p) {
                return Err(io::Error::other(LocalizedText::new(
                    "Lịch sử chứa nước không hợp lệ",
                    "Move history contains an invalid move",
                )));
            }
        }
        Ok(game)
    }
}

impl Game {
    pub(super) fn load_library(&mut self) {
        match path() {
            Ok(legacy) => self.restore_library(&legacy),
            Err(e) => {
                self.status =
                    LocalizedText::with_io_error("Không thể tự lưu", "Could not autosave", &e)
            }
        }
    }

    fn restore_library(&mut self, legacy: &Path) {
        self.autosave_dir = Some(legacy.with_file_name("games"));
        match library(legacy) {
            Ok(saves) => {
                self.selected_save = saves.first().cloned();
                self.saves = saves;
                if let Some(saved) = self.saves.iter().find(|s| s.is_autosave()).cloned() {
                    match Record::load(&saved.path).and_then(Record::restore) {
                        Ok(game) => {
                            self.apply_saved(game, &saved);
                            self.autosave_file = Some(saved.path.clone());
                            self.selected_save = Some(saved);
                            self.status = LocalizedText::new(
                                "Đã khôi phục ván tự lưu",
                                "Autosaved game restored",
                            );
                        }
                        Err(e) => {
                            self.status = LocalizedText::with_io_error(
                                "Không khôi phục được ván tự lưu",
                                "Could not restore the autosaved game",
                                &e,
                            )
                        }
                    }
                }
            }
            Err(e) => {
                self.status = LocalizedText::with_io_error(
                    "Không đọc được danh sách ván",
                    "Could not read the list of saved games",
                    &e,
                )
            }
        }
    }

    pub(super) fn autosave(&mut self) {
        let Some(dir) = &self.autosave_dir else {
            return;
        };
        let path = self
            .autosave_file
            .clone()
            .unwrap_or_else(|| dir.join(format!("auto-{}.caro", unique_suffix())));
        let record = Record::from_game(self);
        if let Err(e) = record.write_snapshot(&path) {
            self.status =
                LocalizedText::with_io_error("Không thể tự lưu", "Could not autosave", &e);
            return;
        }
        let saved = SavedGame {
            path: path.clone(),
            name: record.name,
            played: self.started_at,
            modified: std::time::SystemTime::now(),
            board_size: self.board.size(),
            moves: self.history.len(),
        };
        self.autosave_file = Some(path.clone());
        if self.selected_save.as_ref().is_none_or(|s| s.path == path) {
            self.selected_save = Some(saved.clone());
        }
        self.saves.retain(|s| s.path != path);
        self.saves.insert(0, saved);
    }
    pub(super) fn request_hint(&mut self) -> Task<Message> {
        if self.replay_started.is_some() {
            return Task::none();
        }
        let Some((ply, board)) = &self.review else {
            return Task::none();
        };
        let board = board.clone();
        let side = if ply % 2 == 0 { Side::X } else { Side::O };
        self.stop();
        let id = self.generation;
        let cancel = self.cancel.clone();
        let depth = self.max_depth;
        self.hint = Some(LocalizedText::new("Đang tìm gợi ý…", "Finding a hint…"));
        Task::perform(
            async move {
                super::bot::run_cpu(cancel, move |flag| {
                    engine::best_move_with_depth(&board, side, flag, depth)
                })
                .await
                .flatten()
            },
            move |r| Message::HintReady(id, r),
        )
    }
    pub(super) fn visible_history(&self) -> &[(usize, Side)] {
        &self.history[..self
            .review
            .as_ref()
            .map_or(self.history.len(), |(at, _)| *at)]
    }

    pub(super) fn review_at(&mut self, ply: usize) -> Task<Message> {
        if ply >= self.history.len() {
            self.replay_started = None;
            if self.review.take().is_some() {
                self.stop();
                self.status =
                    LocalizedText::new("Đã trở về ván hiện tại", "Returned to the current game");
                return self.start_ai();
            }
        } else {
            self.stop();
            // Seek from the closest available position. During playback the
            // previous review board normally differs by just one move.
            let from_end = self.history.len() - ply;
            let (at, mut board) = match self.review.take() {
                Some((at, board)) if at.abs_diff(ply) <= ply.min(from_end) => (at, board),
                _ if from_end < ply => (self.history.len(), self.board.clone()),
                _ => (0, Board::with_size(self.board.size())),
            };
            if at <= ply {
                for &(p, side) in &self.history[at..ply] {
                    board.put(p, side);
                }
            } else {
                for &(p, _) in self.history[ply..at].iter().rev() {
                    board.remove(p);
                }
            }
            self.review = Some((ply, board));
            let total = self.history.len();
            self.status = LocalizedText::new(
                format!("Đang xem nước {ply} / {total}"),
                format!("Reviewing move {ply} / {total}"),
            );
        }
        Task::none()
    }

    pub(super) fn save_game(&mut self) -> Task<Message> {
        let record = Record::from_game(self);
        let result = path().and_then(|legacy| record.save(&legacy.with_file_name("games")));
        match result {
            Ok(path) => {
                let saved = SavedGame {
                    path,
                    name: record.name.clone(),
                    modified: std::time::SystemTime::now(),
                    played: self.started_at,
                    board_size: self.board.size(),
                    moves: record.moves.len(),
                };
                self.selected_save = Some(saved.clone());
                self.saves.insert(0, saved);
                self.status = LocalizedText::new(
                    format!("Đã lưu · {}", record.name),
                    format!("Saved · {}", record.name),
                );
                super::view::reveal_newest_save()
            }
            Err(e) => {
                self.status =
                    LocalizedText::with_io_error("Lưu ván thất bại", "Could not save the game", &e);
                Task::none()
            }
        }
    }

    pub(super) fn open_game(&mut self) -> Task<Message> {
        let result = (|| -> io::Result<Game> {
            let selected = self.selected_save.as_ref().ok_or_else(|| {
                io::Error::other(LocalizedText::new("Chưa chọn ván", "No game selected"))
            })?;
            Record::load(&selected.path)?.restore()
        })();
        match result {
            Ok(game) => {
                self.stop();
                let saved = self
                    .selected_save
                    .clone()
                    .expect("selected save was loaded");
                self.autosave_file = saved.is_autosave().then(|| saved.path.clone());
                self.apply_saved(game, &saved);
                self.status = LocalizedText::new("Đã mở ván đã lưu", "Saved game opened");
                let task = self.start_ai();
                self.autosave();
                if saved.is_autosave() {
                    Task::batch([task, super::view::reveal_newest_save()])
                } else {
                    task
                }
            }
            Err(e) => {
                self.status =
                    LocalizedText::with_io_error("Mở ván thất bại", "Could not open the game", &e);
                Task::none()
            }
        }
    }

    fn apply_saved(&mut self, game: Game, saved: &SavedGame) {
        self.save_name = saved.name.clone();
        self.started_at = saved.played;
        self.review = None;
        self.replay_started = None;
        self.board = game.board;
        self.history = game.history;
        self.turn = game.turn;
        self.mode = game.mode;
        self.human = game.human;
        self.max_depth = game.max_depth;
        self.outcome = game.outcome;
        self.win = game.win;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use caro_iced::board::Outcome;
    #[test]
    fn autosave_updates_one_file_and_preserves_previous_matches() {
        let root = std::env::temp_dir().join(format!("caro-autosave-{}", unique_suffix()));
        let legacy = root.join("game.json");
        let mut game = Game {
            mode: Mode::TwoPlayers,
            board: Board::with_size(19),
            ..Game::default()
        };
        game.restore_library(&legacy);
        drop(game.update(Message::Play(360)));
        let first = game.autosave_file.clone().unwrap();
        drop(game.update(Message::Play(359)));
        drop(game.update(Message::Undo));
        assert_eq!(game.saves.len(), 1);
        let mut resumed = Game::default();
        resumed.restore_library(&legacy);
        assert_eq!(resumed.autosave_file.as_ref(), Some(&first));
        assert_eq!(resumed.board, game.board);
        assert_eq!(resumed.turn, Side::O);
        assert_eq!(resumed.history, vec![(360, Side::X)]);
        drop(resumed.update(Message::New));
        assert_ne!(resumed.autosave_file.as_ref(), Some(&first));
        drop(resumed.update(Message::Play(0)));
        assert_eq!(resumed.saves.len(), 2);
        assert_eq!(Record::load(&first).unwrap().moves, vec![360]);
        let mut restarted = Game::default();
        restarted.restore_library(&legacy);
        assert_eq!(restarted.board, resumed.board);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn autosave_records_bot_reply_and_terminal_position() {
        let root = std::env::temp_dir().join(format!("caro-autosave-{}", unique_suffix()));
        let mut game = Game::default();
        game.restore_library(&root.join("game.json"));
        for (x, o) in [(0, 15), (1, 16), (2, 17), (3, 18)] {
            drop(game.update(Message::Play(x)));
            drop(game.update(Message::Done(
                game.generation,
                Some(super::super::BotReply {
                    pos: o,
                    source: super::super::bot::BotSource::Forced,
                }),
            )));
            assert_eq!(
                Record::load(game.autosave_file.as_ref().unwrap())
                    .unwrap()
                    .moves
                    .last(),
                Some(&o)
            );
        }
        drop(game.update(Message::Play(4)));
        let mut restored = Game::default();
        restored.restore_library(&root.join("game.json"));
        assert_eq!(restored.outcome, Outcome::Won(Side::X));
        assert_eq!(restored.win, game.win);
        assert_eq!(restored.history, game.history);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn packed_moves_round_trip_at_every_bit_offset() {
        for size in MIN_SIZE..=MAX_SIZE {
            let mut record = Record::from_game(&Game {
                board: Board::with_size(size),
                ..Game::default()
            });
            let area = size * size;
            for count in (0..=9).chain([area]) {
                record.moves = (area - count..area).rev().collect();
                let bytes = record.encode().unwrap();
                let mut cursor = io::Cursor::new(&bytes);
                let (summary, saved_count) =
                    Record::read_header(&mut cursor, bytes.len() as u64).unwrap();
                assert_eq!(summary.name, record.name);
                assert_eq!(saved_count, count);
                assert_eq!(cursor.position() as usize, HEADER_LEN + record.name.len());
                assert_eq!(
                    bytes.len() - cursor.position() as usize,
                    ranked_len(size, count).min(packed_len(size, count))
                );
                assert_eq!(Record::decode(&bytes).unwrap().moves, record.moves);
                assert!(Record::decode(&bytes[..bytes.len() - 1]).is_err());
            }
        }
    }

    #[test]
    fn packed_stream_has_stable_bit_order_and_rejects_invalid_cells_and_padding() {
        let mut record = Record::from_game(&Game {
            board: Board::with_size(19),
            ..Game::default()
        });
        record.moves = vec![1, 258];
        let mut bytes = record.encode().unwrap();
        let start = HEADER_LEN + record.name.len();
        assert_eq!(&bytes[start..], &[1, 4, 2]);
        bytes[start + 2] |= 128;
        assert!(Record::decode(&bytes).is_err());
        bytes[start..].copy_from_slice(&[255, 5, 2]); // first index = 511
        assert!(Record::decode(&bytes).is_err());
    }

    #[test]
    fn ranked_and_original_files_restore_identical_scattered_games() {
        for size in MIN_SIZE..=MAX_SIZE {
            let area = size * size;
            let mut order: Vec<_> = (0..area).collect();
            let mut seed = 9u32;
            for last in (1..area).rev() {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                order.swap(last, seed as usize % (last + 1));
            }
            let mut record = Record::from_game(&Game {
                board: Board::with_size(size),
                ..Game::default()
            });
            // Check each possible length, including the transition to v2.
            for count in 0..=area {
                record.moves = order[..count].to_vec();
                let v1 = record.encode_moves(false).unwrap();
                let best = record.encode().unwrap();
                assert!(best.len() <= v1.len());
                assert_eq!(best.starts_with(RANKED_MAGIC), best.len() < v1.len());
                for bytes in [&best, &v1] {
                    assert_eq!(Record::decode(bytes).unwrap().moves, record.moves);
                }
            }
        }
    }

    #[test]
    fn ranked_file_rejects_impossible_rank_and_repeated_cell() {
        let mut record = Record::from_game(&Game::default());
        record.moves = vec![2; 100];
        assert!(record.encode_moves(true).is_err());
        record.moves = (0..225).collect();
        let mut bytes = record.encode().unwrap();
        assert!(bytes.starts_with(RANKED_MAGIC));
        bytes[HEADER_LEN + record.name.len()] = 225;
        assert!(Record::decode(&bytes).is_err());
    }

    #[test]
    #[ignore = "local comparison of cached bytes; run with --ignored --nocapture"]
    fn compare_saved_position_decoding() {
        let size = 19;
        let mut game = Game {
            board: Board::with_size(size),
            ..Game::default()
        };
        // Alternating pairs by column and alternating rows form a full draw.
        let (xs, os): (Vec<_>, Vec<_>) =
            (0..size * size).partition(|&p| (p / size + (p % size) / 2) % 2 == 0);
        for turn in 0..size * size {
            let positions = if turn % 2 == 0 { &xs } else { &os };
            assert!(game.place(positions[turn / 2]));
        }
        let record = Record::from_game(&game);
        let packed = record.encode().unwrap();
        let json = serde_json::to_vec(&record).unwrap();
        assert_eq!(
            Record::decode(&packed).unwrap().restore().unwrap().board,
            game.board
        );
        let original = record.encode_moves(false).unwrap();
        for (name, bytes) in [
            ("JSON", &json),
            ("CARO v1", &original),
            ("CARO v2", &packed),
        ] {
            let mut timings = Vec::new();
            for _ in 0..9 {
                let start = std::time::Instant::now();
                for _ in 0..500 {
                    let bytes = std::hint::black_box(bytes);
                    let record = if name != "JSON" {
                        Record::decode(bytes).unwrap()
                    } else {
                        serde_json::from_slice(bytes).unwrap()
                    };
                    std::hint::black_box(record);
                }
                timings.push(start.elapsed().as_nanos() / 500);
            }
            timings.sort_unstable();
            println!(
                "{name}: {} bytes, {} ns/decode (median batch)",
                bytes.len(),
                timings[4]
            );
        }
    }

    #[test]
    fn library_lists_named_saves_and_legacy_game() {
        let root = std::env::temp_dir().join(format!(
            "caro-library-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dir = root.join("games");
        fs::create_dir_all(&dir).unwrap();
        let legacy = root.join("game.json");
        let mut game = serde_json::json!({"version":1,"moves":[112],"mode":"TwoPlayers","human_is_x":true,"depth":12});
        fs::write(&legacy, game.to_string()).unwrap();
        game["name"] = serde_json::json!("Ván / thử");
        let record: Record = serde_json::from_value(game).unwrap();
        for _ in 0..2 {
            let file = record.save(&dir).unwrap();
            let restored = Record::load(&file).unwrap().restore().unwrap();
            assert_eq!(restored.history, vec![(112, Side::X)]);
        }
        let saves = library(&legacy).unwrap();
        assert_eq!(saves.len(), 3);
        assert_eq!(saves.iter().filter(|s| s.name == "Ván / thử").count(), 2);
        assert!(saves.iter().all(|s| s.moves == 1));
        assert!(saves.iter().all(|s| s.board_size == 15));
        assert_eq!(
            utc_date(
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(951782400),
                Language::Vi
            ),
            "29/02/2000 00:00 UTC"
        );
        for saved in saves {
            fs::remove_file(saved.path).unwrap();
        }
        fs::remove_dir(dir).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn library_opens_the_selected_file_even_when_both_rows_have_identical_text() {
        let root = std::env::temp_dir().join(format!("caro-select-{}", unique_suffix()));
        let dir = root.join("games");
        let name = "Đ".repeat(80);
        let mut record = Record::from_game(&Game {
            mode: Mode::TwoPlayers,
            save_name: name.clone(),
            started_at: UNIX_EPOCH + Duration::from_secs(951782400),
            ..Game::default()
        });
        for p in [111, 112] {
            record.moves = vec![p];
            record.save(&dir).unwrap();
        }
        let mut game = Game::default();
        game.restore_library(&root.join("game.json"));
        assert_eq!(game.saves.len(), 2);
        for saved in &game.saves {
            assert_eq!(saved.title(Language::Vi), name);
            assert_eq!(
                saved.details(Language::Vi),
                "29/02/2000 00:00 UTC · 15×15 · 1 nước"
            );
            assert_eq!(
                saved.details(Language::En),
                "2000-02-29 00:00 UTC · 15×15 · 1 move"
            );
        }
        let second = game.saves[1].clone();
        let moves = Record::load(&second.path).unwrap().moves;
        drop(game.update(Message::SelectSave(second.clone())));
        assert_eq!(game.selected_save.as_ref(), Some(&second));
        assert!(game.history.is_empty());
        drop(game.update(Message::Open));
        assert_eq!(game.history, vec![(moves[0], Side::X)]);
        assert_eq!(
            game.saves[0].title(Language::Vi),
            format!("{name} (tự lưu)")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn saves_and_replays_keep_compact_positions_for_every_size() {
        for size in MIN_SIZE..=MAX_SIZE {
            let mut game = Game {
                mode: Mode::TwoPlayers,
                board: Board::with_size(size),
                ..Game::default()
            };
            let last = size * size - 1;
            for q in [
                last,
                0,
                last - size,
                1,
                last - 2 * size,
                2,
                last - 3 * size,
                3,
                last - 4 * size,
            ] {
                assert!(game.place(q));
            }
            let value = serde_json::to_value(Record::from_game(&game)).unwrap();
            if size == N {
                assert_eq!(value["version"], 1);
                assert!(value.get("board_size").is_none());
            } else {
                assert_eq!(value["version"], 2);
                assert_eq!(value["board_size"], size);
            }
            let mut loaded = serde_json::from_value::<Record>(value)
                .unwrap()
                .restore()
                .unwrap();
            assert_eq!(loaded.board, game.board);
            assert_eq!(loaded.outcome, Outcome::Won(Side::X));
            assert_eq!(loaded.win, game.win);
            drop(loaded.review_at(3));
            let (_, board) = loaded.review.as_ref().unwrap();
            assert_eq!(board.size(), size);
            assert_eq!(board.count(), 3);
            assert_eq!(board.at(last), Some(Side::X));
            assert_eq!(board.at(last - size), Some(Side::X));
            assert_eq!(board.at(last - 2 * size), None);
        }
    }

    #[test]
    fn invalid_dimensions_and_moves_cannot_change_the_stride() {
        for (version, board_size, moves) in [
            (1, Some(9), vec![]),
            (2, None, vec![]),
            (2, Some(MIN_SIZE - 1), vec![]),
            (2, Some(MAX_SIZE + 1), vec![]),
            (2, Some(usize::MAX), vec![]),
            (2, Some(9), vec![81]),
            (2, Some(9), vec![0; 82]),
            (1, None, vec![225]),
            (3, Some(15), vec![]),
        ] {
            let record = Record {
                version,
                board_size,
                moves,
                ..Record::from_game(&Game::default())
            };
            assert!(record.restore().is_err());
        }
    }
    #[test]
    fn historical_hint_never_changes_position_or_survives_navigation() {
        let mut game = Game {
            mode: Mode::TwoPlayers,
            ..Game::default()
        };
        for q in [112, 113, 127] {
            assert!(game.place(q));
        }
        drop(game.review_at(1));
        let id = game.generation;
        let board = game.review.as_ref().unwrap().1.clone();
        let r = engine::best_move_with_depth(&board, Side::O, &game.cancel, 1).unwrap();
        drop(game.update(Message::HintReady(id, Some(r))));
        let hint = game.hint.as_ref().unwrap();
        assert!(hint.get(Language::Vi).contains("sâu 1"));
        assert!(hint.get(Language::En).contains("depth 1"));
        assert_eq!(game.visible_history().len(), 1);
        assert_eq!(game.board.count(), 3);
        drop(game.review_at(2));
        drop(game.update(Message::HintReady(id, Some(r))));
        assert!(game.hint.is_none());
    }
    #[test]
    fn replay_pauses_pending_bot_and_resumes_from_live_position() {
        let mut game = Game::default();
        drop(game.play(112));
        let previous_job = game.generation;
        drop(game.review_at(0));
        assert!(game.visible_history().is_empty());
        assert!(!game.thinking);
        drop(game.update(Message::Done(
            previous_job,
            Some(super::super::BotReply {
                pos: 113,
                source: super::super::bot::BotSource::Forced,
            }),
        )));
        assert_eq!(game.board.count(), 1);
        drop(game.review_at(1));
        assert!(game.thinking);
        assert_eq!(game.turn, Side::O);
        assert_eq!(game.visible_history(), &[(112, Side::X)]);
    }
    #[test]
    fn restore_rebuilds_terminal_position_and_rejects_illegal_continuation() {
        let record = |moves| Record {
            started_at: None,
            name: String::new(),
            moves,
            version: 1,
            board_size: None,
            mode: Mode::TwoPlayers,
            human_is_x: false,
            depth: 20,
        };
        let moves = vec![0, 15, 1, 16, 2, 17, 3, 18, 4];
        let mut game = record(moves.clone()).restore().unwrap();
        assert_eq!(game.outcome, Outcome::Won(Side::X));
        drop(game.review_at(4));
        assert_eq!(game.visible_history().len(), 4);
        assert_eq!(game.board.count(), 9);
        assert!(!game.human_turn());
        drop(game.review_at(9));
        assert!(game.review.is_none());
        assert!(record([moves, vec![19]].concat()).restore().is_err());
        assert!(record(vec![0, 0]).restore().is_err());
    }
}
