//! Telling a highlight that fills its place from a place where something is missing.

use std::collections::HashMap;

use super::boxes::{tile_rect, Group};
use super::eye::{has_edge, Cell, TILE};

/// Whether a group of tiles is filled with a colour, or a shade per row, that ends where the group
/// does. Where something is missing, what is behind it goes on around it.
pub fn is_filled(group: &Group, cols: i32, cell: impl Fn(u32) -> Cell) -> bool {
    let mut rows: HashMap<i32, Vec<Cell>> = HashMap::new();
    for t in &group.tiles {
        rows.entry(tile_rect(*t, cols).y0 / TILE).or_default().push(cell(*t));
    }
    let (left, right) = (group.rect.x0 / TILE - 1, group.rect.x1 / TILE);
    let filled = rows.iter().filter(|(y, cells)| {
        let beside = [left, right].into_iter().filter(|x| (0..cols).contains(x));
        let beside: Vec<Cell> = beside.map(|x| cell((*y * cols + x) as u32)).collect();
        let fill = usual(cells);
        !beside.is_empty() && fill.is_some_and(|f| !beside.contains(&f))
    });
    // Text may leave little of the fill free.
    filled.count() * 5 >= rows.len()
}

/// The plain look that at least a third of the tiles have.
fn usual(cells: &[Cell]) -> Option<Cell> {
    let mut plain: Vec<Cell> = cells.iter().copied().filter(|c| !has_edge(*c)).collect();
    plain.sort_unstable();
    let most = plain.chunk_by(|a, b| a == b).max_by_key(|run| run.len())?;
    (most.len() * 3 >= cells.len()).then_some(most[0])
}

#[cfg(test)]
mod tests {
    use super::super::boxes::group;
    use super::*;

    const COLS: i32 = 40;

    fn check(cell: impl Fn(i32, i32) -> Cell) -> bool {
        let tiles = (3..11).flat_map(|y| (5..25).map(move |x| (y * COLS + x) as u32)).collect();
        let [one] = &group(tiles, COLS, (4, 4))[..] else { panic!("one group") };
        is_filled(one, COLS, |t| cell(t as i32 % COLS, t as i32 / COLS))
    }

    #[test]
    fn a_fill_ends_where_the_item_does() {
        let inside = |x: i32, y: i32| (5..25).contains(&x) && (3..11).contains(&y);
        let text = |x: i32| x % 2 == 0;
        assert!(check(|x, y| if inside(x, y) { 2 } else { 4 }), "a colour");
        assert!(check(|x, y| if inside(x, y) { 2 * y as Cell } else { 0 }), "a shade per row");
        assert!(check(|x, y| if !inside(x, y) { 4 } else if text(x) { 7 } else { 2 }), "text on it");
        assert!(!check(|_, _| 4), "nothing there");
        assert!(!check(|_, y| 2 * y as Cell), "a shaded background");
        assert!(!check(|x, y| 2 * (y * COLS + x) as Cell), "a texture");
    }
}
