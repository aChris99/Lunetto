use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct List { pub tracks: Vec<PathBuf>, pub current: Option<usize>, pub history: Vec<usize>, seed: u64 }

pub fn name(p: &Path) -> String { p.file_stem().unwrap_or_default().to_string_lossy().into_owned() }

impl List {
    /// 0 add, 1 remove, 2 clear, 3 move up, 4 move down. Returns the new selection.
    pub fn edit(&mut self, op: i32, sel: Option<usize>, files: Vec<PathBuf>) -> Option<usize> {
        self.history.clear();
        let sel = sel.filter(|&i| i < self.tracks.len());
        match (op, sel) {
            (0, _) => self.tracks.extend(files),
            (1, Some(i)) => {
                self.tracks.remove(i);
                self.current = self.current.filter(|&c| c != i).map(|c| if c > i { c - 1 } else { c });
                return None;
            }
            (2, _) => { *self = Self::default(); return None; }
            (3, Some(i)) if i > 0 => return Some(self.swap(i, i - 1)),
            (4, Some(i)) if i + 1 < self.tracks.len() => return Some(self.swap(i, i + 1)),
            _ => {}
        }
        sel
    }
    fn swap(&mut self, a: usize, b: usize) -> usize {
        self.tracks.swap(a, b);
        self.current = self.current.map(|c| if c == a { b } else if c == b { a } else { c });
        b
    }
}

impl List {
    /// The track after the current one, or None when playback should end.
    pub fn next(&mut self, shuffle: bool, repeat: bool) -> Option<usize> {
        let n = self.tracks.len();
        if n == 0 { return None; }
        if !shuffle {
            let i = self.current.map_or(0, |c| c + 1);
            return if i < n { Some(i) } else { repeat.then_some(0) };
        }
        let cur = self.current;
        let unplayed = |h: &[usize]| (0..n).filter(|i| Some(*i) != cur && !h.contains(i)).collect::<Vec<_>>();
        let mut free = unplayed(&self.history);
        if free.is_empty() {
            if !repeat { return None; }
            self.history.clear();
            free = unplayed(&[]);
            if free.is_empty() { return cur; } // a single track repeats
        }
        if self.seed == 0 { self.seed = std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_nanos() as u64 | 1); }
        self.seed ^= self.seed << 13; self.seed ^= self.seed >> 7; self.seed ^= self.seed << 17;
        self.history.extend(cur);
        Some(free[(self.seed % free.len() as u64) as usize])
    }
    /// With shuffle, walks back through what was actually played.
    pub fn previous(&mut self, shuffle: bool) -> usize {
        if shuffle { self.history.pop().or(self.current).unwrap_or(0) }
        else { self.current.and_then(|i| i.checked_sub(1)).unwrap_or(0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn list(n: usize) -> List { List { tracks: vec![PathBuf::new(); n], current: Some(0), ..Default::default() } }
    #[test]
    fn shuffle_and_repeat() {
        let mut l = list(1);
        assert_eq!((l.next(false, false), l.next(false, true), l.next(true, true), l.next(true, false)), (None, Some(0), Some(0), None));
        let mut l = list(5);
        let mut seen = vec![0];
        while let Some(i) = l.next(true, false) { seen.push(i); l.current = Some(i); }
        seen.sort();
        assert_eq!(seen, [0, 1, 2, 3, 4]);
        for _ in 0..50 { let i = l.next(true, true).unwrap(); assert_ne!(Some(i), l.current); l.current = Some(i); }
    }
}

impl List {
    /// Drag reordering; the playing track stays the playing track.
    pub fn move_track(&mut self, from: usize, to: usize) {
        if from >= self.tracks.len() || to >= self.tracks.len() || from == to { return; }
        let track = self.tracks.remove(from);
        self.tracks.insert(to, track);
        self.current = self.current.map(|c| {
            if c == from { return to; }
            let c = if c > from { c - 1 } else { c };
            if c >= to { c + 1 } else { c }
        });
        self.history.clear();
    }
}

#[cfg(test)]
mod move_tests {
    use super::*;
    #[test]
    fn current_follows_reordering() {
        let mut l = List { tracks: ["a", "b", "c", "d"].map(PathBuf::from).to_vec(), current: Some(1), ..Default::default() };
        for (from, to) in [(1, 3), (0, 3), (3, 0), (2, 1)] {
            l.move_track(from, to);
            assert_eq!(l.tracks[l.current.unwrap()], PathBuf::from("b"));
        }
    }
}
