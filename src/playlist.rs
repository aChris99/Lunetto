use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct List { pub tracks: Vec<PathBuf>, pub current: Option<usize> }

pub fn name(p: &Path) -> String { p.file_stem().unwrap_or_default().to_string_lossy().into_owned() }

impl List {
    /// 0 add, 1 remove, 2 clear, 3 move up, 4 move down. Returns the new selection.
    pub fn edit(&mut self, op: i32, sel: Option<usize>, files: Vec<PathBuf>) -> Option<usize> {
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
