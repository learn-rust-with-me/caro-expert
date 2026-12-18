//! Match state and event handling for the desktop application.
mod bot;
mod display;
mod history_list;
mod record;
#[cfg(test)]
mod tests;
mod view;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use caro_iced::{
    board::{Board, N, Outcome, Side},
    engine,
};
use iced::{
    Subscription, Task, Theme,
    time::{self, Duration, Instant},
    window,
};

use crate::{arena_theme::Appearance, provider};
use bot::{BotReply, run_bot};
use display::DisplaySettings;
use view::SidebarTab;

const REPLAY_INTERVAL: Duration = Duration::from_millis(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Mode {
    Engine,
    AiProvider,
    TwoPlayers,
}
impl Mode {
    const ALL: [Self; 3] = [Self::Engine, Self::AiProvider, Self::TwoPlayers];
}
impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Engine => "Bot Rust (offline)",
            Self::AiProvider => "AI Provider (local)",
            Self::TwoPlayers => "Hai người",
        })
    }
}
#[derive(Debug, Clone)]
pub(crate) enum Message {
    Play(usize),
    New,
    Undo,
    Review(usize),
    ReplayStart,
    ReplayStop,
    ReplayTick(Instant),
    Save,
    Open,
    SaveName(String),
    SelectSave(record::SavedGame),
    Hint,
    HintReady(u64, Option<engine::SearchResult>),
    SwapSide,
    Mode(Mode),
    Provider(provider::Provider),
    ProviderTimeout(provider::RequestTimeout),
    Base(String),
    Model(String),
    Test,
    TestDone(u64, Result<String, String>),
    Done(u64, Option<BotReply>),
    Retry,
    DepthChanged(u8),
    Appearance(Appearance),
    Fullscreen(bool),
    FullscreenWindow(Option<window::Id>),
    SidebarTab(SidebarTab),
}

pub(crate) struct Game {
    board: Board,
    history: Vec<(usize, Side)>,
    review: Option<(usize, Board)>,
    replay_started: Option<Instant>,
    hint: Option<String>,
    save_name: String,
    started_at: std::time::SystemTime,
    saves: Vec<record::SavedGame>,
    selected_save: Option<record::SavedGame>,
    turn: Side,
    human: Side,
    mode: Mode,
    outcome: Outcome,
    win: Vec<usize>,
    thinking: bool,
    generation: u64,
    cancel: Arc<AtomicBool>,
    config: provider::Config,
    status: String,
    connection: String,
    test_revision: u64,
    max_depth: u8,
    display: DisplaySettings,
    fullscreen: bool,
    sidebar_tab: SidebarTab,
}
impl Default for Game {
    fn default() -> Self {
        Self {
            board: Board::default(),
            history: Vec::new(),
            review: None,
            replay_started: None,
            hint: None,
            save_name: String::new(),
            started_at: std::time::SystemTime::now(),
            saves: Vec::new(),
            selected_save: None,
            turn: Side::X,
            human: Side::X,
            mode: Mode::Engine,
            outcome: Outcome::Playing,
            win: Vec::new(),
            thinking: false,
            generation: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            config: provider::Config::default(),
            status: "Sẵn sàng. Bạn đi trước.".into(),
            connection: "Chưa kiểm tra".into(),
            test_revision: 0,
            max_depth: engine::DEFAULT_DEPTH,
            display: DisplaySettings::default(),
            fullscreen: false,
            sidebar_tab: SidebarTab::default(),
        }
    }
}
fn coordinate(p: usize) -> String {
    format!("{:02}, {:02}", p / N + 1, p % N + 1)
}
impl Game {
    pub(crate) fn load() -> Self {
        let mut game = Self {
            display: DisplaySettings::load(),
            ..Self::default()
        };
        game.refresh_saves();
        game
    }

    pub(crate) fn theme(&self) -> Theme {
        self.display.appearance.theme()
    }

    pub(crate) fn subscription(&self) -> Subscription<Message> {
        let fullscreen = if self.fullscreen {
            iced::event::listen_with(|event, _, _| match event {
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    ..
                }) => Some(Message::Fullscreen(false)),
                _ => None,
            })
        } else {
            Subscription::none()
        };
        let replay = self
            .replay_started
            .map_or_else(Subscription::none, |started| {
                time::every(REPLAY_INTERVAL)
                    .with(started)
                    .map(|(started, _)| Message::ReplayTick(started))
            });
        Subscription::batch([fullscreen, replay])
    }
    fn ai_turn(&self) -> bool {
        self.mode != Mode::TwoPlayers && self.turn != self.human && self.outcome == Outcome::Playing
    }
    fn human_turn(&self) -> bool {
        self.review.is_none()
            && self.outcome == Outcome::Playing
            && !self.thinking
            && !self.ai_turn()
    }
    fn stop(&mut self) {
        self.hint = None;
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::new(AtomicBool::new(false));
        self.generation = self.generation.wrapping_add(1);
        self.thinking = false;
    }
    fn reset(&mut self) -> Task<Message> {
        self.stop();
        self.started_at = std::time::SystemTime::now();
        self.save_name.clear();
        self.board = Board::default();
        self.history.clear();
        self.review = None;
        self.replay_started = None;
        self.turn = Side::X;
        self.outcome = Outcome::Playing;
        self.win.clear();
        self.status = "Ván mới".into();
        self.start_ai()
    }
    fn place(&mut self, p: usize) -> bool {
        if self.outcome != Outcome::Playing || !self.board.put(p, self.turn) {
            return false;
        }
        self.history.push((p, self.turn));
        self.outcome = self.board.outcome(p, self.turn);
        self.win = self.board.winning_line(p, self.turn);
        self.turn = self.turn.other();
        true
    }
    fn play(&mut self, p: usize) -> Task<Message> {
        if !self.human_turn() {
            return Task::none();
        }
        if self.place(p) {
            self.status = format!("Đã đánh tại {}", coordinate(p));
            self.start_ai()
        } else {
            self.status = "Ô này không hợp lệ hoặc đã có quân.".into();
            Task::none()
        }
    }
    fn can_undo(&self) -> bool {
        if self.review.is_some() {
            return false;
        }
        if self.mode == Mode::TwoPlayers {
            !self.history.is_empty()
        } else {
            self.history.iter().any(|&(_, s)| s == self.human)
        }
    }
    fn undo(&mut self) -> Task<Message> {
        if !self.can_undo() {
            return Task::none();
        }
        self.stop();
        while let Some((p, s)) = self.history.pop() {
            self.board.remove(p);
            if self.mode == Mode::TwoPlayers || s == self.human {
                break;
            }
        }
        self.turn = if self.history.len() % 2 == 0 {
            Side::X
        } else {
            Side::O
        };
        self.outcome = Outcome::Playing;
        self.win.clear();
        self.status = "Đã hoàn tác".into();
        self.start_ai()
    }
    fn start_ai(&mut self) -> Task<Message> {
        if self.review.is_some() || !self.ai_turn() || self.thinking {
            return Task::none();
        }
        self.thinking = true;
        self.generation = self.generation.wrapping_add(1);
        self.cancel = Arc::new(AtomicBool::new(false));
        let (board, side, mode, config, cancel, id) = (
            self.board.clone(),
            self.turn,
            self.mode,
            self.config.clone(),
            self.cancel.clone(),
            self.generation,
        );
        self.status = if mode == Mode::AiProvider {
            format!("{} đang xử lý…", config.provider)
        } else {
            "Bot Rust đang suy nghĩ…".into()
        };
        let max_depth = self.max_depth;
        Task::perform(
            async move { run_bot(board, side, mode, config, max_depth, cancel).await },
            move |reply| Message::Done(id, reply),
        )
    }
    fn invalidate_connection(&mut self) {
        self.test_revision = self.test_revision.wrapping_add(1);
        self.connection = "Chưa kiểm tra".into();
    }
    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SidebarTab(tab) => {
                self.sidebar_tab = tab;
                Task::none()
            }
            Message::Review(ply) => {
                self.replay_started = None;
                self.review_at(ply)
            }
            Message::ReplayStart if self.replay_started.is_none() && !self.history.is_empty() => {
                let ply = self.review.as_ref().map_or(0, |(ply, _)| *ply);
                self.replay_started = Some(Instant::now());
                self.review_at(ply)
            }
            Message::ReplayTick(started) if self.replay_started == Some(started) => {
                self.review_at(self.visible_history().len() + 1)
            }
            Message::ReplayStop => {
                self.replay_started = None;
                Task::none()
            }
            Message::ReplayStart | Message::ReplayTick(_) => Task::none(),
            Message::Save => self.save_game(),
            Message::Open => self.open_game(),
            Message::SaveName(name) => {
                self.save_name = name.chars().take(80).collect();
                Task::none()
            }
            Message::SelectSave(save) => {
                self.selected_save = Some(save);
                Task::none()
            }
            Message::Hint => self.request_hint(),
            Message::HintReady(id, result) => {
                if id == self.generation && self.review.is_some() {
                    self.hint = Some(result.map_or_else(
                        || "Chưa tìm được gợi ý".into(),
                        |r| {
                            format!(
                                "Gợi ý · hàng {}, cột {} · sâu {} ply",
                                r.pos / N + 1,
                                r.pos % N + 1,
                                r.depth
                            )
                        },
                    ));
                }
                Task::none()
            }
            Message::Appearance(appearance) => {
                self.display.appearance = appearance;
                self.display.save();
                Task::none()
            }
            Message::Fullscreen(fullscreen) => {
                if self.fullscreen == fullscreen {
                    return Task::none();
                }
                self.fullscreen = fullscreen;
                window::latest().map(Message::FullscreenWindow)
            }
            Message::FullscreenWindow(Some(id)) => window::set_mode(
                id,
                if self.fullscreen {
                    window::Mode::Fullscreen
                } else {
                    window::Mode::Windowed
                },
            ),
            Message::FullscreenWindow(None) => Task::none(),
            Message::Play(p) => self.play(p),
            Message::New => {
                self.sidebar_tab = SidebarTab::Moves;
                self.reset()
            }
            Message::Undo => self.undo(),
            Message::SwapSide => {
                self.human = self.human.other();
                self.reset()
            }
            Message::Mode(m) => {
                if m == self.mode {
                    Task::none()
                } else {
                    self.mode = m;
                    self.reset()
                }
            }
            Message::Provider(p) => {
                if p != self.config.provider {
                    // Never silently carry another dialect's endpoint/model.
                    self.config = provider::Config::for_provider(p);
                    self.invalidate_connection();
                }
                Task::none()
            }
            Message::ProviderTimeout(t) => {
                self.config.timeout = t;
                self.invalidate_connection();
                Task::none()
            }
            Message::Base(s) => {
                self.config.base = s;
                self.invalidate_connection();
                Task::none()
            }
            Message::Model(s) => {
                self.config.model = s;
                self.invalidate_connection();
                Task::none()
            }
            Message::DepthChanged(depth) => {
                if self.review.is_some() {
                    self.stop();
                }
                self.max_depth = depth.clamp(1, engine::MAX_DEPTH);
                Task::none()
            }
            Message::Test => {
                self.test_revision = self.test_revision.wrapping_add(1);
                let id = self.test_revision;
                let config = self.config.clone();
                self.connection = "Đang kiểm tra…".into();
                Task::perform(async move { provider::test(&config).await }, move |r| {
                    Message::TestDone(id, r)
                })
            }
            Message::TestDone(id, r) => {
                if id == self.test_revision {
                    self.connection = match r {
                        Ok(s) => s,
                        Err(s) => format!("Lỗi: {s}"),
                    };
                }
                Task::none()
            }
            Message::Retry => self.start_ai(),
            Message::Done(id, reply) => {
                if id != self.generation || !self.thinking || !self.ai_turn() {
                    return Task::none();
                }
                self.thinking = false;
                match reply {
                    Some(r) if self.place(r.pos) => {
                        // The opponent picker already identifies the bot.
                        // Keep the result on one line so the counter stays above the buttons.
                        let pos = coordinate(r.pos);
                        self.status = match (self.mode, r.source.strip_prefix("Rust Expert · sâu "))
                        {
                            (Mode::Engine, Some(stats)) => format!("Sâu {stats} · {pos}"),
                            _ => format!("{} · {pos}", r.source),
                        };
                    }
                    _ => {
                        self.status = "Không lấy được nước đi. Chọn Thử lại hoặc Ván mới.".into();
                    }
                }
                Task::none()
            }
        }
    }
}
