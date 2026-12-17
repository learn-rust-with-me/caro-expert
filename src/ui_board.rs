use crate::{
    app::Message,
    arena_theme as a,
    board::{AREA, Board, N, Side},
};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke};
use iced::{Color, Pixels, Point, Rectangle, Renderer, Size, Theme, mouse};
use std::cell::{Cell, RefCell};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Placement {
    #[default]
    Cell,
    Intersection,
}

pub struct BoardView<'a> {
    pub board: &'a Board,
    pub last: Option<usize>,
    pub win: &'a [usize],
    pub interactive: bool,
    pub appearance: a::Appearance,
    pub placement: Placement,
}
// Keep the immutable grid/labels cached across moves. A changed full-canvas
// cached group causes full bounds damage on Tiny-Skia; cache pieces only
// within their occupied-cell union. Snapshot comparison includes undo/swap/win.
pub struct BoardState {
    grid_geometry: canvas::Cache,
    piece_geometry: canvas::Cache,
    snapshot: RefCell<Option<BoardSnapshot>>,
    drawn_hover: Cell<Option<usize>>,
}
impl Default for BoardState {
    fn default() -> Self {
        Self {
            grid_geometry: canvas::Cache::new(),
            piece_geometry: canvas::Cache::new(),
            snapshot: RefCell::new(None),
            drawn_hover: Cell::new(None),
        }
    }
}
struct BoardSnapshot {
    board: Board,
    last: Option<usize>,
    win: Vec<usize>,
    appearance: a::Appearance,
    placement: Placement,
}
impl BoardState {
    fn sync(&self, view: &BoardView<'_>) -> bool {
        let mut snapshot = self.snapshot.borrow_mut();
        if snapshot
            .as_ref()
            .is_some_and(|old| old.appearance != view.appearance || old.placement != view.placement)
        {
            self.grid_geometry.clear();
        }
        if snapshot.as_ref().is_some_and(|old| {
            &old.board == view.board
                && old.last == view.last
                && old.win.as_slice() == view.win
                && old.appearance == view.appearance
                && old.placement == view.placement
        }) {
            return false;
        }
        self.piece_geometry.clear();
        *snapshot = Some(BoardSnapshot {
            board: view.board.clone(),
            last: view.last,
            win: view.win.to_vec(),
            appearance: view.appearance,
            placement: view.placement,
        });
        true
    }
}
impl BoardView<'_> {
    fn hover(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        if !self.interactive {
            return None;
        }
        cursor
            .position_in(bounds)
            .and_then(|p| Grid::new(bounds).at(p))
            .filter(|&p| self.board.empty(p))
    }
}
#[derive(Clone, Copy)]
struct Grid {
    x: f32,
    y: f32,
    cell: f32,
}
impl Grid {
    fn new(b: Rectangle) -> Self {
        let label_margin = 28.0;
        let edge_margin = 8.0;
        let side = (b.width.min(b.height) - label_margin - edge_margin).max(1.0);
        Self {
            x: (b.width - side + label_margin - edge_margin) / 2.0,
            y: (b.height - side + label_margin - edge_margin) / 2.0,
            cell: side / N as f32,
        }
    }
    fn origin(self, p: usize) -> Point {
        Point::new(
            self.x + (p % N) as f32 * self.cell,
            self.y + (p / N) as f32 * self.cell,
        )
    }
    fn center(self, p: usize) -> Point {
        let o = self.origin(p);
        Point::new(o.x + self.cell / 2.0, o.y + self.cell / 2.0)
    }
    fn lattice(self, placement: Placement) -> (f32, f32, f32, f32, usize) {
        match placement {
            Placement::Cell => (
                self.x,
                self.y,
                self.x + N as f32 * self.cell,
                self.y + N as f32 * self.cell,
                N + 1,
            ),
            Placement::Intersection => {
                let first = self.center(0);
                let last = self.center(AREA - 1);
                (first.x, first.y, last.x, last.y, N)
            }
        }
    }
    fn cell_bounds(self, p: usize) -> Rectangle {
        Rectangle::new(self.origin(p), Size::new(self.cell, self.cell))
    }
    // Snap paint edges independently of logical hit testing. This targets the
    // observed 1x X11 fractional lattice repaint; other DPI factors need UAT.
    fn x_edge(self, i: usize) -> f32 {
        (self.x + i as f32 * self.cell).round()
    }
    fn y_edge(self, i: usize) -> f32 {
        (self.y + i as f32 * self.cell).round()
    }
    fn raster_cell(self, p: usize) -> Rectangle {
        let (c, r) = (p % N, p / N);
        Rectangle::new(
            Point::new(self.x_edge(c), self.y_edge(r)),
            Size::new(
                self.x_edge(c + 1) - self.x_edge(c),
                self.y_edge(r + 1) - self.y_edge(r),
            ),
        )
    }
    // Partition only the canvas area outside the opaque snapped grid. The
    // strips cannot intersect board interior or one another. The container's
    // 10px padding is a dark theme gutter; no full-panel background is needed.
    fn panel_margins(self, size: Size) -> [Rectangle; 4] {
        let w = size.width.max(0.0);
        let h = size.height.max(0.0);
        let l = self.x_edge(0).clamp(0.0, w);
        let r = self.x_edge(N).clamp(l, w);
        let t = self.y_edge(0).clamp(0.0, h);
        let b = self.y_edge(N).clamp(t, h);
        [
            Rectangle {
                x: 0.0,
                y: 0.0,
                width: w,
                height: t,
            },
            Rectangle {
                x: 0.0,
                y: b,
                width: w,
                height: h - b,
            },
            Rectangle {
                x: 0.0,
                y: t,
                width: l,
                height: b - t,
            },
            Rectangle {
                x: r,
                y: t,
                width: w - r,
                height: b - t,
            },
        ]
    }
    fn hover_bounds(self, p: usize) -> Option<Rectangle> {
        let r = self.raster_cell(p);
        (r.width >= 8.0 && r.height >= 8.0).then(|| Rectangle {
            x: r.x + 3.0,
            y: r.y + 3.0,
            width: r.width - 6.0,
            height: r.height - 6.0,
        })
    }
    fn piece_bounds(self, snapshot: &BoardSnapshot) -> Option<Rectangle> {
        (0..AREA)
            .filter(|&p| {
                snapshot.board.at(p).is_some()
                    || snapshot.last == Some(p)
                    || snapshot.win.contains(&p)
            })
            .map(|p| self.cell_bounds(p))
            .reduce(|a, b| a.union(&b))
    }
    fn at(self, p: Point) -> Option<usize> {
        let x = (p.x - self.x) / self.cell;
        let y = (p.y - self.y) / self.cell;
        if x >= 0.0 && y >= 0.0 && x < N as f32 && y < N as f32 {
            Some(y.floor() as usize * N + x.floor() as usize)
        } else {
            None
        }
    }
}
fn line(frame: &mut Frame, a: Point, b: Point, color: Color, width: f32) {
    frame.stroke(
        &Path::line(a, b),
        Stroke::default().with_color(color).with_width(width),
    );
}
fn mark(frame: &mut Frame, center: Point, cell: f32, side: Side, color: Color) {
    let r = cell * 0.245;
    let w = (cell * 0.083).clamp(1.4, 4.6);
    // Bounded, cached neon halos rather than per-frame blur or animation.
    let paths = match side {
        Side::X => vec![
            Path::line(
                Point::new(center.x - r, center.y - r),
                Point::new(center.x + r, center.y + r),
            ),
            Path::line(
                Point::new(center.x - r, center.y + r),
                Point::new(center.x + r, center.y - r),
            ),
        ],
        Side::O => vec![Path::circle(center, r)],
    };
    for (width, ink) in [
        (w + cell * 0.16, a::alpha(color, 0.07)),
        (w + cell * 0.075, a::alpha(color, 0.24)),
        (w, color),
    ] {
        let stroke = Stroke::default()
            .with_color(ink)
            .with_width(width)
            .with_line_cap(canvas::LineCap::Round);
        for path in &paths {
            frame.stroke(path, stroke.clone());
        }
    }
}
fn stone(frame: &mut Frame, center: Point, cell: f32, side: Side) {
    let (base, sheen) = match side {
        Side::X => (a::BLACK_STONE, Color::from_rgb8(72, 77, 70)),
        Side::O => (a::WHITE_STONE, Color::WHITE),
    };
    let radius = cell * 0.33;
    frame.fill(&Path::circle(center, radius), base);
    frame.stroke(
        &Path::circle(center, radius),
        Stroke::default().with_color(a::WOOD_LINE).with_width(1.0),
    );
    let light = center - iced::Vector::new(radius * 0.24, radius * 0.26);
    frame.fill(&Path::circle(light, radius * 0.46), a::alpha(sheen, 0.55));
}

fn latest_marker(frame: &mut Frame, center: Point, cell: f32, color: Color) {
    frame.stroke(
        &Path::circle(center, cell * 0.40),
        Stroke::default()
            .with_color(color)
            .with_width((cell * 0.062).clamp(1.0, 3.0)),
    );
    frame.fill(&Path::circle(center, (cell * 0.055).clamp(1.1, 2.7)), color);
}
impl canvas::Program<Message> for BoardView<'_> {
    type State = BoardState;
    fn update(
        &self,
        state: &mut BoardState,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let hover = self.hover(bounds, cursor);
        if matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        ) {
            if let Some(p) = hover {
                return Some(Action::publish(Message::Play(p)).and_capture());
            }
        }
        // Adjacent empty cells have the same Pointer interaction. Request a
        // redraw on actual hover transitions without a Game message.
        if matches!(event, Event::Mouse(_)) && hover != state.drawn_hover.get() {
            return Some(Action::request_redraw());
        }
        None
    }
    fn mouse_interaction(
        &self,
        _state: &BoardState,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.hover(bounds, cursor).is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
    fn draw(
        &self,
        state: &BoardState,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        state.sync(self);
        let snapshot = state.snapshot.borrow();
        let snapshot = snapshot.as_ref().expect("synced board snapshot");
        let g = Grid::new(bounds);
        let classic = self.appearance == a::Appearance::Classic;
        let board_color = if classic { a::WOOD } else { a::GRID };
        let margin_color = if classic { a::WOOD } else { a::PANEL };
        let label_color = if classic { a::WOOD_LINE } else { a::MUTED };
        let latest_color = if classic { a::RED } else { a::AMBER };
        let win_color = if classic { a::GREEN } else { a::WIN };
        let label_size = (g.cell * 0.36).clamp(10.0, 15.0);
        let col_label = |i| Point::new(g.center(i).x - label_size * 0.54, g.y - label_size - 6.0);
        let row_label = |i| {
            Point::new(
                g.x - label_size * 1.3 - 5.0,
                g.center(i * N).y - label_size * 0.55,
            )
        };
        let board_geometry = state.grid_geometry.draw(renderer, bounds.size(), |f| {
            let (left, top, right, bottom) = (g.x_edge(0), g.y_edge(0), g.x_edge(N), g.y_edge(N));
            let size = Size::new((right - left).max(1.0), (bottom - top).max(1.0));
            for margin in g.panel_margins(bounds.size()) {
                if margin.width > 0.0 && margin.height > 0.0 {
                    f.fill_rectangle(Point::new(margin.x, margin.y), margin.size(), margin_color);
                }
            }
            f.fill_rectangle(Point::new(left, top), size, board_color);
            // Use the same cell centers for intersection lines, pieces, and hit targets.
            let (x0, y0, x1, y1, lines) = g.lattice(self.placement);
            let start = Point::new(x0.round(), y0.round());
            let end = Point::new(x1.round().min(right - 1.0), y1.round().min(bottom - 1.0));
            for i in 0..lines {
                let c = if classic {
                    a::WOOD_LINE
                } else if i == 0 || i + 1 == lines {
                    a::GRID_EDGE
                } else {
                    a::GRID_LINE
                };
                let x = (x0 + i as f32 * g.cell).round().min(end.x);
                let y = (y0 + i as f32 * g.cell).round().min(end.y);
                f.fill_rectangle(
                    Point::new(x, start.y),
                    Size::new(1.0, (end.y - start.y + 1.0).max(1.0)),
                    c,
                );
                f.fill_rectangle(
                    Point::new(start.x, y),
                    Size::new((end.x - start.x + 1.0).max(1.0), 1.0),
                    c,
                );
            }
            if self.placement == Placement::Intersection {
                for row in [3, 7, 11] {
                    for col in [3, 7, 11] {
                        f.fill(
                            &Path::circle(g.center(row * N + col), (g.cell * 0.07).clamp(1.5, 3.5)),
                            label_color,
                        );
                    }
                }
            }
            for i in 0..N {
                let label = format!("{:02}", i + 1);
                f.fill_text(canvas::Text {
                    content: label.clone(),
                    position: col_label(i),
                    color: label_color,
                    size: Pixels(label_size),
                    ..Default::default()
                });
                f.fill_text(canvas::Text {
                    content: label,
                    position: row_label(i),
                    color: label_color,
                    size: Pixels(label_size),
                    ..Default::default()
                });
            }
        });
        // Tiny-Skia also records a text group for a canvas with no labels.
        // Keep both slots stable so hover and resets don't shift panel text
        // in the renderer's positional diff. Empty live frames paint nothing.
        let empty_layer = || Frame::new(renderer, Size::ZERO).into_geometry();
        let mut layers = vec![board_geometry];
        if let Some(damage_bounds) = g.piece_bounds(snapshot) {
            // Reuse unchanged pieces on hover/status redraws; invalidate only
            // on visual snapshot changes. Bounds changes invalidate via Iced.
            // This is an experiment: cached union damage may cost more on moves.
            let piece_geometry =
                state
                    .piece_geometry
                    .draw_with_bounds(renderer, damage_bounds, |f| {
                        let inset = 1.25_f32.min(g.cell * 0.15);
                        let interior = Size::new(g.cell - 2.0 * inset, g.cell - 2.0 * inset);
                        for p in 0..AREA {
                            let c = if snapshot.win.contains(&p) {
                                Some(a::alpha(win_color, 0.19))
                            } else if classic || self.placement == Placement::Intersection {
                                None
                            } else if Some(p) == snapshot.last {
                                Some(a::alpha(a::GRID_EDGE, 0.20))
                            } else {
                                snapshot.board.at(p).map(|s| {
                                    a::alpha(
                                        a::side_color(s),
                                        if s == Side::O { 0.10 } else { 0.04 },
                                    )
                                })
                            };
                            if let Some(c) = c {
                                let o = g.origin(p);
                                f.fill_rectangle(Point::new(o.x + inset, o.y + inset), interior, c);
                            }
                        }
                        for p in 0..AREA {
                            if let Some(side) = snapshot.board.at(p) {
                                let c = if snapshot.win.contains(&p) {
                                    a::WIN
                                } else {
                                    a::side_color(side)
                                };
                                if classic {
                                    stone(f, g.center(p), g.cell, side);
                                } else {
                                    mark(f, g.center(p), g.cell, side, c);
                                }
                                if Some(p) == snapshot.last {
                                    latest_marker(f, g.center(p), g.cell, latest_color);
                                }
                            }
                        }
                        if let (Some(&first), Some(&last)) =
                            (snapshot.win.first(), snapshot.win.last())
                        {
                            line(
                                f,
                                g.center(first),
                                g.center(last),
                                a::alpha(win_color, 0.38),
                                5.0,
                            );
                            line(f, g.center(first), g.center(last), win_color, 2.0);
                        }
                    });
            layers.push(piece_geometry);
        } else {
            layers.push(empty_layer());
        }
        for label in [
            self.last.map(|p| col_label(p % N)),
            self.last.map(|p| row_label(p / N)),
        ] {
            let Some(label) = label else {
                layers.push(empty_layer());
                continue;
            };
            let underline = Rectangle::new(
                label + iced::Vector::new(0.0, label_size + 1.0),
                Size::new(label_size * 1.12, 2.0),
            );
            let mut frame = Frame::with_bounds(renderer, underline);
            frame.fill_rectangle(
                Point::new(underline.x, underline.y),
                underline.size(),
                latest_color,
            );
            layers.push(frame.into_geometry());
        }
        let hover = self.hover(bounds, cursor);
        state.drawn_hover.set(hover);
        if let Some((p, r)) = hover.and_then(|p| g.hover_bounds(p).map(|r| (p, r))) {
            // Filled integer-aligned border with a three-pixel lattice guard.
            // Merged adjacent damage may cross a grid line; the static opaque
            // strips above are intended to restore the same coverage.
            let mut overlay = Frame::with_bounds(renderer, r);
            if self.placement == Placement::Intersection || classic {
                let radius = g.cell * 0.29;
                overlay.fill(
                    &Path::circle(g.center(p), radius),
                    a::alpha(label_color, 0.20),
                );
                overlay.stroke(
                    &Path::circle(g.center(p), radius),
                    Stroke::default()
                        .with_color(if classic { a::RED } else { a::CYAN })
                        .with_width(2.0),
                );
            } else {
                overlay.fill_rectangle(Point::new(r.x, r.y), r.size(), a::CYAN);
                overlay.fill_rectangle(
                    Point::new(r.x + 1.0, r.y + 1.0),
                    Size::new((r.width - 2.0).max(0.1), (r.height - 2.0).max(0.1)),
                    a::HOVER,
                );
                overlay.fill(
                    &Path::circle(g.center(p), (g.cell * 0.08).clamp(1.5, 3.0)),
                    a::CYAN,
                );
            }
            layers.push(overlay.into_geometry());
        } else {
            layers.push(empty_layer());
        }
        layers
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_invalidates_on_board_visual_changes() {
        fn view<'a>(
            board: &'a Board,
            last: Option<usize>,
            win: &'a [usize],
            interactive: bool,
        ) -> BoardView<'a> {
            BoardView {
                board,
                last,
                win,
                interactive,
                appearance: a::Appearance::Neon,
                placement: Placement::Cell,
            }
        }
        let state = BoardState::default();
        let mut b = Board::default();
        assert!(state.sync(&view(&b, None, &[], true)));
        assert!(!state.sync(&view(&b, None, &[], false)));
        b.put(112, Side::X);
        assert!(state.sync(&view(&b, Some(112), &[], false)));
        assert!(!state.sync(&view(&b, Some(112), &[], true)));
        assert!(state.sync(&view(&b, None, &[], true)));
        assert!(state.sync(&view(&b, None, &[112], true)));
        b.remove(112);
        b.put(113, Side::X);
        assert!(state.sync(&view(&b, None, &[112], true)));
        assert!(state.sync(&view(&Board::default(), None, &[], true)));
    }
    #[test]
    fn live_piece_damage_stays_within_occupied_cell_bounds() {
        let g = Grid::new(Rectangle {
            x: 0.0,
            y: 0.0,
            width: 600.0,
            height: 560.0,
        });
        let mut s = BoardSnapshot {
            board: Board::default(),
            last: None,
            win: vec![],
            appearance: a::Appearance::Neon,
            placement: Placement::Cell,
        };
        assert!(g.piece_bounds(&s).is_none());
        s.board.put(112, Side::X);
        s.last = Some(112);
        assert_eq!(g.piece_bounds(&s), Some(g.cell_bounds(112)));
        s.board.put(113, Side::O);
        s.last = Some(113);
        assert_eq!(
            g.piece_bounds(&s),
            Some(g.cell_bounds(112).union(&g.cell_bounds(113)))
        );
        s.win = vec![0, AREA - 1];
        assert_eq!(
            g.piece_bounds(&s),
            Some(g.cell_bounds(0).union(&g.cell_bounds(AREA - 1)))
        );
        s = BoardSnapshot {
            board: Board::default(),
            last: None,
            win: vec![],
            appearance: a::Appearance::Neon,
            placement: Placement::Cell,
        };
        assert!(g.piece_bounds(&s).is_none());
    }
    #[test]
    fn panel_margins_partition_without_board_overdraw() {
        fn area(r: Rectangle) -> f32 {
            r.width * r.height
        }
        for (width, height) in [
            (520.0, 500.0),
            (900.0, 680.0),
            (360.0, 420.0),
            (780.0, 440.0),
            (903.5, 687.25),
        ] {
            let size = Size::new(width, height);
            let g = Grid::new(Rectangle {
                x: 0.0,
                y: 0.0,
                width,
                height,
            });
            let board = Rectangle {
                x: g.x_edge(0),
                y: g.y_edge(0),
                width: g.x_edge(N) - g.x_edge(0),
                height: g.y_edge(N) - g.y_edge(0),
            };
            let margins = g.panel_margins(size);
            let outer = Rectangle {
                x: 0.0,
                y: 0.0,
                width,
                height,
            };
            for (i, m) in margins.iter().enumerate() {
                assert!(m.width >= 0.0 && m.height >= 0.0);
                assert!(
                    m.x >= outer.x
                        && m.y >= outer.y
                        && m.x + m.width <= width + 0.001
                        && m.y + m.height <= height + 0.001
                );
                assert!(m.intersection(&board).map_or(true, |r| area(r) == 0.0));
                for other in &margins[..i] {
                    assert!(m.intersection(other).map_or(true, |r| area(r) == 0.0));
                }
            }
            assert!(
                (margins.into_iter().map(area).sum::<f32>() + area(board) - width * height).abs()
                    < 0.25
            );
        }
    }
    #[test]
    fn raster_lattice_and_hover_guard_are_integer_aligned() {
        for (width, height) in [
            (520.0, 500.0),
            (900.0, 680.0),
            (360.0, 420.0),
            (780.0, 440.0),
            (903.5, 687.25),
        ] {
            let g = Grid::new(Rectangle {
                x: 0.0,
                y: 0.0,
                width,
                height,
            });
            for i in 0..=N {
                assert!((g.x_edge(i) - (g.x + i as f32 * g.cell)).abs() <= 0.5);
                assert!((g.y_edge(i) - (g.y + i as f32 * g.cell)).abs() <= 0.5);
            }
            for p in 0..AREA {
                let cell = g.raster_cell(p);
                let hover = g.hover_bounds(p).expect("desktop-size cell");
                for v in [
                    cell.x,
                    cell.y,
                    cell.width,
                    cell.height,
                    hover.x,
                    hover.y,
                    hover.width,
                    hover.height,
                ] {
                    assert_eq!(v.fract(), 0.0);
                }
                assert_eq!(hover.x - cell.x, 3.0);
                assert_eq!(hover.y - cell.y, 3.0);
                assert_eq!(cell.x + cell.width - hover.x - hover.width, 3.0);
                assert_eq!(cell.y + cell.height - hover.y - hover.height, 3.0);
                assert_eq!(g.at(g.center(p)), Some(p));
            }
        }
    }
    #[test]
    fn intersection_lattice_matches_hit_targets_including_corners() {
        for (width, height) in [(502.0, 439.0), (802.0, 659.0), (1010.0, 875.0)] {
            let g = Grid::new(Rectangle::new(Point::ORIGIN, Size::new(width, height)));
            let (x0, y0, x1, y1, lines) = g.lattice(Placement::Intersection);
            assert_eq!(lines, N);
            assert_eq!(Point::new(x0, y0), g.center(0));
            assert_eq!(Point::new(x1, y1), g.center(AREA - 1));
            for pos in 0..AREA {
                let target = Point::new(
                    x0 + (pos % N) as f32 * g.cell,
                    y0 + (pos / N) as f32 * g.cell,
                );
                assert_eq!(g.at(target), Some(pos));
            }
        }
    }
    #[test]
    fn hover_is_limited_to_interactive_empty_cells() {
        let bounds = Rectangle {
            x: 20.0,
            y: 30.0,
            width: 600.0,
            height: 560.0,
        };
        let grid = Grid::new(bounds);
        let cursor = |p: usize| {
            let c = grid.center(p);
            mouse::Cursor::Available(Point::new(c.x + bounds.x, c.y + bounds.y))
        };
        let mut b = Board::default();
        b.put(112, Side::X);
        let mut view = BoardView {
            board: &b,
            last: Some(112),
            win: &[],
            interactive: true,
            appearance: a::Appearance::Neon,
            placement: Placement::Cell,
        };
        assert_eq!(view.hover(bounds, cursor(111)), Some(111));
        assert_eq!(view.hover(bounds, cursor(112)), None);
        assert_eq!(view.hover(bounds, mouse::Cursor::Unavailable), None);
        view.interactive = false;
        assert_eq!(view.hover(bounds, cursor(111)), None);
    }
    #[test]
    fn grid_stays_square_and_inside_canvas_after_resize() {
        for (width, height) in [
            (520.0, 500.0),
            (900.0, 680.0),
            (360.0, 420.0),
            (780.0, 440.0),
        ] {
            let g = Grid::new(Rectangle {
                x: 0.0,
                y: 0.0,
                width,
                height,
            });
            let span = g.cell * N as f32;
            assert!(g.x >= 28.0 - 0.001 && g.y >= 28.0 - 0.001);
            assert!(g.x + span <= width - 8.0 + 0.001 && g.y + span <= height - 8.0 + 0.001);
            for p in 0..AREA {
                assert_eq!(g.at(g.center(p)), Some(p));
            }
        }
    }
    #[test]
    fn grid_center_and_boundary() {
        let g = Grid::new(Rectangle {
            x: 0.0,
            y: 0.0,
            width: 600.0,
            height: 560.0,
        });
        for p in 0..AREA {
            assert_eq!(g.at(g.center(p)), Some(p));
        }
        assert_eq!(g.at(Point::new(g.x - 1.0, g.y)), None);
        assert_eq!(g.at(Point::new(g.x + g.cell * N as f32 + 1.0, g.y)), None);
    }
}
