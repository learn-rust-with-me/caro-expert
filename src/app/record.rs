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
    version: u8,
    moves: Vec<usize>,
    mode: Mode,
    human_is_x: bool,
    depth: u8,
}

fn path() -> io::Result<PathBuf> {
    DisplaySettings::path()
        .map(|p| p.with_file_name("game.json"))
        .ok_or_else(|| io::Error::other("Thiếu thư mục cấu hình"))
}

impl Record {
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
    pub(super) fn visible_history(&self) -> &[(usize, Side)] {
        &self.history[..self
            .review
            .as_ref()
            .map_or(self.history.len(), |(at, _)| *at)]
    }

    pub(super) fn review_at(&mut self, ply: usize) -> Task<Message> {
        if ply >= self.history.len() {
            if self.review.take().is_some() {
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
            version: 1,
            moves: self.history.iter().map(|m| m.0).collect(),
            human_is_x: self.human == Side::X,
            mode: self.mode,
            depth: self.max_depth,
        };
        let result = (|| -> io::Result<()> {
            let path = path()?;
            fs::create_dir_all(path.parent().unwrap())?;
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            let write = || -> io::Result<()> {
                let mut file = fs::File::create(&tmp)?;
                file.write_all(&serde_json::to_vec(&record)?)?;
                file.sync_all()?;
                drop(file);
                fs::rename(&tmp, &path)
            };
            let result = write();
            if result.is_err() {
                let _ = fs::remove_file(tmp);
            }
            result
        })();
        self.status = match result {
            Ok(()) => "Đã lưu ván hiện tại".into(),
            Err(e) => format!("Lưu ván thất bại · {e}"),
        };
        Task::none()
    }

    pub(super) fn open_game(&mut self) -> Task<Message> {
        let result = (|| -> io::Result<Game> {
            let bytes = fs::read(path()?)?;
            serde_json::from_slice::<Record>(&bytes)?.restore()
        })();
        match result {
            Ok(game) => {
                self.stop();
                self.review = None;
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
