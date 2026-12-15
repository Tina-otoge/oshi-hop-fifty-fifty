//! Pure navigation helpers: keyboard focus over rows/grids and drag/wheel scrolling.

use macroquad::math::Rect;

use super::input::Input;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// `i + delta` wrapped into `0..n` (0 when `n == 0`).
pub fn wrap(i: usize, n: usize, delta: i32) -> usize {
    if n == 0 {
        return 0;
    }
    (i as i64 + delta as i64).rem_euclid(n as i64) as usize
}

/// Focus movement over a row-major layout where `rows[r]` is the item count of row `r`.
/// Up/Down wrap across rows keeping the column (clamped to the row length);
/// Left/Right wrap inside the current row.
pub fn grid_nav(rows: &[usize], focus: usize, dir: Dir) -> usize {
    let total: usize = rows.iter().sum();
    if total == 0 {
        return 0;
    }
    let focus = focus.min(total - 1);
    let (mut row, mut start) = (0, 0);
    while focus >= start + rows[row] {
        start += rows[row];
        row += 1;
    }
    let col = focus - start;
    let row_start = |r: usize| rows[..r].iter().sum::<usize>();
    match dir {
        Dir::Left => row_start(row) + wrap(col, rows[row], -1),
        Dir::Right => row_start(row) + wrap(col, rows[row], 1),
        Dir::Up | Dir::Down => {
            let step = if dir == Dir::Up { -1 } else { 1 };
            let mut r = row;
            loop {
                r = wrap(r, rows.len(), step);
                if rows[r] > 0 || r == row {
                    break;
                }
            }
            row_start(r) + col.min(rows[r].saturating_sub(1))
        }
    }
}

/// Vertical scroll state for a clipped list (DESIGN §13.5: drag, fling, wheel).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    /// Content pixels hidden above the view.
    pub offset: f32,
    vel: f32,
}

impl Scroll {
    pub fn max_offset(content_h: f32, view_h: f32) -> f32 {
        (content_h - view_h).max(0.0)
    }

    pub fn clamp(&mut self, content_h: f32, view_h: f32) {
        let max = Self::max_offset(content_h, view_h);
        if self.offset < 0.0 || self.offset > max {
            self.vel = 0.0;
        }
        self.offset = self.offset.clamp(0.0, max);
    }

    /// Apply drag (once past the tap threshold), fling momentum and mouse wheel.
    pub fn update(&mut self, input: &Input, view: Rect, content_h: f32, dt: f32) {
        let p = &input.pointer;
        if p.down && view.contains(p.start) {
            if p.is_drag() {
                self.offset -= p.delta.y;
                if dt > 0.0 {
                    self.vel = -p.delta.y / dt;
                }
            } else {
                self.vel = 0.0;
            }
        } else if self.vel != 0.0 {
            self.offset += self.vel * dt;
            self.vel *= (-6.0 * dt).exp();
            if self.vel.abs() < 5.0 {
                self.vel = 0.0;
            }
        }
        if input.wheel != 0.0 {
            self.offset -= input.wheel;
            self.vel = 0.0;
        }
        self.clamp(content_h, view.h);
    }

    /// Scroll the minimum amount so content `top..top+h` is fully visible.
    pub fn ensure_visible(&mut self, top: f32, h: f32, view_h: f32) {
        if top < self.offset {
            self.offset = top;
        } else if top + h > self.offset + view_h {
            self.offset = top + h - view_h;
        }
        self.vel = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::v2;

    #[test]
    fn wrap_handles_both_ends() {
        assert_eq!(wrap(0, 5, -1), 4);
        assert_eq!(wrap(4, 5, 1), 0);
        assert_eq!(wrap(2, 5, 1), 3);
        assert_eq!(wrap(3, 0, 1), 0);
    }

    #[test]
    fn grid_nav_main_menu_layout() {
        // PLAY / 3 rows of 2 / QUIT
        let rows = [1, 2, 2, 2, 1];
        assert_eq!(grid_nav(&rows, 0, Dir::Down), 1);
        assert_eq!(grid_nav(&rows, 0, Dir::Up), 7);
        assert_eq!(grid_nav(&rows, 7, Dir::Down), 0);
        assert_eq!(grid_nav(&rows, 2, Dir::Down), 4);
        assert_eq!(grid_nav(&rows, 6, Dir::Down), 7);
        assert_eq!(grid_nav(&rows, 7, Dir::Up), 5);
        assert_eq!(grid_nav(&rows, 3, Dir::Left), 4);
        assert_eq!(grid_nav(&rows, 4, Dir::Right), 3);
        assert_eq!(grid_nav(&rows, 0, Dir::Left), 0);
    }

    #[test]
    fn grid_nav_skips_empty_rows_and_single_column_list_wraps() {
        assert_eq!(grid_nav(&[2, 0, 2], 1, Dir::Down), 3);
        let list = [1, 1, 1];
        assert_eq!(grid_nav(&list, 2, Dir::Down), 0);
        assert_eq!(grid_nav(&list, 0, Dir::Up), 2);
        assert_eq!(grid_nav(&[], 3, Dir::Up), 0);
    }

    #[test]
    fn scroll_clamps_to_content() {
        let mut s = Scroll {
            offset: 500.0,
            ..Scroll::default()
        };
        s.clamp(600.0, 400.0);
        assert_eq!(s.offset, 200.0);
        s.offset = -30.0;
        s.clamp(600.0, 400.0);
        assert_eq!(s.offset, 0.0);
        s.offset = 50.0;
        s.clamp(300.0, 400.0);
        assert_eq!(s.offset, 0.0);
    }

    #[test]
    fn ensure_visible_scrolls_minimally() {
        let mut s = Scroll::default();
        s.ensure_visible(450.0, 56.0, 400.0);
        assert_eq!(s.offset, 106.0);
        s.ensure_visible(200.0, 56.0, 400.0);
        assert_eq!(s.offset, 106.0);
        s.ensure_visible(64.0, 56.0, 400.0);
        assert_eq!(s.offset, 64.0);
    }

    #[test]
    fn drag_scrolls_only_past_threshold_and_wheel_scrolls() {
        let view = Rect::new(0.0, 100.0, 480.0, 400.0);
        let mut input = Input::default();
        let mut s = Scroll::default();
        input.pointer.update(true, v2(100.0, 300.0), 0.0);
        input.pointer.update(true, v2(100.0, 295.0), 0.016);
        s.update(&input, view, 1000.0, 0.016);
        assert_eq!(s.offset, 0.0);
        input.pointer.update(true, v2(100.0, 260.0), 0.032);
        s.update(&input, view, 1000.0, 0.016);
        assert_eq!(s.offset, 35.0);
        input.pointer.update(false, v2(100.0, 260.0), 0.048);
        input.wheel = 48.0;
        let before = s.offset;
        s.update(&input, view, 1000.0, 0.0);
        assert_eq!(s.offset, (before - 48.0).max(0.0));
    }
}
