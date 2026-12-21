/// Smallest supported side length of a square board.
pub const MIN_SIZE: usize = 9;
/// Largest supported side length of a square board.
pub const MAX_SIZE: usize = 19;
/// Side length of the default 15×15 board.
pub const N: usize = 15;
/// Total number of cells on the default board.
pub const AREA: usize = N * N;
/// The four directions checked for a win, as `(row_delta, col_delta)` pairs.
pub const DIRS: [(isize, isize); 4] = [(0, 1), (1, 0), (1, 1), (1, -1)];

/// The side that places a stone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The side that opens a standard game.
    X = 1,
    /// The side that moves second in a standard game.
    O = 2,
}
impl Side {
    /// Returns the opposing side.
    pub fn other(self) -> Self { match self { Self::X => Self::O, Self::O => Self::X } }
    /// Returns the printable mark `'X'` or `'O'`.
    pub fn mark(self) -> char { match self { Self::X => 'X', Self::O => 'O' } }
    /// Decodes `1` as X and `2` as O. All other values return `None`.
    pub fn from_cell(c: u8) -> Option<Self> { match c { 1 => Some(Self::X), 2 => Some(Self::O), _ => None } }
}

/// The state of a game after evaluating its latest move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Play can continue.
    Playing,
    /// A side has made a line of at least five consecutive stones.
    Won(Side),
    /// The board is full and the last move did not win.
    Draw,
}

/// A square board for freestyle Caro.
///
/// Cell positions are zero-based row-major indices. Use [`Board::index`] to
/// convert from zero-based row and column coordinates for this board.
/// The caller tracks the side to move and stops play when [`Board::outcome`]
/// reports a win or a draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    size: usize,
    pub(crate) cells: Box<[u8]>,
    pub(crate) count: usize,
    pub(crate) hash: u64,
}
impl Default for Board {
    fn default() -> Self { Self::with_size(N) }
}

/// Converts zero-based coordinates for the default board to a cell index.
///
/// Returns `None` outside the default 15×15 board. For a board created with
/// a custom size, use [`Board::index`].
pub fn index(row: isize, col: isize) -> Option<usize> {
    index_for(N, row, col)
}
pub(crate) fn index_for(size: usize, row: isize, col: isize) -> Option<usize> {
    if row >= 0 && col >= 0 && row < size as isize && col < size as isize {
        Some(row as usize * size + col as usize)
    } else { None }
}
fn key(p: usize, side: Side) -> u64 {
    let mut z = (p as u64 * 2 + side as u64).wrapping_add(0x9e3779b97f4a7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}
impl Board {
    /// Creates an empty square board with the given side length.
    ///
    /// # Panics
    ///
    /// Panics if `size` is outside [`MIN_SIZE`] through [`MAX_SIZE`], inclusive.
    pub fn with_size(size: usize) -> Self {
        assert!((MIN_SIZE..=MAX_SIZE).contains(&size), "unsupported board size {size}");
        // Separate transposition keys by board geometry, keeping the 15x15 seed.
        let hash = if size == N { 0 } else { key(MAX_SIZE * MAX_SIZE + size, Side::X) };
        Self { size, cells: vec![0; size * size].into_boxed_slice(), count: 0, hash }
    }
    /// Returns the current board's side length.
    pub fn size(&self) -> usize { self.size }
    /// Returns the total number of cells on this board.
    pub fn area(&self) -> usize { self.cells.len() }
    /// Converts zero-based coordinates to a cell index, or returns `None`
    /// if either coordinate is outside this board.
    pub fn index(&self, row: isize, col: isize) -> Option<usize> {
        index_for(self.size, row, col)
    }
    pub(crate) fn center(&self) -> usize { (self.size / 2) * (self.size + 1) }
    /// Returns whether `p` is an in-bounds, unoccupied cell.
    pub fn empty(&self, p: usize) -> bool { self.cells.get(p) == Some(&0) }
    /// Returns the stone at `p`, or `None` if the cell is empty or out of bounds.
    pub fn at(&self, p: usize) -> Option<Side> { self.cells.get(p).and_then(|&v| Side::from_cell(v)) }
    /// Returns whether every cell is occupied.
    pub fn full(&self) -> bool { self.count == self.area() }
    /// Places a stone on a valid empty cell and returns `true` on success.
    ///
    /// An occupied or out-of-bounds cell returns `false`. The caller can
    /// use [`Board::outcome`] to check the resulting position.
    pub fn put(&mut self, p: usize, side: Side) -> bool {
        if !self.empty(p) { return false; }
        self.cells[p] = side as u8;
        self.count += 1;
        self.hash ^= key(p, side);
        true
    }
    /// Removes the stone at `p` if the cell is in bounds and occupied.
    pub fn remove(&mut self, p: usize) {
        if let Some(side) = self.at(p) {
            self.cells[p] = 0;
            self.count -= 1;
            self.hash ^= key(p, side);
        }
    }
    /// Returns the number of occupied cells.
    pub fn count(&self) -> usize { self.count }
    /// Returns the first winning line through `p` in [`DIRS`] order.
    ///
    /// The line includes all consecutive stones of `side` in that direction,
    /// even if it extends past five or is blocked at both ends. Returns an
    /// empty vector if `p` does not belong to a winning line for `side`.
    pub fn winning_line(&self, p: usize, side: Side) -> Vec<usize> {
        if self.at(p) != Some(side) { return Vec::new(); }
        let (r, c) = ((p / self.size) as isize, (p % self.size) as isize);
        for (dr, dc) in DIRS {
            let mut start = (r, c);
            while let Some(q) = self.index(start.0 - dr, start.1 - dc) {
                if self.at(q) != Some(side) { break; }
                start = (start.0 - dr, start.1 - dc);
            }
            let mut line = Vec::new();
            let (mut rr, mut cc) = start;
            while let Some(q) = self.index(rr, cc) {
                if self.at(q) != Some(side) { break; }
                line.push(q);
                rr += dr; cc += dc;
            }
            if line.len() >= 5 { return line; }
        }
        Vec::new()
    }
    /// Evaluates the game after the move at `last` by `side`.
    ///
    /// Checks for a win through `last` before testing whether the board is
    /// full. Pass the index of the last played cell and the side that moved.
    ///
    /// # Examples
    ///
    /// ```
    /// use caro_expert_core::board::{Board, Outcome, Side};
    ///
    /// let mut board = Board::with_size(9);
    /// for col in 0..4 {
    ///     assert!(board.put(board.index(3, col).unwrap(), Side::X));
    ///     assert!(board.put(board.index(4, col).unwrap(), Side::O));
    /// }
    ///
    /// let last = board.index(3, 4).unwrap();
    /// assert!(board.put(last, Side::X));
    /// assert_eq!(board.outcome(last, Side::X), Outcome::Won(Side::X));
    /// assert_eq!(board.winning_line(last, Side::X).len(), 5);
    ///
    /// board.remove(last);
    /// assert!(board.would_win(last, Side::X));
    /// ```
    pub fn outcome(&self, last: usize, side: Side) -> Outcome {
        if !self.winning_line(last, side).is_empty() { Outcome::Won(side) }
        else if self.full() { Outcome::Draw } else { Outcome::Playing }
    }
    /// Tests whether placing `side` at `p` would win without changing the board.
    ///
    /// Returns `false` for occupied or out-of-bounds cells.
    pub fn would_win(&self, p: usize, side: Side) -> bool {
        if !self.empty(p) { return false; }
        let (r, c) = ((p / self.size) as isize, (p % self.size) as isize);
        DIRS.iter().any(|&(dr, dc)| {
            let mut total = 1;
            for sign in [-1, 1] {
                for k in 1..=4 {
                    let Some(q) = self.index(r + dr * sign * k, c + dc * sign * k) else { break; };
                    if self.at(q) != Some(side) { break; }
                    total += 1;
                }
            }
            total >= 5
        })
    }
    /// Returns empty cells within two rows and two columns of an occupied cell.
    ///
    /// The indices are in row-major order. An empty board yields the opening
    /// cell at row and column `size / 2`. To enumerate all empty cells, filter
    /// `0..board.area()` with [`Board::empty`].
    pub fn legal_nearby(&self) -> Vec<usize> {
        if self.count == 0 { return vec![self.center()]; }
        let mut near = [false; MAX_SIZE * MAX_SIZE];
        for p in 0..self.area() {
            if self.cells[p] == 0 { continue; }
            let (r, c) = ((p / self.size) as isize, (p % self.size) as isize);
            for dr in -2..=2 { for dc in -2..=2 {
                if let Some(q) = self.index(r + dr, c + dc) { if self.empty(q) { near[q] = true; } }
            }}
        }
        (0..self.area()).filter(|&p| near[p]).collect()
    }
    /// Formats the board as a text grid with one-based coordinate labels.
    ///
    /// Empty cells appear as `.` and occupied cells as `X` or `O`.
    pub fn display_grid(&self) -> String {
        let mut s = String::from("   ");
        for col in 1..=self.size { s.push_str(&format!(" {col:02}")); }
        s.push('\n');
        for r in 0..self.size {
            s.push_str(&format!("{:02}  ", r + 1));
            for c in 0..self.size { s.push(self.at(r*self.size+c).map_or('.', Side::mark)); s.push_str("  "); }
            s.push('\n');
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_boards_have_their_own_edges_and_draws() {
        for n in MIN_SIZE..=MAX_SIZE {
            let mut b = Board::with_size(n);
            let initial = b.clone();
            assert_eq!(b.size(), n);
            assert_eq!(b.area(), n*n);
            assert_eq!(b.index(1, 0), Some(n));
            assert_eq!(b.index(0, n as isize), None);
            assert!(!b.put(n*n, Side::X));
            assert_eq!(b.display_grid().lines().count(), n+1);
            for q in n-2..n+3 { assert!(b.put(q, Side::X)); }
            assert_eq!(b.outcome(n, Side::X), Outcome::Playing);
            for q in n-2..n+3 { b.remove(q); }
            assert_eq!(b, initial);
            for q in 0..n*n {
                let side = if (q/n + (q%n)/2)%2 == 0 { Side::X } else { Side::O };
                assert!(b.put(q, side));
            }
            assert!(b.full());
            assert_eq!(b.outcome(n*n-1, b.at(n*n-1).unwrap()), Outcome::Draw);
        }
    }
    #[test] fn all_four_directions_and_overline() {
        for (dr, dc) in DIRS {
            let mut b = Board::default();
            for k in 0..6 {
                let p = index(7 + dr*k, 7 + dc*k).unwrap();
                assert!(b.put(p, Side::X));
                if k == 5 { assert_eq!(b.winning_line(p, Side::X).len(), 6); }
            }
        }
    }
    #[test] fn no_row_wrap_and_no_illegal_move() {
        let mut b = Board::default();
        for p in [13, 14, 15, 16, 17] { assert!(b.put(p, Side::O)); }
        assert_eq!(b.outcome(15, Side::O), Outcome::Playing);
        assert!(!b.put(15, Side::X)); assert!(!b.put(AREA, Side::O));
    }
    #[test] fn reversible_hash_and_position() {
        let mut b = Board::default(); let initial = b.clone();
        b.put(100, Side::X); b.put(101, Side::O);
        b.remove(100); b.remove(101); assert_eq!(b, initial);
    }
    #[test] fn detects_gap_and_edge() {
        let mut b = Board::default(); for p in [0, 1, 3, 4] { b.put(p, Side::X); }
        assert!(b.would_win(2, Side::X)); assert!(!b.would_win(5, Side::X));
        assert!(!b.would_win(2, Side::O));
    }
    #[test] fn full_board_draw() {
        let mut b = Board::default();
        // Alternating pairs with a row offset: no five in any direction.
        for r in 0..N { for c in 0..N {
            b.put(r*N+c, if (r + c/2)%2 == 0 { Side::X } else { Side::O });
        }}
        for p in 0..AREA { assert!(b.winning_line(p, b.at(p).unwrap()).is_empty()); }
        assert_eq!(b.outcome(AREA-1, b.at(AREA-1).unwrap()), Outcome::Draw);
    }
}
