//! Per-user file associations (HKCU only, so no administrator rights).
pub const FORMATS: [&str; 6] = ["mp3", "flac", "wav", "ogg", "m4a", "aac"];

/// Opens a file, folder or URL with the system's handler.
pub fn open(target: &str) {
    let _ = std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" }).arg(target).spawn();
}

#[cfg(windows)]
fn reg(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg").args(args).creation_flags(0x0800_0000 /* no console */)
        .output().is_ok_and(|o| o.status.success())
}
#[cfg(not(windows))]
fn reg(_: &[&str]) -> bool { false }

const PROGID: &str = r"HKCU\Software\Classes\Lunetto.Audio";
const CAPS: &str = r"HKCU\Software\Lunetto\Capabilities";
fn open_with(ext: &str) -> String { format!(r"HKCU\Software\Classes\.{ext}\OpenWithProgids") }

pub fn is_registered(ext: &str) -> bool { reg(&["query", &open_with(ext), "/v", "Lunetto.Audio"]) }

/// Makes the registry match `wanted` (same order as FORMATS).
pub fn apply(wanted: &[bool]) -> Result<(), String> {
    if !cfg!(windows) { return Err("File associations are only available on Windows".into()); }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.display();
    let mut ok = true;
    let mut add = |key: &str, name: Option<&str>, data: &str| {
        let mut a = vec!["add", key, "/f", "/d", data];
        match name { Some(n) => a.extend(["/v", n]), None => a.push("/ve") }
        ok &= reg(&a);
    };
    if wanted.contains(&true) {
        add(PROGID, None, "Audio file (Lunetto)");
        add(&format!(r"{PROGID}\DefaultIcon"), None, &format!("{exe},0"));
        add(&format!(r"{PROGID}\shell\open\command"), None, &format!("\"{exe}\" \"%1\""));
        add(CAPS, Some("ApplicationName"), "Lunetto");
        add(CAPS, Some("ApplicationDescription"), "Lunetto music player");
        add(r"HKCU\Software\RegisteredApplications", Some("Lunetto"), r"Software\Lunetto\Capabilities");
    }
    for (ext, &on) in FORMATS.iter().zip(wanted) {
        let dotted = format!(".{ext}");
        if on {
            add(&open_with(ext), Some("Lunetto.Audio"), "");
            add(&format!(r"{CAPS}\FileAssociations"), Some(&dotted), "Lunetto.Audio");
        } else if is_registered(ext) {
            reg(&["delete", &open_with(ext), "/v", "Lunetto.Audio", "/f"]);
            reg(&["delete", &format!(r"{CAPS}\FileAssociations"), "/v", &dotted, "/f"]);
        }
    }
    if !wanted.contains(&true) {
        reg(&["delete", PROGID, "/f"]);
        reg(&["delete", r"HKCU\Software\Lunetto", "/f"]);
        reg(&["delete", r"HKCU\Software\RegisteredApplications", "/v", "Lunetto", "/f"]);
    }
    if ok { Ok(()) } else { Err("Windows rejected part of the registration".into()) }
}
