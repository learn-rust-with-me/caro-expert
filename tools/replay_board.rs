use crate::{Result, require};

pub const N: usize = 15;
pub const AREA: usize = N * N;

pub fn wins(cells: &[u8; AREA], p: usize, color: u8) -> bool {
    let row = (p / N) as isize;
    let col = (p % N) as isize;
    [(0, 1), (1, 0), (1, 1), (1, -1)]
        .into_iter()
        .any(|(dr, dc)| {
            let count = [-1, 1]
                .into_iter()
                .map(|sign| {
                    (1..5)
                        .take_while(|step| {
                            let r = row + dr * step * sign;
                            let c = col + dc * step * sign;
                            (0..N as isize).contains(&r)
                                && (0..N as isize).contains(&c)
                                && cells[r as usize * N + c as usize] == color
                        })
                        .count()
                })
                .sum::<usize>();
            count >= 4
        })
}

pub fn side(index: usize) -> &'static str {
    if index.is_multiple_of(2) { "X" } else { "O" }
}

pub fn replay(moves: &[usize]) -> Result<([u8; AREA], Option<&'static str>)> {
    let mut cells = [0; AREA];
    let mut result = None;
    for (i, &p) in moves.iter().enumerate() {
        require(result.is_none(), "move after terminal result")?;
        require(p < AREA && cells[p] == 0, "illegal move")?;
        let color = 1 + (i % 2) as u8;
        cells[p] = color;
        if wins(&cells, p, color) {
            result = Some(side(i));
        } else if i + 1 == AREA {
            result = Some("draw");
        }
    }
    Ok((cells, result))
}

pub fn canonical(moves: &[usize]) -> [Vec<isize>; 2] {
    [false, true]
        .into_iter()
        .flat_map(|mirror| {
            (0..4).map(move |rotation| {
                let mut colors = [Vec::new(), Vec::new()];
                for (i, &p) in moves.iter().enumerate() {
                    let (mut y, mut x) = ((p / N) as isize - 7, (p % N) as isize - 7);
                    if mirror {
                        x = -x;
                    }
                    for _ in 0..rotation {
                        (x, y) = (-y, x);
                    }
                    colors[i % 2].push((y + 7) * N as isize + x + 7);
                }
                colors.iter_mut().for_each(|cells| cells.sort_unstable());
                colors
            })
        })
        .min()
        .unwrap()
}

pub fn play(cells: &mut [u8; AREA], p: usize, color: u8) -> Result<Option<&'static str>> {
    require(p < AREA && cells[p] == 0, "illegal move")?;
    cells[p] = color;
    Ok(if wins(cells, p, color) {
        Some(side((color - 1) as usize))
    } else if cells.iter().all(|&value| value != 0) {
        Some("draw")
    } else {
        None
    })
}

pub fn immediate(cells: &[u8; AREA], color: u8) -> Vec<usize> {
    (0..AREA)
        .filter(|&pos| cells[pos] == 0 && wins(cells, pos, color))
        .collect()
}
