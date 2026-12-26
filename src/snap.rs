//! Platform-independent window snapping, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }

fn near(a0: i32, len_a: i32, b0: i32, len_b: i32, slack: i32) -> bool { a0 < b0 + len_b + slack && b0 < a0 + len_a + slack }

fn touching(a: Rect, b: Rect) -> bool {
    let side = (a.x + a.w - b.x).abs() <= 1 || (b.x + b.w - a.x).abs() <= 1;
    let stack = (a.y + a.h - b.y).abs() <= 1 || (b.y + b.h - a.y).abs() <= 1;
    (side && near(a.y, a.h, b.y, b.h, 0)) || (stack && near(a.x, a.w, b.x, b.w, 0))
}

/// Moves window `i` and, unless `detach`, everything connected to it, then snaps to the others.
pub fn drag(r: &mut [Rect], i: usize, dx: i32, dy: i32, detach: bool, dist: i32, area: Option<Rect>) {
    let mut moving = vec![false; r.len()];
    moving[i] = true;
    if !detach {
        for _ in 0..r.len() {
            for a in 0..r.len() {
                if (0..r.len()).any(|b| moving[b] && touching(r[a], r[b])) { moving[a] = true; }
            }
        }
    }
    let shift = |r: &mut [Rect], x: i32, y: i32| for (w, m) in r.iter_mut().zip(&moving) { if *m { w.x += x; w.y += y; } };
    shift(r, dx, dy);
    let (mut sx, mut sy): (Option<i32>, Option<i32>) = (None, None);
    let better = |best: &mut Option<i32>, d: i32| if d.abs() < dist && best.map_or(true, |b| d.abs() < b.abs()) { *best = Some(d) };
    for (a, _) in r.iter().zip(&moving).filter(|p| *p.1) {
        for (b, _) in r.iter().zip(&moving).filter(|p| !*p.1) {
            if near(a.y, a.h, b.y, b.h, dist) {
                for d in [b.x - (a.x + a.w), b.x + b.w - a.x, b.x - a.x, b.x + b.w - (a.x + a.w)] { better(&mut sx, d); }
            }
            if near(a.x, a.w, b.x, b.w, dist) {
                for d in [b.y - (a.y + a.h), b.y + b.h - a.y, b.y - a.y, b.y + b.h - (a.y + a.h)] { better(&mut sy, d); }
            }
        }
    }
    if let Some(s) = area {
        for (a, _) in r.iter().zip(&moving).filter(|p| *p.1) {
            for d in [s.x - a.x, s.x + s.w - (a.x + a.w)] { better(&mut sx, d); }
            for d in [s.y - a.y, s.y + s.h - (a.y + a.h)] { better(&mut sy, d); }
        }
    }
    shift(r, sx.unwrap_or(0), sy.unwrap_or(0));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(x: i32, y: i32) -> Rect { Rect { x, y, w: 100, h: 50 } }
    #[test]
    fn snaps_moves_group_and_detaches() {
        let mut w = [r(0, 0), r(5, 58)];
        drag(&mut w, 1, 0, 0, false, 10, None);
        assert_eq!(w[1], r(0, 50));
        drag(&mut w, 1, 30, 20, false, 10, None);
        assert_eq!(w, [r(30, 20), r(30, 70)]);
        drag(&mut w, 1, 0, 40, true, 10, None);
        assert_eq!(w, [r(30, 20), r(30, 110)]);
        drag(&mut w, 0, -23, -15, true, 10, Some(Rect { x: 0, y: 0, w: 800, h: 600 }));
        assert_eq!(w[0], r(0, 0));
    }
}

/// Leaves a window alone if its title bar can still be grabbed, otherwise pulls it fully into `area`.
pub fn keep_on_screen(w: Rect, area: Rect) -> (i32, i32) {
    let reachable = w.x + w.w - area.x >= 60 && area.x + area.w - w.x >= 60 && w.y >= area.y && area.y + area.h - w.y >= 24;
    if reachable { return (w.x, w.y); }
    (w.x.min(area.x + area.w - w.w).max(area.x), w.y.min(area.y + area.h - w.h).max(area.y))
}

#[cfg(test)]
mod screen_tests {
    use super::*;
    #[test]
    fn restores_lost_windows() {
        let area = Rect { x: 0, y: 0, w: 800, h: 600 };
        assert_eq!(keep_on_screen(Rect { x: 2000, y: -900, w: 100, h: 50 }, area), (700, 0));
        assert_eq!(keep_on_screen(Rect { x: 740, y: 500, w: 100, h: 50 }, area), (740, 500));
    }
}
