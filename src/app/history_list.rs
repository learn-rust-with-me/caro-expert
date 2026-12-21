//! Match history rows rendered inside the sidebar's native scrollable.
use caro_iced::board::Side;
use iced::{
    Color, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, layout, renderer,
        text::{self, Renderer as _},
        widget::{Tree, tree},
    },
    alignment, mouse, touch,
    widget::button,
    window,
};

use super::Message;
use crate::{arena_theme as a, locale::Language};

const ROW_HEIGHT: f32 = 32.0;
const ROW_PITCH: f32 = ROW_HEIGHT + 4.0;

pub(super) struct HistoryList<'a> {
    pub(super) board_size: usize,
    pub moves: &'a [(usize, Side)],
    pub selected: usize,
    pub side_colors: [Color; 2],
    pub selected_color: Color,
    pub language: Language,
}

pub(super) fn history_moves(
    history: &[(usize, Side)],
) -> impl Iterator<Item = (usize, usize, Side)> + '_ {
    history
        .iter()
        .enumerate()
        .rev()
        .map(|(i, &(p, side))| (i + 1, p, side))
}

#[derive(Default)]
struct State {
    hovered: Option<usize>,
    pressed: Option<usize>,
}

impl HistoryList<'_> {
    fn move_at(
        &self,
        bounds: Rectangle,
        viewport: &Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<usize> {
        let visible = bounds.intersection(viewport)?;
        let y = cursor.position_over(visible)?.y - bounds.y;
        if y % ROW_PITCH >= ROW_HEIGHT {
            return None;
        }
        self.moves
            .len()
            .checked_sub((y / ROW_PITCH) as usize)
            .filter(|&number| number > 0 && number != self.selected)
    }
}

impl Widget<Message, Theme, Renderer> for HistoryList<'_> {
    fn size(&self) -> Size<Length> {
        let height = (self.moves.len() as f32 * ROW_PITCH - (ROW_PITCH - ROW_HEIGHT)).max(0.0);
        Size::new(Length::Fill, height.into())
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = self.size();
        layout::Node::new(limits.resolve(size.width, size.height, Size::ZERO))
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(visible) = bounds.intersection(viewport) else {
            return;
        };
        // Scrollable passes the viewport in content coordinates. Skip straight
        // to the rows it intersects, even near the start of a full game.
        let first = ((visible.y - bounds.y) / ROW_PITCH).floor() as usize;
        let end = (((visible.y + visible.height - bounds.y) / ROW_PITCH).ceil() as usize)
            .min(self.moves.len());
        let hovered = self.move_at(bounds, viewport, cursor);
        let pressed = tree.state.downcast_ref::<State>().pressed;
        let font = renderer.default_font();

        for (index, (number, pos, side)) in history_moves(self.moves)
            .enumerate()
            .skip(first)
            .take(end.saturating_sub(first))
        {
            let selected = number == self.selected;
            let status = if hovered == Some(number) {
                if pressed == hovered {
                    button::Status::Pressed
                } else {
                    button::Status::Hovered
                }
            } else {
                button::Status::Active
            };
            let style = a::history_entry(theme, status, selected);
            let row = Rectangle {
                y: bounds.y + index as f32 * ROW_PITCH,
                height: ROW_HEIGHT,
                ..bounds
            };
            if !row.intersects(&visible) {
                continue;
            }
            if let Some(background) = style.background {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: row,
                        border: style.border,
                        ..renderer::Quad::default()
                    },
                    background,
                );
            }

            let mut label = |content, x, width, size, font, color, align_x| {
                let span = Rectangle {
                    x: if align_x == text::Alignment::Right {
                        x - width
                    } else {
                        x
                    },
                    width,
                    ..row
                };
                renderer.fill_text(
                    text::Text {
                        content,
                        bounds: span.size(),
                        size: Pixels(size),
                        line_height: text::LineHeight::default(),
                        font,
                        align_x,
                        align_y: alignment::Vertical::Center,
                        shaping: text::Shaping::Advanced,
                        wrapping: text::Wrapping::None,
                    },
                    Point::new(x, row.y + ROW_HEIGHT / 2.0),
                    color,
                    span,
                );
            };
            let x = row.x + 9.0;
            let left = text::Alignment::Left;
            label(
                format!("{number:02}"),
                x,
                48.0,
                14.0,
                font,
                style.text_color,
                left,
            );
            label(
                side.mark().into(),
                x + 48.0,
                52.0,
                16.0,
                a::bold(),
                self.side_colors[usize::from(side == Side::O)],
                left,
            );
            label(
                format!(
                    "{:02} · {:02}",
                    pos / self.board_size + 1,
                    pos % self.board_size + 1
                ),
                x + 100.0,
                76.0,
                14.0,
                font,
                style.text_color,
                left,
            );
            if selected {
                let caption = if number == self.moves.len() {
                    self.language.choose("Mới nhất", "Latest")
                } else {
                    self.language.choose("Đang xem", "Review")
                };
                label(
                    caption.into(),
                    row.x + row.width - 9.0,
                    76.0,
                    12.0,
                    font,
                    self.selected_color,
                    text::Alignment::Right,
                );
            }
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let hovered = self.move_at(layout.bounds(), viewport, cursor);
        let state = tree.state.downcast_mut::<State>();
        if state.hovered != hovered {
            state.hovered = hovered;
            if !matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
                shell.request_redraw();
            }
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                state.pressed = hovered;
                if hovered.is_some() {
                    shell.request_redraw();
                    if matches!(event, Event::Mouse(_)) {
                        shell.capture_event();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if let Some(pressed) = state.pressed.take() {
                    if hovered == Some(pressed) {
                        shell.publish(Message::Review(pressed));
                        shell.capture_event();
                    }
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { .. } | mouse::Event::CursorLeft)
            | Event::Touch(touch::Event::FingerMoved { .. } | touch::Event::FingerLost { .. }) => {
                if state.pressed.take().is_some() {
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.move_at(layout.bounds(), viewport, cursor).is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_test_maps_scrolled_rows_and_excludes_clipped_rows_and_gaps() {
        let moves = [(112, Side::X), (113, Side::O), (127, Side::X)];
        let list = HistoryList {
            board_size: 15,
            moves: &moves,
            selected: 1,
            side_colors: [Color::BLACK; 2],
            selected_color: Color::BLACK,
            language: Language::Vi,
        };
        let bounds = Rectangle {
            x: 10.0,
            y: 20.0,
            width: 280.0,
            height: 104.0,
        };
        let viewport = Rectangle {
            y: bounds.y + 30.0,
            height: 70.0,
            ..bounds
        };
        let hit = |y| {
            list.move_at(
                bounds,
                &viewport,
                mouse::Cursor::Available(Point::new(20.0, y)),
            )
        };

        assert_eq!(hit(40.0), None);
        assert_eq!(hit(51.0), Some(3));
        assert_eq!(hit(54.0), None);
        assert_eq!(hit(56.0), Some(2));
        assert_eq!(hit(96.0), None);
    }
}
