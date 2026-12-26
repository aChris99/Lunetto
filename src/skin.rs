//! Loads and validates ZIP skins. Skins only describe appearance; element ids select behaviour.
use crate::SkinEl;
use serde::Deserialize;
use std::{fs::File, io::Read, path::Path};

const MIN: [u32; 2] = [64, 16];
const MAX: [u32; 2] = [1600, 1200];

#[derive(Deserialize)]
struct Manifest { format: u32, main: Layout }
#[derive(Deserialize)]
struct Layout { size: [u32; 2], background: Option<String>, element: Vec<Element> }
#[derive(Deserialize, Default)]
#[serde(default)]
struct Element {
    r#type: String, id: String, rect: [i32; 4], hit: Option<[i32; 4]>, z: i32, hidden: bool,
    text: String, color: Option<String>, fill: Option<String>, font_size: Option<f32>, bold: bool, align: String,
    normal: Option<String>, hover: Option<String>, pressed: Option<String>, active: Option<String>, knob: Option<String>,
}

pub struct Skin { pub size: [u32; 2], pub background: slint::Color, pub elements: Vec<SkinEl>, pub warnings: usize }

fn color(text: &Option<String>, default: u32) -> slint::Color {
    let hex = text.as_deref().and_then(|t| t.strip_prefix('#'));
    let value = hex.and_then(|h| u32::from_str_radix(h, 16).ok().map(|v| if h.len() == 6 { 0xff00_0000 | v } else { v.rotate_right(8) }));
    slint::Color::from_argb_encoded(value.unwrap_or(default))
}

fn read(zip: &mut zip::ZipArchive<File>, name: &str) -> Option<Vec<u8>> {
    let mut data = vec![];
    zip.by_name(name).ok()?.take(8 << 20).read_to_end(&mut data).ok()?;
    Some(data)
}

/// Checks geometry and that the user can still play, close and get back to Configuration.
fn validate(m: &Manifest) -> Result<(), String> {
    if m.format != 1 { return Err("Unsupported skin format".into()); }
    let [w, h] = m.main.size;
    if w < MIN[0] || h < MIN[1] || w > MAX[0] || h > MAX[1] { return Err(format!("Window size {w}x{h} is outside the allowed limits")); }
    if m.main.element.len() > 500 { return Err("Too many elements".into()); }
    for id in ["play", "close", "config"] {
        let usable = m.main.element.iter().any(|e| {
            let [x, y, ew, eh] = e.rect;
            let [_, _, hw, hh] = e.hit.unwrap_or([0, 0, ew, eh]);
            e.r#type == "button" && e.id == id && !e.hidden && hw >= 8 && hh >= 8 && x >= 0 && y >= 0 && x + ew <= w as i32 && y + eh <= h as i32
        });
        if !usable { return Err(format!("The skin needs a visible, usable '{id}' button")); }
    }
    Ok(())
}

pub fn load(path: &Path) -> Result<Skin, String> {
    let mut zip = zip::ZipArchive::new(File::open(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let text = read(&mut zip, "skin.toml").ok_or("skin.toml is missing")?;
    let mut m: Manifest = toml::from_str(&String::from_utf8_lossy(&text)).map_err(|e| format!("skin.toml: {}", e.message()))?;
    validate(&m)?;
    m.main.element.sort_by_key(|e| e.z); // stable: ties keep file order
    let (mut elements, mut warnings) = (vec![], 0);
    for e in m.main.element.into_iter().filter(|e| !e.hidden) {
        let kind = match e.r#type.as_str() { "image" => 0, "text" => 1, "button" => 2, "slider" => 3, "spectrum" => 4, "drag" => 5, _ => { warnings += 1; continue } };
        // A missing or broken image becomes empty, and the renderer draws a plain substitute
        let mut image = |name: &Option<String>| {
            let Some(name) = name else { return (slint::Image::default(), false) };
            let decoded = read(&mut zip, name).and_then(|data| {
                let mut reader = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().ok()?;
                let mut limits = image::Limits::default();
                (limits.max_image_width, limits.max_image_height) = (Some(4096), Some(4096));
                reader.limits(limits);
                reader.decode().ok()
            });
            match decoded {
                Some(d) => {
                    let p = d.to_rgba8();
                    (slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(p.as_raw(), p.width(), p.height())), true)
                }
                None => { warnings += 1; (slint::Image::default(), false) }
            }
        };
        let (normal, has_normal) = image(&e.normal);
        let (hover, has_hover) = image(&e.hover);
        let (pressed, has_pressed) = image(&e.pressed);
        let (active, has_active) = image(&e.active);
        let (knob, has_knob) = image(&e.knob);
        let [x, y, w, h] = e.rect.map(|v| v as f32);
        let [hx, hy, hw, hh] = e.hit.map_or([0.0, 0.0, w, h], |r| r.map(|v| v as f32));
        elements.push(SkinEl {
            kind, id: e.id.into(), text: e.text.into(), x, y, w, h, hx, hy, hw, hh,
            color: color(&e.color, 0xffff_d45c), fill: color(&e.fill, 0xff2a_2240),
            font_size: e.font_size.unwrap_or(12.0).clamp(6.0, 96.0), bold: e.bold,
            align: match e.align.as_str() { "center" => 1, "right" => 2, _ => 0 },
            normal, hover, pressed, active, knob, has_normal, has_hover, has_pressed, has_active, has_knob,
        });
    }
    Ok(Skin { size: m.main.size, background: color(&m.main.background, 0xff17_131f), elements, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_skin_is_valid_and_broken_ones_are_not() {
        let mut m: Manifest = toml::from_str(include_str!("../skins/compact/skin.toml")).unwrap();
        assert!(validate(&m).is_ok());
        m.main.element.retain(|e| e.id != "close");
        assert!(validate(&m).is_err());
    }
}
