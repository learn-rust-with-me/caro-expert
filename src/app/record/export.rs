//! Export a snapshot of the library, then remove only verified originals.
use super::{Game, Message, Record, unique_suffix};
use crate::locale::LocalizedText;
use iced::Task;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(crate) enum State {
    Idle,
    Picking,
    Confirm(PathBuf),
    Writing(PathBuf),
    Finished {
        path: PathBuf,
        message: LocalizedText,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum Action {
    Choose,
    Picked(Option<PathBuf>),
    Confirm,
    Close,
    Finished(Result<Report, LocalizedText>),
}

#[derive(Debug, Clone)]
pub(crate) struct Report {
    count: usize,
    removed: HashSet<PathBuf>,
}

fn zip_time(time: SystemTime) -> zip::DateTime {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let (y, m, d) = crate::utc_date::calendar_date(seconds).unwrap_or_default();
    zip::DateTime::from_date_and_time(
        y as u16,
        m as u8,
        d as u8,
        (seconds / 3600 % 24) as u8,
        (seconds / 60 % 60) as u8,
        (seconds % 60) as u8,
    )
    .unwrap_or_default()
}

fn default_name() -> String {
    let date = zip_time(SystemTime::now());
    format!(
        "CARO-{}-{:02}-{:02}-{:02}{:02}{:02}Z.zip",
        date.year(),
        date.month(),
        date.day(),
        date.hour(),
        date.minute(),
        date.second()
    )
}

struct Entry {
    name: String,
    original: Option<PathBuf>,
    bytes: Vec<u8>,
}

fn read_save(path: &Path) -> io::Result<Vec<u8>> {
    if !fs::symlink_metadata(path.parent().ok_or_else(super::invalid_save)?)?.is_dir()
        || !fs::symlink_metadata(path)?.is_file()
    {
        return Err(super::invalid_save());
    }
    fs::read(path)
}

impl Entry {
    fn snapshot(path: PathBuf, dir: &Path) -> io::Result<Self> {
        let name = if path == dir.with_file_name("game.json") {
            "game.json".to_owned()
        } else {
            let filename = path
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(super::invalid_save)?;
            if path.parent() != Some(dir)
                || !matches!(
                    path.extension().and_then(|s| s.to_str()),
                    Some("json" | "caro")
                )
                || filename.contains(['\\', ':'])
            {
                return Err(super::invalid_save());
            }
            format!("games/{filename}")
        };
        let bytes = read_save(&path)?;
        // A listed save could have been replaced since the library was loaded.
        let record = if path.extension().is_some_and(|ext| ext == "caro") {
            Record::decode(&bytes)?
        } else {
            serde_json::from_slice::<Record>(&bytes)?
        };
        record.restore()?;
        Ok(Self {
            name,
            original: Some(path),
            bytes,
        })
    }
}

fn write_archive(file: File, entries: &[Entry]) -> io::Result<()> {
    let mut zip = ZipWriter::new(file);
    for entry in entries {
        // The library uses modification time to pick the latest autosave.
        let modified = match &entry.original {
            Some(path) => fs::metadata(path)?.modified()?,
            None => SystemTime::now(),
        };
        let options = SimpleFileOptions::default().last_modified_time(zip_time(modified));
        zip.start_file(&entry.name, options)?;
        zip.write_all(&entry.bytes)?;
    }
    zip.finish()?.sync_all()
}

fn verify_and_remove(path: &Path, entries: &[Entry]) -> io::Result<Report> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    if archive.len() != entries.len() {
        return Err(super::invalid_save());
    }
    let mut bytes = Vec::new();
    for entry in entries {
        bytes.clear();
        archive
            .by_name(&entry.name)?
            .take(entry.bytes.len() as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes != entry.bytes {
            return Err(super::invalid_save());
        }
    }
    // No deletions before the whole archive passes verification. A different
    // instance may have saved another position while we were writing.
    let mut removed = HashSet::new();
    for entry in entries {
        if let Some(path) = &entry.original
            && read_save(path).is_ok_and(|bytes| bytes == entry.bytes)
            && fs::remove_file(path).is_ok()
        {
            removed.insert(path.clone());
        }
    }
    Ok(Report {
        count: entries.len(),
        removed,
    })
}

fn export_games(
    destination: &Path,
    dir: &Path,
    files: Vec<PathBuf>,
    autosave: Option<PathBuf>,
    live: Option<Record>,
) -> io::Result<Report> {
    let mut entries = files
        .into_iter()
        .map(|path| Entry::snapshot(path, dir))
        .collect::<io::Result<Vec<_>>>()?;
    // Include the live position even if the last autosave failed. During
    // review this is the full game, not just the currently displayed prefix.
    if let Some(live) = live {
        let bytes = live.encode()?;
        if !entries
            .iter()
            .any(|e| e.original == autosave && e.bytes == bytes)
        {
            entries.push(Entry {
                name: format!("games/auto-{}.caro", unique_suffix()),
                original: None,
                bytes,
            });
        }
    }
    if entries.is_empty() {
        return Err(super::invalid_save());
    }

    // Never truncate an existing archive, a game, or a settings file.
    let file = File::create_new(destination)?;
    if let Err(error) = write_archive(file, &entries) {
        let _ = fs::remove_file(destination);
        return Err(error);
    }
    #[cfg(unix)]
    File::open(destination.parent().ok_or_else(super::invalid_save)?)?.sync_all()?;
    verify_and_remove(destination, &entries)
}

fn export_error(e: io::Error) -> LocalizedText {
    if e.kind() == io::ErrorKind::AlreadyExists {
        LocalizedText::new(
            "Tệp đã tồn tại. Hãy chọn tên khác. Chưa xóa ván nào.",
            "File already exists. Choose another name. No games were deleted.",
        )
    } else {
        LocalizedText::with_io_error(
            "Xuất thất bại. Chưa xóa ván nào",
            "Export failed. No games were deleted",
            &e,
        )
    }
}

impl Game {
    fn live_record(&self) -> Option<Record> {
        if self.history.is_empty() {
            return None;
        }
        let mut live = Record::from_game(self);
        // Switching languages changes the default title, but should not
        // create a second copy of an otherwise identical autosave.
        if self.save_name.trim().is_empty()
            && let Some(path) = &self.autosave_file
            && let Some(saved) = self.saves.iter().find(|s| s.path == *path)
        {
            live.name.clone_from(&saved.name);
        }
        Some(live)
    }

    pub(in crate::app) fn can_export(&self) -> bool {
        !self.thinking
            && self.replay_started.is_none()
            && self.autosave_dir.is_some()
            && (!self.saves.is_empty() || !self.history.is_empty())
    }

    pub(in crate::app) fn update_export(&mut self, action: Action) -> Task<Message> {
        match (&self.export, action) {
            (State::Idle, Action::Choose) if self.can_export() => {
                self.export = State::Picking;
                let title = self
                    .display
                    .language
                    .choose("Xuất dữ liệu chơi", "Export game data");
                return Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .set_title(title)
                            .add_filter("ZIP", &["zip"])
                            .set_file_name(default_name())
                            .save_file()
                            .await
                            .map(|file| file.path().to_owned())
                    },
                    |path| Message::Export(Action::Picked(path)),
                );
            }
            (State::Picking, Action::Picked(Some(mut path))) => {
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
                {
                    path.as_mut_os_string().push(".zip");
                }
                self.export = State::Confirm(path);
            }
            (State::Picking, Action::Picked(None))
            | (State::Confirm(_) | State::Finished { .. }, Action::Close) => {
                self.export = State::Idle;
            }
            (State::Confirm(path), Action::Confirm) if self.can_export() => {
                let destination = path.clone();
                let dir = self.autosave_dir.clone().expect("checked by can_export");
                let files = self.saves.iter().map(|save| save.path.clone()).collect();
                let autosave = self.autosave_file.clone();
                let live = self.live_record();
                self.export = State::Writing(destination.clone());
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            export_games(&destination, &dir, files, autosave, live)
                        })
                        .await
                        .map_err(|_| {
                            LocalizedText::new(
                                "Tác vụ bị gián đoạn. Hãy kiểm tra tệp ZIP và thư viện.",
                                "Export interrupted. Check the ZIP file and library.",
                            )
                        })?
                        .map_err(export_error)
                    },
                    |result| Message::Export(Action::Finished(result)),
                );
            }
            (State::Writing(path), Action::Finished(result)) => {
                let path = path.clone();
                let message = match result {
                    Err(error) => error,
                    Ok(Report { count, removed }) => {
                        self.saves.retain(|s| !removed.contains(&s.path));
                        self.selected_save = self.saves.first().cloned();
                        self.autosave_file = None;
                        // Reset without starting the bot or creating a new autosave.
                        self.clear_match(self.board.size());
                        let left = self.saves.len();
                        let games = if count == 1 { "game" } else { "games" };
                        if left == 0 {
                            LocalizedText::new(
                                format!("Đã xuất {count} ván và xóa dữ liệu chơi cũ trên máy."),
                                format!("Exported {count} {games} and cleared local game data."),
                            )
                        } else {
                            let files = if left == 1 { "file" } else { "files" };
                            LocalizedText::new(
                                format!(
                                    "Đã xuất {count} ván. Còn {left} tệp đã thay đổi hoặc không thể xóa."
                                ),
                                format!(
                                    "Exported {count} {games}. Kept {left} {files} because of changes or deletion errors."
                                ),
                            )
                        }
                    }
                };
                self.export = State::Finished { path, message };
            }
            _ => {}
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Mode;
    use caro_iced::board::Board;

    fn fixture() -> (PathBuf, Game) {
        let root = std::env::temp_dir().join(format!("caro-export-{}", unique_suffix()));
        let dir = root.join("games");
        fs::create_dir_all(&dir).unwrap();
        fs::write(root.join("display.json"), b"settings").unwrap();
        fs::write(dir.join("notes.txt"), b"keep").unwrap();
        let legacy = root.join("game.json");
        let old =
            br#"{"version":1,"moves":[112],"mode":"TwoPlayers","human_is_x":true,"depth":12}"#;
        fs::write(&legacy, old).unwrap();
        fs::write(dir.join("old.json"), old).unwrap();
        let mut game = Game {
            mode: Mode::TwoPlayers,
            save_name: "Ván thử / 19".into(),
            board: Board::with_size(19),
            ..Game::default()
        };
        assert!(game.place(360));
        Record::from_game(&game).save(&dir).unwrap();
        game.restore_library(&legacy);
        drop(game.update(Message::Play(359)));
        assert_eq!(game.saves.len(), 4);
        (root, game)
    }

    fn files(game: &Game) -> Vec<PathBuf> {
        game.saves.iter().map(|s| s.path.clone()).collect()
    }

    #[test]
    fn zip_restores_full_game_and_library_before_clearing_local_state() {
        let (root, mut game) = fixture();
        let destination = root.join("Dữ liệu.zip");
        let board = game.board.clone();
        let originals = files(&game);
        game.save_name.clear();
        game.display.language = crate::locale::Language::En;
        drop(game.update(Message::Review(1)));
        drop(game.update_export(Action::Choose));
        drop(game.update_export(Action::Picked(Some(root.join("Dữ liệu")))));
        assert!(matches!(&game.export, State::Confirm(path) if path == &destination));
        drop(game.update_export(Action::Confirm));
        assert!(matches!(game.export, State::Writing(_)));
        drop(game.update(Message::New));
        assert_eq!(game.board, board);
        let report = export_games(
            &destination,
            &root.join("games"),
            originals.clone(),
            game.autosave_file.clone(),
            game.live_record(),
        )
        .unwrap();
        assert_eq!(report.count, 4);
        assert!(originals.iter().all(|p| !p.exists()));
        assert_eq!(fs::read(root.join("display.json")).unwrap(), b"settings");
        assert_eq!(fs::read(root.join("games/notes.txt")).unwrap(), b"keep");

        let restored = root.join("restored");
        ZipArchive::new(File::open(&destination).unwrap())
            .unwrap()
            .extract(&restored)
            .unwrap();
        let mut loaded = Game::default();
        loaded.restore_library(&restored.join("game.json"));
        assert_eq!(loaded.saves.len(), 4);
        assert_eq!(loaded.board, board);
        assert_eq!(loaded.save_name, "Ván thử / 19");
        assert!(!restored.join("display.json").exists());
        drop(game.update_export(Action::Finished(Ok(report))));
        drop(game.update_export(Action::Close));
        assert!(game.saves.is_empty() && game.selected_save.is_none());
        assert!(game.autosave_file.is_none() && game.save_name.is_empty());
        assert!(game.review.is_none() && game.history.is_empty());
        assert_eq!(game.board, Board::with_size(19));
        assert!(!game.can_export());
        assert!(
            super::super::library(&root.join("game.json"))
                .unwrap()
                .is_empty()
        );
        drop(game.update(Message::Play(42)));
        assert_eq!(game.saves.len(), 1);
        assert!(!originals.contains(game.autosave_file.as_ref().unwrap()));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_failed_write_and_existing_destination_preserve_games() {
        let (root, mut game) = fixture();
        let destination = root.join("existing.zip");
        fs::write(&destination, b"previous backup").unwrap();
        let board = game.board.clone();
        game.thinking = true;
        drop(game.update_export(Action::Choose));
        assert!(matches!(game.export, State::Idle));
        game.thinking = false;
        drop(game.update_export(Action::Choose));
        drop(game.update_export(Action::Picked(None)));
        assert!(matches!(game.export, State::Idle));
        drop(game.update_export(Action::Choose));
        drop(game.update_export(Action::Picked(Some(destination.clone()))));
        drop(game.update_export(Action::Close));
        drop(game.update_export(Action::Confirm));
        assert!(matches!(game.export, State::Idle));
        for path in [destination.clone(), root.join("missing/backup.zip")] {
            let result = export_games(&path, &root.join("games"), files(&game), None, None);
            assert!(result.is_err());
            game.export = State::Writing(path);
            drop(game.update_export(Action::Finished(result.map_err(export_error))));
            drop(game.update_export(Action::Close));
            assert_eq!(game.board, board);
            assert_eq!(game.saves.len(), 4);
            assert!(files(&game).iter().all(|p| p.is_file()));
        }
        assert_eq!(fs::read(destination).unwrap(), b"previous backup");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mismatch_in_last_entry_prevents_all_deletions_and_changed_files_are_kept() {
        let (root, game) = fixture();
        let destination = root.join("backup.zip");
        let dir = root.join("games");
        let mut entries: Vec<_> = files(&game)
            .into_iter()
            .map(|p| Entry::snapshot(p, &dir).unwrap())
            .collect();
        write_archive(File::create_new(&destination).unwrap(), &entries).unwrap();
        entries.last_mut().unwrap().bytes.push(1);
        assert!(verify_and_remove(&destination, &entries).is_err());
        assert!(files(&game).iter().all(|p| p.is_file()));
        entries.last_mut().unwrap().bytes.pop();
        let changed = game.autosave_file.unwrap();
        fs::write(&changed, b"new content").unwrap();
        let report = verify_and_remove(&destination, &entries).unwrap();
        assert_eq!(report.removed.len(), 3);
        assert_eq!(fs::read(changed).unwrap(), b"new content");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unsaved_moves_survive_a_stale_autosave() {
        let (root, mut game) = fixture();
        let destination = root.join("backup.zip");
        assert!(game.place(358));
        let report = export_games(
            &destination,
            &root.join("games"),
            files(&game),
            game.autosave_file.clone(),
            game.live_record(),
        )
        .unwrap();
        assert_eq!(report.count, 5);
        let mut archive = ZipArchive::new(File::open(&destination).unwrap()).unwrap();
        let mut data = Vec::new();
        archive.by_index(4).unwrap().read_to_end(&mut data).unwrap();
        assert_eq!(
            Record::decode(&data).unwrap().restore().unwrap().board,
            game.board
        );
        drop(archive);
        fs::remove_dir_all(root).unwrap();
    }
}
