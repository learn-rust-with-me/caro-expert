//! Window layouts and match controls.
use caro_iced::{
    board::{N, Outcome, Side},
    engine,
};
use iced::widget::{
    button, canvas, column, container, pick_list, row, rule, scrollable, slider, space, text,
    text_input,
};
use iced::{Color, Element, Length};

use super::{Game, Message, Mode};
use crate::{
    arena_theme::{self as a, Appearance},
    provider, ui_board,
};

// Only real moves from this game are shown, newest first.
pub(super) fn recent_moves(history: &[(usize, Side)]) -> Vec<(usize, usize, Side)> {
    history
        .iter()
        .enumerate()
        .rev()
        .take(6)
        .map(|(i, &(p, side))| (i + 1, p, side))
        .collect()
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
            if self.review.is_some() {
                layout = layout.push(self.review_controls());
            }
            return container(layout)
                .padding(10)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(a::backdrop)
                .into();
        }

        let match_area = row![board, self.sidebar(colors)]
            .spacing(14)
            .height(Length::Fill);
        container(column![self.header(colors), match_area].spacing(12))
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(a::backdrop)
            .into()
    }

    fn move_count(&self) -> String {
        format!("{} / {} nước", self.visible_history().len(), N * N)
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
                    pos / N + 1,
                    pos % N + 1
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
        let ViewColors { ink, muted, .. } = colors;
        let top = row![
            brand(colors.accent),
            text("15 × 15 · Gomoku tự do").size(14).color(muted),
            space::horizontal(),
            text("Giao diện").size(14).font(a::bold()).color(ink),
            pick_list(
                Appearance::ALL,
                Some(self.display.appearance),
                Message::Appearance
            )
            .padding(9)
            .style(a::select),
            button("Toàn màn hình")
                .padding(9)
                .style(a::secondary)
                .on_press(Message::Fullscreen(true)),
            button(text("Ván mới").font(a::bold()).size(15))
                .padding([9, 14])
                .style(a::primary)
                .on_press(Message::New)
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center)
        .width(Length::Fill);
        column![
            top,
            container(space::horizontal())
                .width(Length::Fill)
                .height(2)
                .style(a::accent)
        ]
        .spacing(9)
        .into()
    }

    fn sidebar(&self, colors: ViewColors) -> Element<'_, Message> {
        let ViewColors {
            classic,
            ink: _,
            muted,
            accent,
            latest,
        } = colors;
        let undo = button(container(text("Hoàn tác").size(14)).center_x(Length::Fill))
            .padding([10, 6])
            .width(Length::FillPortion(4))
            .style(a::secondary)
            .on_press_maybe(self.can_undo().then_some(Message::Undo));
        let swap = button(container(text("Đổi bên · ván mới").size(14)).center_x(Length::Fill))
            .padding([10, 6])
            .width(Length::FillPortion(5))
            .style(a::secondary)
            .on_press_maybe((self.mode != Mode::TwoPlayers).then_some(Message::SwapSide));
        let heading_color = match self.outcome {
            Outcome::Won(_) => {
                if classic {
                    a::GREEN
                } else {
                    a::WIN
                }
            }
            Outcome::Draw => latest,
            Outcome::Playing => colors.side(self.turn),
        };
        let mut settings = column![
            row![
                text(self.heading())
                    .size(23)
                    .font(a::bold())
                    .color(heading_color),
                space::horizontal(),
                text(self.move_count()).size(14).color(muted),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            container(text(self.status.as_str()).size(14).color(muted))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(if classic { a::CARD } else { a::PANEL }.into()),
                    ..Default::default()
                }),
            row![undo, swap].spacing(8),
            self.move_history(colors),
            self.review_controls(),
            text_input("Tên ván", &self.save_name)
                .on_input(Message::SaveName)
                .padding(7),
            pick_list(
                self.saves.as_slice(),
                self.selected_save.as_ref(),
                Message::SelectSave
            )
            .placeholder("Chưa có ván đã lưu")
            .width(Length::Fill),
            row![
                button("Lưu ván").on_press(Message::Save),
                button("Mở ván")
                    .on_press_maybe(self.selected_save.is_some().then_some(Message::Open))
            ]
            .spacing(6),
            rule::horizontal(1).style(a::divider),
            row![
                text("ĐỐI THỦ").size(13).font(a::bold()).color(accent),
                space::horizontal(),
                text("Đổi để tạo ván mới").size(12).color(muted),
            ]
            .align_y(iced::Alignment::Center),
            pick_list(Mode::ALL, Some(self.mode), Message::Mode)
                .width(Length::Fill)
                .padding(10)
                .style(a::select),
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
        if self.review.is_none() && self.ai_turn() && !self.thinking {
            settings = settings.push(retry_button());
        }

        // Leave a dedicated gutter even when the scroll thumb is hidden.
        // The settings should never move sideways when a game grows longer.
        settings = settings.padding(iced::Padding {
            right: 12.0,
            ..Default::default()
        });
        // Mark the handoff to the player. Changing the panel border also
        // repaints the whole panel when variable-width Engine stats appear
        // or clear, so their damage edge cannot bisect the buttons below.
        let returned =
            !classic && self.mode == Mode::Engine && self.board.count() > 0 && self.human_turn();
        container(
            scrollable(settings)
                .height(Length::Fill)
                .width(Length::Fill),
        )
        .width(340)
        .height(Length::Fill)
        .padding(12)
        .style(move |theme| {
            let mut style = a::panel(theme);
            if returned {
                style.border.color = a::side_color(self.human);
            }
            style
        })
        .into()
    }

    fn move_history(&self, colors: ViewColors) -> Element<'_, Message> {
        let ViewColors {
            classic,
            ink,
            muted,
            accent,
            latest,
        } = colors;
        let mut recent =
            column![text("NƯỚC ĐI").font(a::bold()).size(15).color(accent),].spacing(5);
        if self.visible_history().is_empty() {
            recent = recent.push(text("Chưa có nước đi").size(14).color(muted));
        } else {
            recent = recent.push(
                row![
                    text("Nước").size(13).color(muted).width(54),
                    text("Quân").size(13).color(muted).width(54),
                    text("Hàng · Cột").size(13).color(muted).width(Length::Fill),
                ]
                .padding([0, 8]),
            );
        }
        for (number, pos, side) in recent_moves(self.visible_history()) {
            let is_latest = number == self.visible_history().len();
            let chip = container(space::horizontal())
                .width(12)
                .height(12)
                .style(move |_| {
                    let color = if classic {
                        a::stone_color(side)
                    } else {
                        colors.side(side)
                    };
                    container::Style {
                        background: Some(color.into()),
                        border: iced::Border {
                            color: if classic { Color::BLACK } else { color },
                            width: 1.0,
                            radius: 6.0.into(),
                        },
                        ..Default::default()
                    }
                });
            let entry = row![
                text(format!("#{number:02}"))
                    .size(14)
                    .font(a::bold())
                    .width(54)
                    .color(ink),
                row![
                    chip,
                    text(side.mark())
                        .size(16)
                        .font(a::bold())
                        .color(colors.side(side))
                ]
                .width(54)
                .spacing(5)
                .align_y(iced::Alignment::Center),
                text(format!("{:02} · {:02}", pos / N + 1, pos % N + 1))
                    .size(15)
                    .width(Length::Fill)
                    .color(ink),
                text(if is_latest { "Mới nhất" } else { "" })
                    .size(12)
                    .color(latest),
            ]
            .align_y(iced::Alignment::Center);
            recent = recent.push(
                container(entry)
                    .padding([3, 8])
                    .width(Length::Fill)
                    .style(move |theme| a::move_row(theme, is_latest)),
            );
        }
        container(recent)
            .padding(9)
            .width(Length::Fill)
            .style(a::history)
            .into()
    }

    fn review_controls(&self) -> Element<'_, Message> {
        let at = self.visible_history().len();
        let end = self.history.len();
        let navigation = row![
            button("Đầu").on_press_maybe((at > 0).then_some(Message::Review(0))),
            button("Lùi").on_press_maybe((at > 0).then_some(Message::Review(at.saturating_sub(1)))),
            button("Tiến").on_press_maybe((at < end).then_some(Message::Review(at + 1))),
            button("Hiện tại").on_press_maybe((at < end).then_some(Message::Review(end)))
        ]
        .spacing(4);
        let mut controls = column![navigation].spacing(4);
        if self.review.is_some() {
            controls = controls.push(
                button("Gợi ý nước đi")
                    .on_press_maybe(self.hint.is_none().then_some(Message::Hint)),
            );
            if let Some(hint) = &self.hint {
                controls = controls.push(text(hint.as_str()));
            }
        }
        controls.into()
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

fn brand(color: Color) -> iced::widget::Text<'static> {
    text("CARO").size(36).font(a::bold()).color(color)
}

fn retry_button<'a>() -> iced::widget::Button<'a, Message> {
    button("Th? l?i AI")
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
