//! Loads and validates ZIP skins. Skins only describe appearance; element ids select behaviour.
use crate::SkinEl;
use serde::Deserialize;
use std::{fs::File, io::Read, path::Path};

const MIN: [u32; 2] = [64, 16];
const MAX: [u32; 2] = [1600, 1200];

#[derive(Deserialize)]
struct Manifest { format: u32, main: Layout, equalizer: Option<Layout>, playlist: Option<Layout> }
#[derive(Deserialize)]
struct Layout { size: [u32; 2], min_height: Option<u32>, background: Option<String>, element: Vec<Element> }
#[derive(Deserialize, Default)]
#[serde(default)]
struct Element {
    r#type: String, id: String, rect: [i32; 4], hit: Option<[i32; 4]>, z: i32, hidden: bool,
    text: String, color: Option<String>, fill: Option<String>, font_size: Option<f32>, bold: bool, align: String,
    anchor: String, hit_alpha: Option<u8>, accent: Option<String>, highlight: Option<String>, alt: Option<String>, thumb: Option<String>,
    normal: Option<String>, hover: Option<String>, pressed: Option<String>, active: Option<String>, knob: Option<String>,
}

pub struct Part { pub size: [u32; 2], pub min_height: u32, pub background: slint::Color, pub elements: Vec<SkinEl> }
pub struct Skin { pub main: Part, pub equalizer: Option<Part>, pub playlist: Option<Part>, pub warnings: usize }

thread_local!(static MASKS: std::cell::RefCell<Vec<(u32, u32, Vec<u8>, u8)>> = Default::default());
/// Is the image opaque at this fraction of its width and height?
pub fn hit(mask: i32, x: f32, y: f32) -> bool {
    MASKS.with(|m| m.borrow().get(mask as usize).is_some_and(|(w, h, alpha, limit)| {
        if !(0.0..1.0).contains(&x) || !(0.0..1.0).contains(&y) { return false; }
        alpha[((y * *h as f32) as u32 * w + (x * *w as f32) as u32) as usize] >= *limit
    }))
}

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
    let m: Manifest = toml::from_str(&String::from_utf8_lossy(&text)).map_err(|e| format!("skin.toml: {}", e.message()))?;
    validate(&m)?;
    let mut warnings = 0;
    MASKS.with(|m| m.borrow_mut().clear());
    let main = part(&mut zip, m.main, &mut warnings);
    // A broken equalizer or playlist layout only loses that window's skin
    let mut optional = |zip: &mut _, layout: Option<Layout>, needs: &[&str]| {
        let l = layout?;
        let ok = (64..=1600).contains(&l.size[0]) && (16..=1200).contains(&l.size[1]) && l.element.len() <= 500
            && needs.iter().all(|id| l.element.iter().any(|e| e.id == *id && !e.hidden));
        if !ok { warnings += 1; return None; }
        Some(part(zip, l, &mut warnings))
    };
    let equalizer = optional(&mut zip, m.equalizer, &["close", "on", "presets", "preamp", "band0", "band1", "band2", "band3", "band4", "band5", "band6", "band7", "band8", "band9"]);
    let playlist = optional(&mut zip, m.playlist, &["close", "list"]);
    Ok(Skin { main, equalizer, playlist, warnings })
}

fn part(zip: &mut zip::ZipArchive<File>, mut layout: Layout, warnings: &mut usize) -> Part {
    layout.element.sort_by_key(|e| e.z);
    let mut elements = vec![];
    for e in layout.element.into_iter().filter(|e| !e.hidden) {
        let kind = match e.r#type.as_str() { "image" => 0, "text" => 1, "button" => 2, "slider" => 3, "spectrum" => 4, "drag" => 5, "vslider" => 6, "list" => 7, "resize" => 8, _ => { *warnings += 1; continue } };
        let mut mask = -1;
        let mut image = |name: &Option<String>, shape: bool| {
            let Some(name) = name else { return (slint::Image::default(), false) };
            let decoded = read(zip, name).and_then(|data| {
                let mut reader = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().ok()?;
                let mut limits = image::Limits::default();
                (limits.max_image_width, limits.max_image_height) = (Some(4096), Some(4096));
                reader.limits(limits);
                reader.decode().ok()
            });
            let Some(d) = decoded else { *warnings += 1; return (slint::Image::default(), false) };
            let p = d.to_rgba8();
            let limit = e.hit_alpha.unwrap_or(32);
            if shape && limit > 0 && e.hit.is_none() {
                MASKS.with(|m| { let mut m = m.borrow_mut(); mask = m.len() as i32; m.push((p.width(), p.height(), p.pixels().map(|x| x[3]).collect(), limit)); });
            }
            (slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(p.as_raw(), p.width(), p.height())), true)
        };
        let (normal, has_normal) = image(&e.normal, kind == 2);
        let (hover, has_hover) = image(&e.hover, false);
        let (pressed, has_pressed) = image(&e.pressed, false);
        let (active, has_active) = image(&e.active, false);
        let (knob, has_knob) = image(&e.knob, false);
        let [x, y, w, h] = e.rect.map(|v| v as f32);
        let [hx, hy, hw, hh] = e.hit.map_or([0.0, 0.0, w, h], |r| r.map(|v| v as f32));
        let index = if e.id == "preamp" { 10 } else { e.id.strip_prefix("band").and_then(|n| n.parse().ok()).filter(|n| *n < 10).unwrap_or(0) };
        elements.push(SkinEl {
            kind, id: e.id.into(), text: e.text.into(), x, y, w, h, hx, hy, hw, hh, mask, index,
            anchor: match e.anchor.as_str() { "bottom" => 1, "stretch" => 2, _ => 0 },
            color: color(&e.color, 0xffff_d45c), fill: color(&e.fill, 0xff2a_2240), accent: color(&e.accent, 0xffff_ffff),
            highlight: color(&e.highlight, 0xff3d_3058), alt: color(&e.alt, 0x2000_0000), thumb: color(&e.thumb, 0xff7c_4dcc),
            font_size: e.font_size.unwrap_or(12.0).clamp(6.0, 96.0), bold: e.bold,
            align: match e.align.as_str() { "center" => 1, "right" => 2, _ => 0 },
            normal, hover, pressed, active, knob, has_normal, has_hover, has_pressed, has_active, has_knob,
        });
    }
    let min_height = layout.min_height.unwrap_or(layout.size[1]).clamp(64, 1200);
    Part { size: layout.size, min_height, background: color(&layout.background, 0xff17_131f), elements }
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
