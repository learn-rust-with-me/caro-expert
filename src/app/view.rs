//! Window layouts and match controls.
use caro_iced::{
    board::{MAX_SIZE, MIN_SIZE, Outcome, Side},
    engine,
};
use iced::widget::{
    button, canvas, column, container, pick_list, row, rule, scrollable, slider, space, text,
    text_input, tooltip,
};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};

use super::{Game, Message, Mode, export, history_list::HistoryList};
use crate::{
    arena_theme::{self as a, Appearance},
    locale::Language,
    provider, ui_board,
};

#[derive(Clone, Copy, PartialEq, Eq)]
struct BoardSize(usize);

impl std::fmt::Display for BoardSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{0} × {0}", self.0)
    }
}

#[derive(Clone, PartialEq)]
struct Choice<T> {
    value: T,
    label: String,
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

fn localized_pick_list<'a, T: Clone + PartialEq + 'a>(
    options: impl IntoIterator<Item = T>,
    selected: Option<T>,
    label: impl Fn(&T) -> String,
    on_select: impl Fn(T) -> Message + 'a,
) -> iced::widget::PickList<'a, Choice<T>, Vec<Choice<T>>, Choice<T>, Message> {
    let to_choice = |value| Choice {
        label: label(&value),
        value,
    };
    let selected = selected.map(&to_choice);
    let options = options.into_iter().map(to_choice).collect::<Vec<_>>();
    pick_list(options, selected, move |option| on_select(option.value))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SidebarTab {
    #[default]
    Moves,
    Library,
    Settings,
}

impl SidebarTab {
    const ALL: [Self; 3] = [Self::Moves, Self::Library, Self::Settings];

    fn label(self, language: Language) -> &'static str {
        match self {
            Self::Moves => language.choose("Nước đi", "Moves"),
            Self::Library => language.choose("Thư viện", "Library"),
            Self::Settings => language.choose("Thiết lập", "Settings"),
        }
    }
}

const SAVED_GAMES: &str = "saved-games";

pub(super) fn reveal_newest_save() -> iced::Task<Message> {
    iced::widget::operation::snap_to(SAVED_GAMES, scrollable::RelativeOffset::START)
}

impl Game {
    pub(super) fn heading(&self) -> String {
        let language = self.display.language;
        if let Some((ply, _)) = &self.review {
            return format!(
                "{} {ply}",
                language.choose("Xem lại · nước", "Review · move")
            );
        }
        let turn = self.turn.mark();
        match self.outcome {
            Outcome::Draw => language.choose("Hòa cờ", "Draw").into(),
            Outcome::Won(s) if self.mode == Mode::TwoPlayers => {
                format!("{} {}", s.mark(), language.choose("chiến thắng!", "wins!"))
            }
            Outcome::Won(s) if s == self.human => {
                language.choose("Bạn chiến thắng!", "You win!").into()
            }
            Outcome::Won(_) => language.choose("AI chiến thắng!", "AI wins!").into(),
            // Keep the Engine turn on one line. Its status below already
            // says the bot is thinking. Wrapping here shifts every control.
            Outcome::Playing if self.thinking && self.mode == Mode::Engine => {
                format!("{} {turn}", language.choose("Lượt", "Turn"))
            }
            Outcome::Playing if self.thinking => {
                format!("{turn} {}", language.choose("đang suy nghĩ", "is thinking"))
            }
            Outcome::Playing if self.ai_turn() => {
                language.choose("Đang chờ AI", "Waiting for AI").into()
            }
            Outcome::Playing => format!("{} {turn}", language.choose("Lượt", "Turn")),
        }
    }
    pub(crate) fn view(&self) -> Element<'_, Message> {
        let colors = ViewColors::from(self.display.appearance);
        if !matches!(self.export, export::State::Idle) {
            return self.export_view(colors);
        }
        let board = self.board_view();
        if self.fullscreen {
            let mut layout = column![self.fullscreen_header(colors), board].spacing(8);
            if !self.history.is_empty() {
                let mut footer = row![self.review_controls()]
                    .spacing(12)
                    .align_y(iced::Alignment::Center);
                if self.review.is_some() {
                    footer = footer.push(self.hint_button(Length::Shrink));
                    if let Some(hint) = &self.hint {
                        footer = footer.push(
                            text(hint.get(self.display.language))
                                .size(13)
                                .color(colors.muted),
                        );
                    }
                }
                layout = layout.push(footer);
            }
            return container(layout)
                .padding(10)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(a::backdrop)
                .into();
        }

        let match_area = row![board, self.sidebar(colors)]
            .spacing(16)
            .height(Length::Fill);
        container(column![self.header(colors), match_area].spacing(14))
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(a::backdrop)
            .into()
    }

    fn move_count(&self) -> String {
        format!(
            "{} / {} {}",
            self.visible_history().len(),
            self.board.area(),
            self.display.language.choose("nước", "moves"),
        )
    }

    fn board_view(&self) -> Element<'_, Message> {
        let board = canvas(ui_board::BoardView {
            board: self.review.as_ref().map_or(&self.board, |(_, board)| board),
            last: self.visible_history().last().map(|x| x.0),
            win: if self.review.is_some() {
                &[]
            } else {
                &self.win
            },
            interactive: self.human_turn(),
            appearance: self.display.appearance,
        })
        .width(Length::Fill)
        .height(Length::Fill);
        container(board)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(8)
            .style(a::board_panel)
            .into()
    }

    fn fullscreen_header(&self, colors: ViewColors) -> Element<'_, Message> {
        let language = self.display.language;
        let ViewColors {
            ink, muted, latest, ..
        } = colors;
        let mut bar = row![
            brand(colors.accent),
            text(self.heading()).font(a::bold()).size(18).color(ink),
            text(self.move_count()).size(14).color(muted),
        ]
        .spacing(14)
        .align_y(iced::Alignment::Center);
        if let Some(&(pos, side)) = self.visible_history().last() {
            bar = bar.push(
                text(format!(
                    "{} {:02} · {} · {} {}, {} {}",
                    language.choose("Nước", "Move"),
                    self.visible_history().len(),
                    side.mark(),
                    language.choose("Hàng", "Row"),
                    pos / self.board.size() + 1,
                    language.choose("cột", "column"),
                    pos % self.board.size() + 1
                ))
                .size(14)
                .color(latest),
            );
        }
        if self.review.is_none() && self.ai_turn() && !self.thinking {
            bar = bar.push(retry_button(language));
        }
        bar = bar.push(space::horizontal()).push(
            button(language.choose("Thoát toàn màn hình (Esc)", "Exit fullscreen (Esc)"))
                .padding(8)
                .style(a::secondary)
                .on_press(Message::Fullscreen(false)),
        );
        bar.into()
    }

    fn header(&self, colors: ViewColors) -> Element<'_, Message> {
        let language = self.display.language;
        row![
            row![
                container(space::horizontal())
                    .width(4)
                    .height(34)
                    .style(a::accent),
                column![
                    brand(colors.ink),
                    text(format!(
                        "{} · {}",
                        language.choose("Caro tự do", "Freestyle Caro"),
                        BoardSize(self.board.size())
                    ))
                    .size(13)
                    .color(colors.muted),
                ]
                .spacing(2),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
            space::horizontal(),
            localized_pick_list(
                Appearance::ALL,
                Some(self.display.appearance),
                |appearance| match appearance {
                    Appearance::Neon => "Neon Arena".into(),
                    Appearance::Classic => language.choose("Cổ điển", "Classic").into(),
                },
                Message::Appearance
            )
            .padding([9, 11])
            .style(a::select),
            button(language.choose("Toàn màn hình", "Fullscreen"))
                .padding([9, 12])
                .style(a::secondary)
                .on_press(Message::Fullscreen(true)),
            button(
                text(language.choose("Ván mới", "New game"))
                    .font(a::bold())
                    .size(15)
            )
            .padding([10, 17])
            .style(a::primary)
            .on_press(Message::New),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center)
        .width(Length::Fill)
        .into()
    }

    fn sidebar(&self, colors: ViewColors) -> Element<'_, Message> {
        let tabs = row(SidebarTab::ALL.map(|tab| {
            let label = tab.label(self.display.language);
            button(container(text(label).size(14)).center_x(Length::Fill))
                .width(Length::FillPortion(1))
                .padding([9, 3])
                .style(move |theme, status| a::tab(theme, status, self.sidebar_tab == tab))
                .on_press(Message::SidebarTab(tab))
                .into()
        }))
        .spacing(4);

        let body = match self.sidebar_tab {
            SidebarTab::Moves => column![self.review_controls(), self.move_history(colors)]
                .spacing(14)
                .into(),
            SidebarTab::Library => self.library(colors),
            SidebarTab::Settings => sidebar_scroll(self.match_settings(colors)).into(),
        };

        container(column![self.match_status(colors), tabs, body].spacing(12))
            .width(324)
            .height(Length::Fill)
            .padding(12)
            .style(a::panel)
            .into()
    }

    fn match_status(&self, colors: ViewColors) -> Element<'_, Message> {
        let language = self.display.language;
        let heading_color = if self.review.is_some() {
            colors.accent
        } else {
            match self.outcome {
                Outcome::Won(_) if colors.classic => a::GREEN,
                Outcome::Won(_) => a::WIN,
                Outcome::Draw => colors.latest,
                Outcome::Playing => colors.side(self.turn),
            }
        };
        let mut title = row![
            text(self.heading())
                .size(23)
                .font(a::bold())
                .color(heading_color)
        ]
        .align_y(iced::Alignment::Center)
        .spacing(8);
        if self.mode != Mode::TwoPlayers {
            title = title.push(space::horizontal()).push(
                text(format!(
                    "{} {}",
                    language.choose("Bạn", "You"),
                    self.human.mark()
                ))
                .size(13)
                .font(a::bold())
                .color(colors.side(self.human)),
            );
        }
        let action = if self.review.is_some() {
            self.hint_button(Length::Fill)
        } else {
            button(
                container(text(language.choose("Hoàn tác", "Undo")).size(14))
                    .center_x(Length::Fill),
            )
            .padding([7, 8])
            .style(a::secondary)
            .on_press_maybe(self.can_undo().then_some(Message::Undo))
        };
        let status_text = self.hint.as_ref().unwrap_or(&self.status).get(language);
        let mut status = column![
            row![
                text(self.mode.label(language)).size(13).color(colors.muted),
                space::horizontal(),
                text(self.move_count()).size(13).color(colors.muted),
            ]
            .spacing(8),
            title,
            text(status_text)
                .size(13)
                .color(colors.muted)
                .width(Length::Fill)
                .height(36),
            action.width(Length::Fill),
        ]
        .spacing(4);
        if self.review.is_none() && self.ai_turn() && !self.thinking {
            status = status.push(retry_button(language));
        }
        container(status)
            .width(Length::Fill)
            .padding(12)
            .style(a::history)
            .into()
    }

    fn saved_games(&self, colors: ViewColors) -> Element<'_, Message> {
        let language = self.display.language;
        if self.saves.is_empty() {
            return container(
                text(language.choose("Chưa có ván đã lưu", "No saved games"))
                    .size(14)
                    .color(colors.muted),
            )
            .center(Length::Fill)
            .into();
        }
        let entries = column(self.saves.iter().map(|saved| {
            let selected = self.selected_save.as_ref() == Some(saved);
            button(
                column![
                    text(saved.title(language))
                        .size(15)
                        .font(a::bold())
                        .width(Length::Fill)
                        .wrapping(text::Wrapping::WordOrGlyph),
                    text(saved.details(language))
                        .size(13)
                        .color(colors.muted)
                        .width(Length::Fill),
                ]
                .spacing(2),
            )
            .width(Length::Fill)
            .padding([7, 9])
            .style(move |theme, status| a::history_entry(theme, status, selected))
            .on_press_with(move || Message::SelectSave(saved.clone()))
            .into()
        }))
        .spacing(2);
        sidebar_scroll(entries.into()).id(SAVED_GAMES).into()
    }

    fn library(&self, colors: ViewColors) -> Element<'_, Message> {
        let language = self.display.language;
        column![
            row![
                text_input(
                    language.choose("Tên ván hiện tại", "Current game name"),
                    &self.save_name
                )
                .on_input(Message::SaveName)
                .width(Length::Fill)
                .padding(9)
                .style(a::input),
                button(language.choose("Lưu ván", "Save game"))
                    .padding([9, 12])
                    .style(a::primary)
                    .on_press(Message::Save),
            ]
            .spacing(8),
            rule::horizontal(1).style(a::divider),
            row![
                text(language.choose("Ván đã lưu", "Saved games"))
                    .size(16)
                    .font(a::bold())
                    .color(colors.ink),
                space::horizontal(),
                text(self.saves.len()).size(14).color(colors.muted),
            ]
            .align_y(iced::Alignment::Center),
            container(self.saved_games(colors))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(5)
                .style(a::history),
            row![
                button(language.choose("Mở ván", "Open game"))
                    .padding([8, 12])
                    .style(a::secondary)
                    .on_press_maybe(self.selected_save.is_some().then_some(Message::Open)),
                space::horizontal(),
                button(language.choose("Xuất dữ liệu chơi…", "Export game data…"))
                    .padding([8, 12])
                    .style(a::secondary)
                    .on_press_maybe(
                        self.can_export()
                            .then_some(Message::Export(export::Action::Choose))
                    ),
            ]
            .spacing(4),
            text(if self.thinking || self.replay_started.is_some() {
                language.choose(
                    "Chờ bot đi xong hoặc dừng phát lại để xuất.",
                    "Wait for the bot or stop replay to export.",
                )
            } else {
                language.choose(
                    "Xuất ZIP sẽ xóa các ván trong thư viện.",
                    "ZIP export will clear the game library.",
                )
            })
            .size(13)
            .color(colors.muted),
        ]
        .spacing(8)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn export_view(&self, colors: ViewColors) -> Element<'_, Message> {
        use export::{Action, State};
        let language = self.display.language;
        let mut panel = column![
            text(language.choose("Xuất dữ liệu chơi", "Export game data"))
                .size(22).font(a::bold()).color(colors.ink),
            rule::horizontal(1).style(a::divider),
        ].spacing(16);
        let close = |label: &'static str| button(label)
            .padding([9, 16]).style(a::secondary).on_press(Message::Export(Action::Close));
        let location = |path: &std::path::Path| text(path.display().to_string())
            .size(14).color(colors.accent).width(Length::Fill)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph);
        match &self.export {
            State::Idle => unreachable!(),
            State::Picking => {
                panel = panel.push(text(language.choose("Chọn nơi lưu tệp ZIP…", "Choose where to save the ZIP file…")));
            }
            State::Confirm(path) => {
                let count = self.saves.len();
                let saves = if count == 1 { "save" } else { "saves" };
                panel = panel
                    .push(text(language.choose(
                        format!("Tệp ZIP sẽ chứa toàn bộ thư viện ({count} bản lưu, gồm cả bản tự lưu) và ván đang chơi."),
                        format!("The ZIP will contain the entire library ({count} {saves} including autosaves) and the current game."),
                    )).color(colors.ink))
                    .push(location(path))
                    .push(text(language.choose(
                        "Sau khi kiểm tra tệp ZIP, CARO sẽ xóa các ván đã xuất khỏi thư viện và làm trống bàn cờ. Thiết lập vẫn được giữ lại.",
                        "After verifying the ZIP, CARO will delete the exported games from the library and clear the board. Settings will be kept.",
                    )).color(colors.ink))
                    .push(row![
                        space::horizontal(),
                        close(language.choose("Hủy", "Cancel")),
                        button(language.choose("Xuất và xóa", "Export and delete"))
                            .padding([9, 16]).style(a::primary).on_press(Message::Export(Action::Confirm)),
                    ].spacing(10));
            }
            State::Writing(path) => {
                panel = panel.push(text(language.choose("Đang xuất và kiểm tra tệp ZIP…", "Exporting and verifying the ZIP file…")))
                    .push(location(path));
            }
            State::Finished { path, message } => {
                panel = panel.push(text(message.get(language)).color(colors.ink))
                    .push(location(path))
                    .push(row![space::horizontal(), close(language.choose("Đóng", "Close"))]);
            }
        }
        container(
            container(scrollable(panel.width(Length::Fill)).style(a::scrollbar))
                .max_width(560).padding(24).style(a::panel)
        ).padding(24).center(Length::Fill).style(a::backdrop).into()
    }

    fn match_settings(&self, colors: ViewColors) -> Element<'_, Message> {
        let language = self.display.language;
        let ViewColors { muted, accent, .. } = colors;
        let mut settings = column![
            row![
                text(language.choose("Ngôn ngữ", "Language"))
                    .size(16)
                    .font(a::bold())
                    .color(colors.ink),
                space::horizontal(),
                pick_list(Language::ALL, Some(language), Message::Language)
                    .padding(9)
                    .style(a::select),
            ]
            .align_y(iced::Alignment::Center),
            rule::horizontal(1).style(a::divider),
            row![
                text(language.choose("Cỡ bàn cờ", "Board size"))
                    .size(16)
                    .font(a::bold())
                    .color(colors.ink),
                space::horizontal(),
                pick_list(
                    (MIN_SIZE..=MAX_SIZE).map(BoardSize).collect::<Vec<_>>(),
                    Some(BoardSize(self.next_board_size)),
                    |size| Message::BoardSizeChanged(size.0),
                )
                .padding(9)
                .style(a::select),
            ]
            .align_y(iced::Alignment::Center),
            text(language.choose(
                "Nhấn “Ván mới” để áp dụng cỡ bàn cờ.",
                "Select New game to apply the board size."
            ))
            .size(12)
            .color(muted),
            rule::horizontal(1).style(a::divider),
            text(language.choose("Đối thủ", "Opponent"))
                .size(16)
                .font(a::bold())
                .color(colors.ink),
            localized_pick_list(
                Mode::ALL,
                Some(self.mode),
                |mode| mode.label(language).into(),
                Message::Mode
            )
            .width(Length::Fill)
            .padding(9)
            .style(a::select),
            text(language.choose(
                "Đổi đối thủ sẽ bắt đầu ván mới.",
                "Changing the opponent starts a new game."
            ))
            .size(12)
            .color(muted),
        ]
        .spacing(9)
        .width(Length::Fill);
        if self.mode != Mode::TwoPlayers {
            let sides = row![
                text(language.choose("Bạn", "You")).size(14).color(muted),
                text(self.human.mark())
                    .size(16)
                    .font(a::bold())
                    .color(colors.side(self.human)),
                text("·").size(14).color(muted),
                text("AI").size(14).color(muted),
                text(self.human.other().mark())
                    .size(16)
                    .font(a::bold())
                    .color(colors.side(self.human.other())),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center);
            settings = settings
                .push(sides)
                .push(
                    button(language.choose("Đổi bên · ván mới", "Swap sides · new game"))
                        .padding([8, 12])
                        .style(a::secondary)
                        .on_press(Message::SwapSide),
                )
                .push(rule::horizontal(1).style(a::divider))
                .push(self.depth_controls(colors));
        }
        if self.mode == Mode::AiProvider {
            let provider_note = language.choose(
                "Chỉ dùng máy chủ tin cậy. Đổi provider đặt lại URL/model. Cấu hình áp dụng từ lượt sau.",
                "Use a trusted server. Switching providers resets the URL and model. Changes apply on the next turn.",
            );
            settings = settings
                .push(rule::horizontal(1).style(a::divider))
                .push(
                    text(language.choose("KẾT NỐI AI CỤC BỘ", "LOCAL AI CONNECTION"))
                        .size(13)
                        .font(a::bold())
                        .color(accent),
                )
                .push(
                    pick_list(
                        provider::Provider::ALL,
                        Some(self.config.provider),
                        Message::Provider,
                    )
                    .width(Length::Fill)
                    .padding(10)
                    .style(a::select),
                )
                .push(
                    text_input("http://127.0.0.1:port", &self.config.base)
                        .on_input(Message::Base)
                        .padding(9)
                        .style(a::input),
                )
                .push(
                    text_input(
                        language.choose("Tên model", "Model name"),
                        &self.config.model,
                    )
                    .on_input(Message::Model)
                    .padding(9)
                    .style(a::input),
                )
                .push(
                    text(language.choose(
                        "Timeout HTTP (không gồm Rust fallback)",
                        "HTTP timeout (excludes Rust fallback)",
                    ))
                    .size(12)
                    .color(muted),
                )
                .push(
                    localized_pick_list(
                        provider::RequestTimeout::ALL,
                        Some(self.config.timeout),
                        |timeout| {
                            format!(
                                "{} {}",
                                timeout.duration().as_secs(),
                                language.choose("giây", "seconds")
                            )
                        },
                        Message::ProviderTimeout,
                    )
                    .width(Length::Fill)
                    .padding(9)
                    .style(a::select),
                )
                .push(text(provider_note).size(12).color(muted))
                .push(
                    button(language.choose("Kiểm tra kết nối", "Test connection"))
                        .padding(9)
                        .style(a::secondary)
                        .on_press(Message::Test),
                )
                .push(text(self.connection.get(language)).size(13).color(muted));
        }
        settings.into()
    }

    fn move_history(&self, colors: ViewColors) -> Element<'_, Message> {
        let language = self.display.language;
        let title = text(language.choose("Lịch sử nước đi", "Move history"))
            .font(a::bold())
            .size(16)
            .color(colors.ink);
        if self.history.is_empty() {
            return column![
                title,
                text(language.choose("Chưa có nước đi", "No moves yet"))
                    .size(14)
                    .color(colors.muted)
            ]
            .spacing(4)
            .into();
        }

        let headings = row![
            text(language.choose("Nước", "Move"))
                .size(12)
                .color(colors.muted)
                .width(48),
            text(language.choose("Quân", "Side"))
                .size(12)
                .color(colors.muted)
                .width(52),
            text(language.choose("Hàng · Cột", "Row · Column"))
                .size(12)
                .color(colors.muted),
        ]
        .padding([4, 9]);
        let entries = HistoryList {
            board_size: self.board.size(),
            moves: &self.history,
            selected: self.visible_history().len(),
            side_colors: [colors.side(Side::X), colors.side(Side::O)],
            selected_color: colors.latest,
            language,
        };
        column![title, headings, sidebar_scroll(Element::new(entries))]
            .spacing(4)
            .height(Length::Fill)
            .into()
    }

    fn review_controls(&self) -> Element<'_, Message> {
        let language = self.display.language;
        let at = self.visible_history().len();
        let end = self.history.len();
        let playing = self.replay_started.is_some();
        let navigation = row([
            (
                ReplayIcon::Previous,
                language.choose("Trước · lùi một nước", "Previous move"),
                (at > 0).then_some(Message::Review(at.saturating_sub(1))),
            ),
            (
                ReplayIcon::Stop,
                language.choose("Dừng phát lại", "Stop replay"),
                playing.then_some(Message::ReplayStop),
            ),
            (
                ReplayIcon::Play,
                if self.review.is_some() {
                    language.choose("Chạy tiếp", "Resume replay")
                } else {
                    language.choose("Chạy lại từ đầu", "Replay from start")
                },
                (!playing && end > 0).then_some(Message::ReplayStart),
            ),
            (
                ReplayIcon::Next,
                language.choose("Sau · tiến một nước", "Next move"),
                (at < end).then_some(Message::Review(at + 1)),
            ),
        ]
        .map(|(icon, label, action)| icon.control(label, action)))
        .spacing(6);
        container(navigation).max_width(320).into()
    }

    fn hint_button(&self, width: Length) -> iced::widget::Button<'_, Message> {
        button(
            container(
                text(
                    self.display
                        .language
                        .choose("Gợi ý nước đi", "Suggest a move"),
                )
                .size(14),
            )
            .center_x(width),
        )
        .padding([7, 8])
        .style(a::secondary)
        .on_press_maybe(
            (self.hint.is_none() && self.replay_started.is_none()).then_some(Message::Hint),
        )
    }

    fn depth_controls(&self, colors: ViewColors) -> Element<'_, Message> {
        let language = self.display.language;
        let ViewColors {
            ink, muted, accent, ..
        } = colors;
        let label = if self.mode == Mode::AiProvider {
            language.choose("ĐỘ SÂU BOT DỰ PHÒNG", "FALLBACK BOT DEPTH")
        } else {
            language.choose("ĐỘ SÂU TÌM KIẾM", "SEARCH DEPTH")
        };
        let seconds = engine::BUDGET_MS as f32 / 1000.0;
        let budget = match language {
            Language::Vi => format!("{seconds:.1} giây / lượt").replace('.', ","),
            Language::En => format!("{seconds:.1} sec / turn"),
        };
        column![
            row![
                text(label).size(13).font(a::bold()).color(accent),
                space::horizontal(),
                text(format!("{} ply", self.max_depth))
                    .size(17)
                    .font(a::bold())
                    .color(ink),
            ]
            .align_y(iced::Alignment::Center),
            row![
                button(container(text("−").size(20)).center_x(Length::Fill))
                    .width(34)
                    .padding(3)
                    .style(a::secondary)
                    .on_press_maybe(
                        (self.max_depth > 1).then(|| Message::DepthChanged(self.max_depth - 1))
                    ),
                slider(1..=engine::MAX_DEPTH, self.max_depth, Message::DepthChanged)
                    .step(1u8)
                    .default(engine::DEFAULT_DEPTH)
                    .height(24)
                    .style(a::depth_slider),
                button(container(text("+").size(20)).center_x(Length::Fill))
                    .width(34)
                    .padding(3)
                    .style(a::secondary)
                    .on_press_maybe(
                        (self.max_depth < engine::MAX_DEPTH)
                            .then(|| Message::DepthChanged(self.max_depth + 1))
                    ),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            row![
                text("1 ply").size(12).color(muted),
                space::horizontal(),
                text(budget).size(12).color(muted),
                space::horizontal(),
                text(format!("{} ply", engine::MAX_DEPTH))
                    .size(12)
                    .color(muted),
            ]
            .padding([0, 42]),
        ]
        .spacing(4)
        .into()
    }
}

fn sidebar_scroll(content: Element<'_, Message>) -> scrollable::Scrollable<'_, Message> {
    scrollable(content)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .spacing(6),
        ))
        .style(a::scrollbar)
        .height(Length::Fill)
        .width(Length::Fill)
}

#[derive(Clone, Copy)]
enum ReplayIcon {
    Previous,
    Stop,
    Play,
    Next,
}

impl ReplayIcon {
    fn control(self, label: &'static str, action: Option<Message>) -> Element<'static, Message> {
        let icon = canvas(ReplayGlyph {
            icon: self,
            enabled: action.is_some(),
        })
        .width(18)
        .height(16);
        let control = button(container(icon).center_x(Length::Fill))
            .width(Length::FillPortion(1))
            .padding([10, 4])
            .style(move |theme, status| self.style(theme, status))
            .on_press_maybe(action);
        tooltip(control, text(label).size(13), tooltip::Position::Top)
            .delay(iced::time::Duration::from_millis(450))
            .gap(5)
            .padding(7)
            .style(a::history)
            .into()
    }

    fn style(self, theme: &Theme, status: button::Status) -> button::Style {
        if matches!(self, Self::Play) {
            return a::primary(theme, status);
        }
        // Keep the canvas foreground readable on the Classic pressed surface.
        let status = if theme.palette().background == a::PAPER && status == button::Status::Pressed
        {
            button::Status::Hovered
        } else {
            status
        };
        a::secondary(theme, status)
    }
}

struct ReplayGlyph {
    icon: ReplayIcon,
    enabled: bool,
}

impl canvas::Program<Message> for ReplayGlyph {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let state = if self.enabled {
            button::Status::Active
        } else {
            button::Status::Disabled
        };
        let ink = self.icon.style(theme, state).text_color;
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let triangle = |base, tip| {
            canvas::Path::new(|path| {
                path.move_to(Point::new(base, 2.0));
                path.line_to(Point::new(tip, 8.0));
                path.line_to(Point::new(base, 14.0));
                path.close();
            })
        };
        match self.icon {
            ReplayIcon::Previous => {
                frame.fill_rectangle(Point::new(3.0, 2.0), Size::new(2.0, 12.0), ink);
                frame.fill(&triangle(15.0, 5.0), ink);
            }
            ReplayIcon::Stop => {
                frame.fill_rectangle(Point::new(4.0, 3.0), Size::new(10.0, 10.0), ink);
            }
            ReplayIcon::Play => frame.fill(&triangle(4.0, 15.0), ink),
            ReplayIcon::Next => {
                frame.fill(&triangle(3.0, 13.0), ink);
                frame.fill_rectangle(Point::new(13.0, 2.0), Size::new(2.0, 12.0), ink);
            }
        }
        vec![frame.into_geometry()]
    }
}

fn brand(color: Color) -> iced::widget::Text<'static> {
    text("CARO").size(29).font(a::bold()).color(color)
}

fn retry_button<'a>(language: Language) -> iced::widget::Button<'a, Message> {
    button(language.choose("Thử lại AI", "Retry AI"))
        .on_press(Message::Retry)
        .padding(8)
        .style(a::primary)
}

#[derive(Clone, Copy)]
struct ViewColors {
    classic: bool,
    ink: Color,
    muted: Color,
    accent: Color,
    latest: Color,
}

impl From<Appearance> for ViewColors {
    fn from(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Classic => Self {
                classic: true,
                ink: a::INK,
                muted: a::OLIVE,
                accent: a::INK,
                latest: a::RED,
            },
            Appearance::Neon => Self {
                classic: false,
                ink: a::TEXT,
                muted: a::MUTED,
                accent: a::CYAN,
                latest: a::AMBER,
            },
        }
    }
}

impl ViewColors {
    fn side(self, side: Side) -> Color {
        if self.classic {
            match side {
                Side::X => a::INK,
                Side::O => a::WOOD_LINE,
            }
        } else {
            a::side_color(side)
        }
    }
}
