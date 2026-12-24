use crate::{
    app::Message,
    arena_theme as a,
    board::{Board, Side},
};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke};
use iced::{Color, Pixels, Point, Rectangle, Renderer, Size, Theme, mouse};
use std::cell::{Cell, RefCell};

pub struct BoardView<'a> {
    pub board: &'a Board,
    pub last: Option<usize>,
    pub win: &'a [usize],
    pub interactive: bool,
    pub appearance: a::Appearance,
}
// Keep the immutable grid/labels cached across moves. A changed full-canvas
// cached group causes full bounds damage on Tiny-Skia; cache pieces only
// within their occupied-cell union. Snapshot comparison includes undo/swap/win.
pub struct BoardState {
    grid_geometry: canvas::Cache,
    piece_geometry: canvas::Cache,
    // Cache the union for this canvas size, including empty boards.
    piece_damage: Cell<Option<(Size, Option<Rectangle>)>>,
    classic_hover: canvas::Cache,
    snapshot: RefCell<Option<BoardSnapshot>>,
    drawn_hover: Cell<Option<usize>>,
}
impl Default for BoardState {
    fn default() -> Self {
        Self {
            grid_geometry: canvas::Cache::new(),
            piece_geometry: canvas::Cache::new(),
            piece_damage: Cell::new(None),
            classic_hover: canvas::Cache::new(),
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
}
impl BoardState {
    fn sync(&self, view: &BoardView<'_>) -> bool {
        let mut snapshot = self.snapshot.borrow_mut();
        if snapshot.as_ref().is_some_and(|old| {
            old.appearance != view.appearance || old.board.size() != view.board.size()
        }) {
            self.grid_geometry.clear();
            self.classic_hover.clear();
            self.drawn_hover.set(None);
        }
        if snapshot.as_ref().is_some_and(|old| {
            &old.board == view.board
                && old.last == view.last
                && old.win.as_slice() == view.win
                && old.appearance == view.appearance
        }) {
            return false;
        }
        self.piece_geometry.clear();
        self.piece_damage.set(None);
        *snapshot = Some(BoardSnapshot {
            board: view.board.clone(),
            last: view.last,
            win: view.win.to_vec(),
            appearance: view.appearance,
        });
        true
    }

    fn piece_bounds(&self, grid: Grid, size: Size, snapshot: &BoardSnapshot) -> Option<Rectangle> {
        if let Some((cached_size, damage)) = self.piece_damage.get()
            && cached_size == size
        {
            return damage;
        }
        let damage = grid.piece_bounds(snapshot);
        self.piece_damage.set(Some((size, damage)));
        damage
    }
}
impl BoardView<'_> {
    fn hover(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        if !self.interactive {
            return None;
        }
        cursor
            .position_in(bounds)
            .and_then(|p| Grid::new(bounds, self.board.size()).at(p))
            .filter(|&p| self.board.empty(p))
    }
}
#[derive(Clone, Copy)]
struct Grid {
    size: usize,
    x: f32,
    y: f32,
    cell: f32,
}
impl Grid {
    fn new(b: Rectangle, size: usize) -> Self {
        let label_margin = 28.0;
        let edge_margin = 8.0;
        let side = (b.width.min(b.height) - label_margin - edge_margin).max(1.0);
        Self {
            size,
            x: (b.width - side + label_margin - edge_margin) / 2.0,
            y: (b.height - side + label_margin - edge_margin) / 2.0,
            cell: side / size as f32,
        }
    }
    fn area(self) -> usize {
        self.size * self.size
    }
    fn star_lines(self) -> impl Iterator<Item = usize> {
        let inset = self.size / 4;
        // Even boards have no center intersection.
        [
            Some(inset),
            (self.size % 2 == 1).then_some(self.size / 2),
            Some(self.size - 1 - inset),
        ]
        .into_iter()
        .flatten()
    }
    fn origin(self, p: usize) -> Point {
        Point::new(
            self.x + (p % self.size) as f32 * self.cell,
            self.y + (p / self.size) as f32 * self.cell,
        )
    }
    fn center(self, p: usize) -> Point {
        let o = self.origin(p);
        Point::new(o.x + self.cell / 2.0, o.y + self.cell / 2.0)
    }
    fn classic_radius(self) -> f32 {
        // Double the stone's area while keeping adjacent stones separate.
        self.cell * 0.33 * std::f32::consts::SQRT_2
    }
    fn lattice(self, appearance: a::Appearance) -> (f32, f32, f32, f32, usize) {
        match appearance {
            a::Appearance::Neon => (
                self.x,
                self.y,
                self.x + self.size as f32 * self.cell,
                self.y + self.size as f32 * self.cell,
                self.size + 1,
            ),
            a::Appearance::Classic => {
                let first = self.center(0);
                let last = self.center(self.area() - 1);
                (first.x, first.y, last.x, last.y, self.size)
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
        let (c, r) = (p % self.size, p / self.size);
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
        let r = self.x_edge(self.size).clamp(l, w);
        let t = self.y_edge(0).clamp(0.0, h);
        let b = self.y_edge(self.size).clamp(t, h);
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
        (0..self.area())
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
        if x >= 0.0 && y >= 0.0 && x < self.size as f32 && y < self.size as f32 {
            Some(y.floor() as usize * self.size + x.floor() as usize)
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
fn mark(frame: &mut Frame, center: Point, cell: f32, side: Side, color: Color, latest: bool) {
    let r = cell * if latest { 0.27 } else { 0.245 };
    let w = (cell * 0.083).clamp(1.4, 4.6);
    let path = match side {
        Side::X => Path::new(|p| {
            p.move_to(Point::new(center.x - r, center.y - r));
            p.line_to(Point::new(center.x + r, center.y + r));
            p.move_to(Point::new(center.x - r, center.y + r));
            p.line_to(Point::new(center.x + r, center.y - r));
        }),
        Side::O => Path::circle(center, r),
    };
    let mut stroke = |width, ink| {
        let stroke = Stroke::default()
            .with_color(ink)
            .with_width(width)
            .with_line_cap(canvas::LineCap::Round);
        frame.stroke(&path, stroke);
    };
    if latest {
        // Keep the bright core and the colored glow on the glyph itself.
        stroke(w + cell * 0.23, a::alpha(color, 0.14));
        stroke(w + cell * 0.125, a::alpha(color, 0.40));
        stroke(w * 1.40, color);
        stroke(w, a::alpha(Color::WHITE, 0.88));
    } else {
        stroke(w + cell * 0.09, a::alpha(color, 0.16));
        stroke(w, a::alpha(color, 0.91));
    }
}
fn winning_line(frame: &mut Frame, grid: Grid, win: &[usize], color: Color) {
    if let (Some(&first), Some(&last)) = (win.first(), win.last()) {
        let (start, end) = (grid.center(first), grid.center(last));
        line(frame, start, end, a::alpha(color, 0.38), 5.0);
        line(frame, start, end, color, 2.0);
    }
}

fn classic_pieces(frame: &mut Frame, grid: Grid, snapshot: &BoardSnapshot) {
    let radius = grid.classic_radius();
    for p in 0..grid.area() {
        if let Some(side) = snapshot.board.at(p) {
            frame.fill(&Path::circle(grid.center(p), radius), a::stone_color(side));
        }
    }
    winning_line(frame, grid, &snapshot.win, a::GREEN);
    if let Some(p) = snapshot.last {
        frame.fill(
            &Path::circle(grid.center(p), radius * 0.24),
            a::LAST_STONE_DOT,
        );
    }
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
        let g = Grid::new(bounds, self.board.size());
        let classic = self.appearance == a::Appearance::Classic;
        let board_color = if classic { a::WOOD } else { a::GRID };
        let margin_color = if classic { a::WOOD } else { a::PANEL };
        let label_color = if classic { a::WOOD_LINE } else { a::MUTED };
        let latest_color = if classic { a::RED } else { a::AMBER };
        let label_size = (g.cell * 0.36).clamp(10.0, 15.0);
        let col_label = |i| Point::new(g.center(i).x - label_size * 0.54, g.y - label_size - 6.0);
        let row_label = |i| {
            Point::new(
                g.x - label_size * 1.3 - 5.0,
                g.center(i * g.size).y - label_size * 0.55,
            )
        };
        let board_geometry = state.grid_geometry.draw(renderer, bounds.size(), |f| {
            let (left, top, right, bottom) =
                (g.x_edge(0), g.y_edge(0), g.x_edge(g.size), g.y_edge(g.size));
            let size = Size::new((right - left).max(1.0), (bottom - top).max(1.0));
            for margin in g.panel_margins(bounds.size()) {
                if margin.width > 0.0 && margin.height > 0.0 {
                    f.fill_rectangle(Point::new(margin.x, margin.y), margin.size(), margin_color);
                }
            }
            f.fill_rectangle(Point::new(left, top), size, board_color);
            // Use the same cell centers for intersection lines, pieces, and hit targets.
            let (x0, y0, x1, y1, lines) = g.lattice(self.appearance);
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
            if classic {
                for row in g.star_lines() {
                    for col in g.star_lines() {
                        f.fill(
                            &Path::circle(
                                g.center(row * g.size + col),
                                (g.cell * 0.07).clamp(1.5, 3.5),
                            ),
                            label_color,
                        );
                    }
                }
            }
            for i in 0..g.size {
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
        let mut layers = Vec::with_capacity(5);
        layers.push(board_geometry);
        if let Some(damage_bounds) = state.piece_bounds(g, bounds.size(), snapshot) {
            // Reuse unchanged pieces on hover/status redraws; invalidate only
            // on visual snapshot changes. Bounds changes invalidate via Iced.
            // This is an experiment: cached union damage may cost more on moves.
            let piece_geometry =
                state
                    .piece_geometry
                    .draw_with_bounds(renderer, damage_bounds, |f| {
                        if classic {
                            classic_pieces(f, g, snapshot);
                            return;
                        }
                        let inset = 1.25_f32.min(g.cell * 0.15);
                        let interior = Size::new(g.cell - 2.0 * inset, g.cell - 2.0 * inset);
                        for p in 0..g.area() {
                            let c = if snapshot.win.contains(&p) {
                                Some(a::alpha(a::WIN, 0.19))
                            } else if Some(p) == snapshot.last {
                                Some(a::alpha(a::GRID_EDGE, 0.20))
                            } else {
                                None
                            };
                            if let Some(c) = c {
                                let o = g.origin(p);
                                f.fill_rectangle(Point::new(o.x + inset, o.y + inset), interior, c);
                            }
                        }
                        for p in 0..g.area() {
                            if let Some(side) = snapshot.board.at(p) {
                                let c = if snapshot.win.contains(&p) {
                                    a::WIN
                                } else {
                                    a::side_color(side)
                                };
                                mark(f, g.center(p), g.cell, side, c, snapshot.last == Some(p));
                            }
                        }
                        winning_line(f, g, &snapshot.win, a::WIN);
                    });
            layers.push(piece_geometry);
        } else {
            layers.push(empty_layer());
        }
        for label in [
            self.last.map(|p| col_label(p % g.size)),
            self.last.map(|p| row_label(p / g.size)),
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
            if classic {
                // Tiny-Skia repaints the full bounds of a cached layer when it moves.
                // This clears the antialiased edge on the previous intersection.
                layers.push(state.classic_hover.draw_with_bounds(
                    renderer,
                    g.cell_bounds(p),
                    |f| {
                        f.fill(
                            &Path::circle(g.center(p), g.classic_radius()),
                            a::alpha(Color::BLACK, 0.18),
                        );
                    },
                ));
            } else {
                // Keep the Neon overlay inside its snapped cell border.
                let mut overlay = Frame::with_bounds(renderer, r);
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
                layers.push(overlay.into_geometry());
            }
        } else {
            layers.push(empty_layer());
        }
        layers
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{AREA, MAX_SIZE, MIN_SIZE, N};
    #[test]
    fn resizing_an_empty_board_replaces_hit_targets_and_invalidates_the_grid() {
        let state = BoardState::default();
        let bounds = Rectangle::new(Point::new(12.0, 32.0), Size::new(460.0, 510.0));
        for size in MIN_SIZE..=MAX_SIZE {
            let board = Board::with_size(size);
            let view = BoardView {
                board: &board,
                last: None,
                win: &[],
                interactive: true,
                appearance: a::Appearance::Neon,
            };
            assert!(state.sync(&view));
            assert_eq!(state.drawn_hover.get(), None);
            assert!(!state.sync(&view));
            state.drawn_hover.set(Some(0));
            let grid = Grid::new(bounds, size);
            let last = grid.center(size * size - 1);
            let cursor = mouse::Cursor::Available(Point::new(last.x + bounds.x, last.y + bounds.y));
            assert_eq!(view.hover(bounds, cursor), Some(size * size - 1));
            assert_eq!(grid.lattice(a::Appearance::Neon).4, size + 1);
            assert_eq!(grid.lattice(a::Appearance::Classic).4, size);
            let stars: Vec<_> = grid.star_lines().collect();
            assert_eq!(stars.len(), 2 + size % 2);
            assert_eq!(stars[0] + stars.last().unwrap(), size - 1);
            if size == N {
                assert_eq!(stars, [3, 7, 11]);
            }
        }
    }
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
        let g = Grid::new(
            Rectangle {
                x: 0.0,
                y: 0.0,
                width: 600.0,
                height: 560.0,
            },
            N,
        );
        let mut s = BoardSnapshot {
            board: Board::default(),
            last: None,
            win: vec![],
            appearance: a::Appearance::Neon,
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
        };
        assert!(g.piece_bounds(&s).is_none());
    }

    #[test]
    fn cached_piece_damage_tracks_board_changes_and_resize() {
        let state = BoardState::default();
        let mut board = Board::with_size(MAX_SIZE);
        let first = board.area() / 2;
        let edge = board.area() - 1;
        let normal = Size::new(600.0, 560.0);
        let resized = Size::new(740.0, 620.0);
        let grid = |size| Grid::new(Rectangle::with_size(size), MAX_SIZE);
        let update = |board: &Board, last, win: &[usize], size| {
            state.sync(&BoardView {
                board,
                last,
                win,
                interactive: true,
                appearance: a::Appearance::Neon,
            });
            let snapshot = state.snapshot.borrow();
            let snapshot = snapshot.as_ref().unwrap();
            let damage = state.piece_bounds(grid(size), size, snapshot);
            assert_eq!(state.piece_damage.get(), Some((size, damage)));
            assert_eq!(state.piece_bounds(grid(size), size, snapshot), damage);
            damage
        };
        assert_eq!(update(&board, None, &[], normal), None);
        assert!(board.put(first, Side::X));
        assert_eq!(
            update(&board, Some(first), &[], normal),
            Some(grid(normal).cell_bounds(first))
        );
        assert_eq!(
            update(&board, Some(first), &[], resized),
            Some(grid(resized).cell_bounds(first))
        );
        assert_eq!(
            update(&board, Some(first), &[first, edge], resized),
            Some(
                grid(resized)
                    .cell_bounds(first)
                    .union(&grid(resized).cell_bounds(edge))
            )
        );
        board.remove(first);
        assert_eq!(update(&board, None, &[], resized), None);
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
            let g = Grid::new(
                Rectangle {
                    x: 0.0,
                    y: 0.0,
                    width,
                    height,
                },
                N,
            );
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
            let g = Grid::new(
                Rectangle {
                    x: 0.0,
                    y: 0.0,
                    width,
                    height,
                },
                N,
            );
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
    fn classic_stones_double_in_area_and_fit_their_intersections() {
        for size in MIN_SIZE..=MAX_SIZE {
            let g = Grid::new(Rectangle::new(Point::ORIGIN, Size::new(502.0, 439.0)), size);
            let r = g.classic_radius();
            assert!(((r / (0.33 * g.cell)).powi(2) - 2.0).abs() < 1e-5);
            assert!(g.center(0).x + r < g.center(1).x - r);
            assert!(g.center(0).y + r < g.center(size).y - r);
            for pos in [0, g.area() - 1] {
                let center = g.center(pos);
                let cell = g.cell_bounds(pos);
                assert!(cell.contains(Point::new(center.x - r, center.y - r)));
                assert!(cell.contains(Point::new(center.x + r, center.y + r)));
            }
        }
    }
    #[test]
    fn intersection_lattice_matches_hit_targets_including_corners() {
        for (width, height) in [(502.0, 439.0), (802.0, 659.0), (1010.0, 875.0)] {
            let g = Grid::new(Rectangle::new(Point::ORIGIN, Size::new(width, height)), N);
            let (x0, y0, x1, y1, lines) = g.lattice(a::Appearance::Classic);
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
        let grid = Grid::new(bounds, N);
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
            for size in MIN_SIZE..=MAX_SIZE {
                let g = Grid::new(
                    Rectangle::new(Point::ORIGIN, Size::new(width, height)),
                    size,
                );
                let span = g.cell * size as f32;
                assert!(g.x >= 28.0 - 0.001 && g.y >= 28.0 - 0.001);
                assert!(g.x + span <= width - 8.0 + 0.001 && g.y + span <= height - 8.0 + 0.001);
                for p in 0..size * size {
                    assert_eq!(g.at(g.center(p)), Some(p));
                    assert!(g.hover_bounds(p).is_some());
                }
            }
        }
    }
    #[test]
    fn grid_center_and_boundary() {
        let g = Grid::new(
            Rectangle {
                x: 0.0,
                y: 0.0,
                width: 600.0,
                height: 560.0,
            },
            N,
        );
        for p in 0..AREA {
            assert_eq!(g.at(g.center(p)), Some(p));
        }
        assert_eq!(g.at(Point::new(g.x - 1.0, g.y)), None);
        assert_eq!(g.at(Point::new(g.x + g.cell * N as f32 + 1.0, g.y)), None);
    }
}
