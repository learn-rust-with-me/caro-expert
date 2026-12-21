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

use super::{Game, Message, Mode, history_list::HistoryList};
use crate::{
    arena_theme::{self as a, Appearance},
    provider, ui_board,
};

#[derive(Clone, Copy, PartialEq, Eq)]
struct BoardSize(usize);

impl std::fmt::Display for BoardSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{0} × {0}", self.0)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SidebarTab {
    #[default]
    Moves,
    Library,
    Settings,
}

impl SidebarTab {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Moves, "Nước đi"),
        (Self::Library, "Thư viện"),
        (Self::Settings, "Thiết lập"),
    ];
}

impl Game {
    pub(super) fn heading(&self) -> String {
        if let Some((ply, _)) = &self.review {
            return format!("Xem lại · nước {ply}");
        }
        match self.outcome {
            Outcome::Draw => "Hòa cờ".into(),
            Outcome::Won(s) if self.mode == Mode::TwoPlayers => {
                format!("{} chiến thắng!", s.mark())
            }
            Outcome::Won(s) if s == self.human => "Bạn chiến thắng!".into(),
            Outcome::Won(_) => "AI chiến thắng!".into(),
            // Keep the Engine turn on one line. Its status below already
            // says the bot is thinking. Wrapping here shifts every control.
            Outcome::Playing if self.thinking && self.mode == Mode::Engine => {
                format!("Lượt {}", self.turn.mark())
            }
            Outcome::Playing if self.thinking => format!("{} đang suy nghĩ", self.turn.mark()),
            Outcome::Playing if self.ai_turn() => "Đang chờ AI".into(),
            Outcome::Playing => format!("Lượt {}", self.turn.mark()),
        }
    }
    pub(crate) fn view(&self) -> Element<'_, Message> {
        let colors = ViewColors::from(self.display.appearance);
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
                        footer = footer.push(text(hint.as_str()).size(13).color(colors.muted));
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
            "{} / {} nước",
            self.visible_history().len(),
            self.board.area()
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
                    "Nước {:02} · {} · Hàng {}, cột {}",
                    self.visible_history().len(),
                    side.mark(),
                    pos / self.board.size() + 1,
                    pos % self.board.size() + 1
                ))
                .size(14)
                .color(latest),
            );
        }
        if self.review.is_none() && self.ai_turn() && !self.thinking {
            bar = bar.push(retry_button());
        }
        bar = bar.push(space::horizontal()).push(
            button("Thoát toàn màn hình (Esc)")
                .padding(8)
                .style(a::secondary)
                .on_press(Message::Fullscreen(false)),
        );
        bar.into()
    }

    fn header(&self, colors: ViewColors) -> Element<'_, Message> {
        row![
            row![
                container(space::horizontal())
                    .width(4)
                    .height(34)
                    .style(a::accent),
                column![
                    brand(colors.ink),
                    text(format!("Caro tự do · {}", BoardSize(self.board.size())))
                        .size(13)
                        .color(colors.muted),
                ]
                .spacing(2),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
            space::horizontal(),
            pick_list(
                Appearance::ALL,
                Some(self.display.appearance),
                Message::Appearance
            )
            .padding([9, 11])
            .style(a::select),
            button("Toàn màn hình")
                .padding([9, 12])
                .style(a::secondary)
                .on_press(Message::Fullscreen(true)),
            button(text("Ván mới").font(a::bold()).size(15))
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
        let tabs = row(SidebarTab::ALL.map(|(tab, label)| {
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
            SidebarTab::Library => sidebar_scroll(self.library(colors)),
            SidebarTab::Settings => sidebar_scroll(self.match_settings(colors)),
        };

        container(column![self.match_status(colors), tabs, body].spacing(12))
            .width(324)
            .height(Length::Fill)
            .padding(12)
            .style(a::panel)
            .into()
    }

    fn match_status(&self, colors: ViewColors) -> Element<'_, Message> {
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
                text(format!("Bạn {}", self.human.mark()))
                    .size(13)
                    .font(a::bold())
                    .color(colors.side(self.human)),
            );
        }
        let action = if self.review.is_some() {
            self.hint_button(Length::Fill)
        } else {
            button(container(text("Hoàn tác").size(14)).center_x(Length::Fill))
                .padding([7, 8])
                .style(a::secondary)
                .on_press_maybe(self.can_undo().then_some(Message::Undo))
        };
        let status_text = self.hint.as_deref().unwrap_or(&self.status);
        let mut status = column![
            row![
                text(self.mode.to_string()).size(13).color(colors.muted),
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
            status = status.push(retry_button());
        }
        container(status)
            .width(Length::Fill)
            .padding(12)
            .style(a::history)
            .into()
    }

    fn library(&self, colors: ViewColors) -> Element<'_, Message> {
        column![
            column![
                text("Lưu ván đang chơi")
                    .size(16)
                    .font(a::bold())
                    .color(colors.ink),
                text_input("Tên ván", &self.save_name)
                    .on_input(Message::SaveName)
                    .padding(9)
                    .style(a::input),
                button("Lưu ván")
                    .padding([8, 12])
                    .style(a::primary)
                    .on_press(Message::Save),
            ]
            .spacing(8),
            rule::horizontal(1).style(a::divider),
            column![
                text("Ván đã lưu")
                    .size(16)
                    .font(a::bold())
                    .color(colors.ink),
                pick_list(
                    self.saves.as_slice(),
                    self.selected_save.as_ref(),
                    Message::SelectSave,
                )
                .placeholder(if self.saves.is_empty() {
                    "Chưa có ván đã lưu"
                } else {
                    "Chọn ván"
                })
                .width(Length::Fill)
                .padding(9)
                .style(a::select),
                button("Mở ván")
                    .padding([8, 12])
                    .style(a::secondary)
                    .on_press_maybe(self.selected_save.is_some().then_some(Message::Open)),
            ]
            .spacing(8),
        ]
        .spacing(14)
        .width(Length::Fill)
        .into()
    }

    fn match_settings(&self, colors: ViewColors) -> Element<'_, Message> {
        let ViewColors { muted, accent, .. } = colors;
        let mut settings = column![
            row![
                text("Cỡ bàn cờ").size(16).font(a::bold()).color(colors.ink),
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
            text("Nhấn “Ván mới” để áp dụng cỡ bàn cờ.")
                .size(12)
                .color(muted),
            rule::horizontal(1).style(a::divider),
            text("Đối thủ").size(16).font(a::bold()).color(colors.ink),
            pick_list(Mode::ALL, Some(self.mode), Message::Mode)
                .width(Length::Fill)
                .padding(9)
                .style(a::select),
            text("Đổi đối thủ sẽ bắt đầu ván mới.")
                .size(12)
                .color(muted),
        ]
        .spacing(9)
        .width(Length::Fill);
        if self.mode != Mode::TwoPlayers {
            let sides = row![
                text("Bạn").size(14).color(muted),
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
                    button("Đổi bên · ván mới")
                        .padding([8, 12])
                        .style(a::secondary)
                        .on_press(Message::SwapSide),
                )
                .push(rule::horizontal(1).style(a::divider))
                .push(self.depth_controls(colors));
        }
        if self.mode == Mode::AiProvider {
            let provider_note = concat!(
                "Chỉ dùng máy chủ tin cậy. ",
                "Đổi provider đặt lại URL/model; cấu hình áp dụng lượt sau."
            );
            settings = settings
                .push(rule::horizontal(1).style(a::divider))
                .push(
                    text("KẾT NỐI AI CỤC BỘ")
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
                    text_input("Tên model", &self.config.model)
                        .on_input(Message::Model)
                        .padding(9)
                        .style(a::input),
                )
                .push(
                    text("Timeout HTTP (không gồm Rust fallback)")
                        .size(12)
                        .color(muted),
                )
                .push(
                    pick_list(
                        provider::RequestTimeout::ALL,
                        Some(self.config.timeout),
                        Message::ProviderTimeout,
                    )
                    .width(Length::Fill)
                    .padding(9)
                    .style(a::select),
                )
                .push(text(provider_note).size(12).color(muted))
                .push(
                    button("Kiểm tra kết nối")
                        .padding(9)
                        .style(a::secondary)
                        .on_press(Message::Test),
                )
                .push(text(self.connection.as_str()).size(13).color(muted));
        }
        settings.into()
    }

    fn move_history(&self, colors: ViewColors) -> Element<'_, Message> {
        let title = text("Lịch sử nước đi")
            .font(a::bold())
            .size(16)
            .color(colors.ink);
        if self.history.is_empty() {
            return column![title, text("Chưa có nước đi").size(14).color(colors.muted)]
                .spacing(4)
                .into();
        }

        let headings = row![
            text("Nước").size(12).color(colors.muted).width(48),
            text("Quân").size(12).color(colors.muted).width(52),
            text("Hàng · Cột").size(12).color(colors.muted),
        ]
        .padding([4, 9]);
        let entries = HistoryList {
            board_size: self.board.size(),
            moves: &self.history,
            selected: self.visible_history().len(),
            side_colors: [colors.side(Side::X), colors.side(Side::O)],
            selected_color: colors.latest,
        };
        column![title, headings, sidebar_scroll(Element::new(entries))]
            .spacing(4)
            .height(Length::Fill)
            .into()
    }

    fn review_controls(&self) -> Element<'_, Message> {
        let at = self.visible_history().len();
        let end = self.history.len();
        let playing = self.replay_started.is_some();
        let navigation = row([
            (
                ReplayIcon::Previous,
                "Trước · lùi một nước",
                (at > 0).then_some(Message::Review(at.saturating_sub(1))),
            ),
            (
                ReplayIcon::Stop,
                "Dừng phát lại",
                playing.then_some(Message::ReplayStop),
            ),
            (
                ReplayIcon::Play,
                if self.review.is_some() {
                    "Chạy tiếp"
                } else {
                    "Chạy lại từ đầu"
                },
                (!playing && end > 0).then_some(Message::ReplayStart),
            ),
            (
                ReplayIcon::Next,
                "Sau · tiến một nước",
                (at < end).then_some(Message::Review(at + 1)),
            ),
        ]
        .map(|(icon, label, action)| icon.control(label, action)))
        .spacing(6);
        container(navigation).max_width(320).into()
    }

    fn hint_button(&self, width: Length) -> iced::widget::Button<'_, Message> {
        button(container(text("Gợi ý nước đi").size(14)).center_x(width))
            .padding([7, 8])
            .style(a::secondary)
            .on_press_maybe(
                (self.hint.is_none() && self.replay_started.is_none()).then_some(Message::Hint),
            )
    }

    fn depth_controls(&self, colors: ViewColors) -> Element<'_, Message> {
        let ViewColors {
            ink, muted, accent, ..
        } = colors;
        let label = if self.mode == Mode::AiProvider {
            "ĐỘ SÂU BOT DỰ PHÒNG"
        } else {
            "ĐỘ SÂU TÌM KIẾM"
        };
        let budget =
            format!("{:.1} giây / lượt", engine::BUDGET_MS as f32 / 1000.0).replace('.', ",");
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

fn sidebar_scroll(content: Element<'_, Message>) -> Element<'_, Message> {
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
        .into()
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

fn retry_button<'a>() -> iced::widget::Button<'a, Message> {
    button("Thử lại AI")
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
