//! Settings remembered between sessions, as `key=value` lines.
use std::{collections::BTreeMap, fs, path::Path};
#[derive(Default, Clone, PartialEq)]
pub struct State(BTreeMap<String, String>);
impl State {
    pub fn load(path: &Path) -> Self {
        Self(fs::read_to_string(path).unwrap_or_default().lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect())
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text: String = self.0.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let tmp = path.with_extension("tmp");
        if let Some(dir) = path.parent() { fs::create_dir_all(dir)?; }
        fs::write(&tmp, text)?;
        fs::rename(tmp, path)
    }
    pub fn get<T: std::str::FromStr>(&self, key: &str) -> Option<T> { self.0.get(key)?.parse().ok() }
    pub fn set(&mut self, key: &str, value: impl ToString) { self.0.insert(key.into(), value.to_string().replace(['\n', '\r'], " ")); }
}
