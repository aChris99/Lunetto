//! Spectrum analysis of the audio being played, independent of the GUI.
use std::{f32::consts::TAU, sync::Mutex};
const N: usize = 1024;

#[derive(Default)]
pub struct Tap(Mutex<(Vec<f32>, u32)>);
impl Tap {
    /// Called from the audio thread: never waits.
    pub fn push(&self, samples: &[f32], rate: u32) {
        let Ok(mut t) = self.0.try_lock() else { return };
        t.0.extend_from_slice(samples);
        let extra = t.0.len().saturating_sub(N);
        t.0.drain(..extra);
        t.1 = rate;
    }
    pub fn clear(&self) { self.0.lock().unwrap().0.clear(); }
    /// Levels 0..1 for `bars` logarithmically spaced bands.
    pub fn levels(&self, bars: usize) -> Vec<f32> {
        let (s, rate) = { let t = self.0.lock().unwrap(); (t.0.clone(), t.1 as f32) };
        if s.len() < N { return vec![0.0; bars]; }
        let mut x: Vec<(f32, f32)> = s.iter().enumerate().map(|(i, v)| (v * (0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()), 0.0)).collect();
        fft(&mut x);
        let bin = |i: usize| (50.0 * (16000f32 / 50.0).powf(i as f32 / bars as f32) * N as f32 / rate) as usize;
        (0..bars).map(|b| {
            let lo = bin(b).clamp(1, N / 2 - 1);
            let peak = x[lo..bin(b + 1).clamp(lo + 1, N / 2)].iter().map(|c| c.0.hypot(c.1) * 4.0 / N as f32).fold(0.0, f32::max);
            ((20.0 * peak.max(1e-6).log10() + 60.0) / 60.0).clamp(0.0, 1.0)
        }).collect()
    }
}

fn fft(x: &mut [(f32, f32)]) {
    let n = x.len();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - n.trailing_zeros());
        if i < j { x.swap(i, j); }
    }
    let mut len = 2;
    while len <= n {
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (-TAU * k as f32 / len as f32).sin_cos();
                let (a, b) = (x[start + k], x[start + k + len / 2]);
                let t = (b.0 * c - b.1 * s, b.0 * s + b.1 * c);
                x[start + k] = (a.0 + t.0, a.1 + t.1);
                x[start + k + len / 2] = (a.0 - t.0, a.1 - t.1);
            }
        }
        len *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tone_lights_its_own_band() {
        let t = Tap::default();
        let tone: Vec<f32> = (0..N).map(|i| (TAU * 1000.0 * i as f32 / 44100.0).sin()).collect();
        t.push(&tone, 44100);
        let l = t.levels(24);
        let top = (0..24).max_by(|&a, &b| l[a].total_cmp(&l[b])).unwrap();
        assert_eq!(top, 12);
        assert!(l[2] < 0.3);
    }
}
