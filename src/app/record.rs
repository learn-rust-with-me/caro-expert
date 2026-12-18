use super::{DisplaySettings, Game, Message, Mode};
use caro_iced::{
    board::{AREA, Board, Side},
    engine,
};
use iced::Task;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};

#[derive(Serialize, Deserialize)]
struct Record {
    #[serde(default)]
    started_at: Option<std::time::SystemTime>,
    #[serde(default)]
    name: String,
    version: u8,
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
    moves: usize,
}

fn utc_date(time: std::time::SystemTime) -> String {
    let seconds = time
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut days = seconds / 86400;
    if days > 2_932_896 {
        return "Ngày không xác định".into();
    }
    let mut year = 1970;
    loop {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let months = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        if days < 365 + u64::from(leap) {
            for (month, length) in months.into_iter().enumerate() {
                if days < length {
                    return format!(
                        "{:02}/{:02}/{year} {:02}:{:02} UTC",
                        days + 1,
                        month + 1,
                        seconds / 3600 % 24,
                        seconds / 60 % 60
                    );
                }
                days -= length;
            }
        }
        days -= 365 + u64::from(leap);
        year += 1;
    }
}

impl std::fmt::Display for SavedGame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} · {} · {} nước",
            self.name,
            utc_date(self.played),
            self.moves
        )
    }
}

fn library(legacy: &std::path::Path) -> io::Result<Vec<SavedGame>> {
    let mut paths = vec![legacy.to_owned()];
    match fs::read_dir(legacy.with_file_name("games")) {
        Ok(files) => {
            for file in files {
                let path = file?.path();
                if path.extension().is_some_and(|e| e == "json") {
                    paths.push(path);
                }
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let mut saves = Vec::new();
    for path in paths {
        let Ok(bytes) = fs::read(&path) else { continue };
        let Ok(record) = serde_json::from_slice::<Record>(&bytes) else {
            continue;
        };
        let name = if record.name.is_empty() {
            "Ván đã lưu (1.1)".into()
        } else {
            record.name
        };
        let modified = fs::metadata(&path)?.modified()?;
        saves.push(SavedGame {
            path,
            name,
            modified,
            played: record.started_at.unwrap_or(modified),
            moves: record.moves.len(),
        });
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
        .ok_or_else(|| io::Error::other("Thiếu thư mục cấu hình"))
}

impl Record {
    fn save(&self, dir: &std::path::Path) -> io::Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        static NEXT_SAVE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let sequence = NEXT_SAVE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = dir.join(format!("{stamp}-{}-{sequence}.json", std::process::id()));
        let tmp = path.with_extension("tmp");
        let mut file = fs::File::create_new(&tmp)?;
        let write = || -> io::Result<()> {
            file.write_all(&serde_json::to_vec(self)?)?;
            file.sync_all()?;
            drop(file);
            if path.exists() {
                return Err(io::Error::new(io::ErrorKind::AlreadyExists, "Hãy lưu lại"));
            }
            fs::rename(&tmp, &path)
        };
        let result = write();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result?;
        Ok(path)
    }
    fn restore(self) -> io::Result<Game> {
        if self.version != 1
            || self.moves.len() > AREA
            || !(1..=engine::MAX_DEPTH).contains(&self.depth)
        {
            return Err(io::Error::other("Định dạng ván không hợp lệ"));
        }
        let mut game = Game {
            mode: self.mode,
            human: if self.human_is_x { Side::X } else { Side::O },
            max_depth: self.depth,
            ..Game::default()
        };
        for p in self.moves {
            if !game.place(p) {
                return Err(io::Error::other("Lịch sử chứa nước không hợp lệ"));
            }
        }
        Ok(game)
    }
}

impl Game {
    pub(super) fn refresh_saves(&mut self) {
        match path().and_then(|p| library(&p)) {
            Ok(saves) => {
                self.selected_save = saves.first().cloned();
                self.saves = saves;
            }
            Err(e) => self.status = format!("Không đọc được danh sách ván · {e}"),
        }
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
        self.hint = Some("Đang tìm gợi ý…".into());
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
                self.status = "Đã trở về ván hiện tại".into();
                return self.start_ai();
            }
        } else {
            self.stop();
            let mut board = Board::default();
            for &(p, side) in &self.history[..ply] {
                board.put(p, side);
            }
            self.review = Some((ply, board));
            self.status = format!("Đang xem nước {ply} / {}", self.history.len());
        }
        Task::none()
    }

    pub(super) fn save_game(&mut self) -> Task<Message> {
        let record = Record {
            started_at: Some(self.started_at),
            name: if self.save_name.trim().is_empty() {
                "Ván Caro".into()
            } else {
                self.save_name.trim().into()
            },
            version: 1,
            moves: self.history.iter().map(|m| m.0).collect(),
            human_is_x: self.human == Side::X,
            mode: self.mode,
            depth: self.max_depth,
        };
        let result = path().and_then(|legacy| record.save(&legacy.with_file_name("games")));
        self.status = match result {
            Ok(path) => {
                let saved = SavedGame {
                    path,
                    name: record.name.clone(),
                    modified: std::time::SystemTime::now(),
                    played: self.started_at,
                    moves: record.moves.len(),
                };
                self.selected_save = Some(saved.clone());
                self.saves.insert(0, saved);
                format!("Đã lưu · {}", record.name)
            }
            Err(e) => format!("Lưu ván thất bại · {e}"),
        };
        Task::none()
    }

    pub(super) fn open_game(&mut self) -> Task<Message> {
        let result = (|| -> io::Result<Game> {
            let selected = self
                .selected_save
                .as_ref()
                .ok_or_else(|| io::Error::other("Chưa chọn ván"))?;
            let bytes = fs::read(&selected.path)?;
            serde_json::from_slice::<Record>(&bytes)?.restore()
        })();
        match result {
            Ok(game) => {
                self.stop();
                self.save_name = self
                    .selected_save
                    .as_ref()
                    .map(|s| s.name.clone())
                    .unwrap_or_default();
                if let Some(s) = &self.selected_save {
                    self.started_at = s.played;
                }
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
                self.status = "Đã mở ván đã lưu".into();
                self.start_ai()
            }
            Err(e) => {
                self.status = format!("Mở ván thất bại · {e}");
                Task::none()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use caro_iced::board::Outcome;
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
            let restored = serde_json::from_slice::<Record>(&fs::read(file).unwrap())
                .unwrap()
                .restore()
                .unwrap();
            assert_eq!(restored.history, vec![(112, Side::X)]);
        }
        let saves = library(&legacy).unwrap();
        assert_eq!(saves.len(), 3);
        assert_eq!(saves.iter().filter(|s| s.name == "Ván / thử").count(), 2);
        assert!(saves.iter().all(|s| s.moves == 1));
        assert_eq!(
            utc_date(std::time::UNIX_EPOCH + std::time::Duration::from_secs(951782400)),
            "29/02/2000 00:00 UTC"
        );
        for saved in saves {
            fs::remove_file(saved.path).unwrap();
        }
        fs::remove_dir(dir).unwrap();
        fs::remove_dir(root).unwrap();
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
        assert!(game.hint.as_ref().unwrap().contains("sâu 1"));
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
                source: String::new(),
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
