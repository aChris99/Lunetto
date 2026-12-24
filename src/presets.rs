//! EQ presets: ten bands plus preamp (index 10). User presets are kept in a small text file.
use std::{fs, io, path::PathBuf};
pub type Values = [f32; 11];
const BUILTIN: [(&str, [f32; 10]); 6] = [("Flat", [0.; 10]),
    ("Rock", [5.,4.,3.,1.,-1.,-1.,1.,3.,4.,4.]), ("Pop", [-1.,0.,2.,4.,4.,3.,1.,0.,-1.,-1.]),
    ("Jazz", [3.,2.,1.,2.,-1.,-1.,0.,1.,2.,3.]), ("Bass boost", [7.,6.,4.,2.,0.,0.,0.,0.,0.,0.]),
    ("Treble boost", [0.,0.,0.,0.,0.,1.,2.,4.,6.,7.])];
pub struct Presets { pub user: Vec<(String, Values)>, path: PathBuf, readable: bool }

fn builtin(name: &str) -> bool { BUILTIN.iter().any(|b| b.0.eq_ignore_ascii_case(name)) }

impl Presets {
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_CONFIG_HOME")).map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
        base.join("Lunetto").join("presets.txt")
    }
    pub fn load(path: PathBuf) -> Self {
        let (text, readable) = match fs::read_to_string(&path) {
            Ok(t) => (t, true),
            Err(e) => (String::new(), e.kind() == io::ErrorKind::NotFound),
        };
        let user = text.lines().filter_map(|l| {
            let (name, nums) = l.split_once('\t')?;
            let v: Vec<f32> = nums.split(' ').filter_map(|n| n.parse::<f32>().ok()).map(|n| n.clamp(-12., 12.)).collect();
            Some((name.to_string(), v.try_into().ok()?))
        }).collect();
        Self { user, path, readable }
    }
    pub fn names(&self) -> Vec<String> { BUILTIN.iter().map(|b| b.0.to_string()).chain(self.user.iter().map(|u| u.0.clone())).collect() }
    pub fn get(&self, i: usize) -> Option<Values> {
        if let Some((_, g)) = BUILTIN.get(i) {
            let mut v = [0.; 11];
            v[..10].copy_from_slice(g);
            v[10] = -g.iter().fold(0f32, |m, &x| m.max(x)); // headroom for boosts
            return Some(v);
        }
        self.user.get(i - BUILTIN.len()).map(|u| u.1)
    }
    /// Adds or overwrites a user preset.
    pub fn save(&mut self, name: &str, values: Values) -> Result<(), String> {
        let name = name.replace(['\t', '\n', '\r'], " ").trim().to_string();
        if name.is_empty() || builtin(&name) { return Err("Choose a name that is not empty or built in".into()); }
        match self.user.iter_mut().find(|u| u.0 == name) { Some(u) => u.1 = values, None => self.user.push((name, values)) }
        self.write()
    }
    /// `marks` follows the order of `user`, so built-ins cannot be selected.
    pub fn delete(&mut self, marks: &[bool]) -> Result<(), String> {
        let mut m = marks.iter();
        self.user.retain(|_| !*m.next().unwrap_or(&false));
        self.write()
    }
    fn write(&self) -> Result<(), String> {
        if !self.readable { return Err("Preset file could not be read, so it was not overwritten".into()); }
        let text: String = self.user.iter().map(|(n, v)| format!("{n}\t{}\n", v.map(|x| x.to_string()).join(" "))).collect();
        let tmp = self.path.with_extension("tmp");
        fs::create_dir_all(self.path.parent().unwrap_or(&self.path)).and_then(|_| fs::write(&tmp, text))
            .and_then(|_| fs::rename(&tmp, &self.path)).map_err(|e| format!("Could not save presets: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persists_and_protects_builtins() {
        let path = std::env::temp_dir().join("lunetto-test/presets.txt");
        let _ = fs::remove_file(&path);
        let mut p = Presets::load(path.clone());
        assert!(p.save("Rock", [0.; 11]).is_err());
        p.save("Mine", [-3.5; 11]).unwrap();
        let mut p = Presets::load(path.clone());
        assert_eq!(p.get(6), Some([-3.5; 11]));
        p.delete(&[true]).unwrap();
        assert_eq!(Presets::load(path).names().len(), 6);
    }
}
