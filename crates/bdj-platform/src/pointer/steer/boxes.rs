//! Grouping tiles into boxes.

use crate::awt2d::geom::Rect;

use super::eye::TILE;

/// So many tiles can be a small marker, whatever else changed.
const MARKER: usize = 12;
/// How far apart two parts of one item may lie: a picture and its caption, an icon and its text.
pub const JOIN: i32 = 48;

#[derive(Clone, Debug)]
pub struct Group {
    /// Their bounding box, in pixels.
    pub rect: Rect,
    pub tiles: Vec<u32>,
}

pub fn tile_rect(tile: u32, cols: i32) -> Rect {
    let (x, y) = (tile as i32 % cols * TILE, tile as i32 / cols * TILE);
    Rect::xywh(x, y, TILE, TILE)
}

/// The horizontal and vertical distance between two boxes; zero where they overlap.
pub fn gap(a: Rect, b: Rect) -> (i32, i32) {
    ((a.x0 - b.x1).max(b.x0 - a.x1).max(0), (a.y0 - b.y1).max(b.y0 - a.y1).max(0))
}

pub fn centre(r: Rect) -> (i32, i32) {
    ((r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2)
}

/// Group tiles that lie within `join` pixels of each other. Groups that are specks next to the
/// largest one are dropped.
pub fn group(mut tiles: Vec<u32>, cols: i32, join: (i32, i32)) -> Vec<Group> {
    tiles.sort_unstable();
    let mut groups: Vec<Group> = Vec::new();
    for tile in tiles {
        let r = tile_rect(tile, cols);
        // Tiles come row by row, so a run usually continues the group touched last.
        match groups.last_mut() {
            Some(g) if g.rect.y1 == r.y1 && g.rect.y0 == r.y0 && r.x0 - g.rect.x1 <= join.0 => {
                g.rect = g.rect.union(r);
                g.tiles.push(tile);
            }
            _ => groups.push(Group { rect: r, tiles: vec![tile] }),
        }
    }
    let mut i = 0;
    while i < groups.len() {
        let near = (i + 1..groups.len()).find(|&j| {
            let (dx, dy) = gap(groups[i].rect, groups[j].rect);
            dx <= join.0 && dy <= join.1
        });
        match near {
            Some(j) => {
                let g = groups.swap_remove(j);
                groups[i].rect = groups[i].rect.union(g.rect);
                groups[i].tiles.extend(g.tiles);
                i = 0;
            }
            None => i += 1,
        }
    }
    let most = groups.iter().map(|g| g.tiles.len()).max().unwrap_or(0);
    groups.retain(|g| g.tiles.len() * 25 >= most || g.tiles.len() >= MARKER);
    groups
}

/// Cut tiles in two along an axis at the widest empty stretch: the lower half, then the upper.
pub fn split(tiles: &[u32], cols: i32, vertical: bool) -> Option<(Vec<u32>, Vec<u32>)> {
    let along = |t: u32| if vertical { t as i32 / cols } else { t as i32 % cols };
    let mut at: Vec<i32> = tiles.iter().map(|t| along(*t)).collect();
    at.sort_unstable();
    at.dedup();
    let (width, edge) = at.windows(2).map(|w| (w[1] - w[0], w[1])).max_by_key(|g| g.0)?;
    (width > 1).then(|| tiles.iter().partition(|t| along(**t) < edge))
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLS: i32 = 100;

    fn area(x: i32, y: i32, w: i32, h: i32) -> Vec<u32> {
        (y..y + h).flat_map(|y| (x..x + w).map(move |x| (y * COLS + x) as u32)).collect()
    }

    #[test]
    fn near_tiles_join_and_specks_drop() {
        let mut tiles = area(0, 0, 10, 3);
        tiles.extend(area(13, 1, 4, 3));
        tiles.extend(area(60, 0, 8, 8));
        tiles.push(9_050);
        let mut rects: Vec<Rect> = group(tiles, COLS, (16, 16)).into_iter().map(|g| g.rect).collect();
        rects.sort_by_key(|r| r.x0);
        assert_eq!(rects, [Rect::new(0, 0, 68, 16), Rect::new(240, 0, 272, 32)]);
    }

    #[test]
    fn a_split_needs_an_empty_stretch() {
        let rows = [area(0, 0, 9, 3), area(0, 4, 9, 3)].concat();
        let (low, high) = split(&rows, COLS, true).expect("two rows");
        assert_eq!((low, high), (area(0, 0, 9, 3), area(0, 4, 9, 3)));
        assert!(split(&rows, COLS, false).is_none());
    }
}
