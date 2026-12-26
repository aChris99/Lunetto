//! Ten-band peaking equalizer applied to the decoded samples.
use rodio::{source::SeekError, ChannelCount, SampleRate, Source};
use std::{f64::consts::PI, sync::{Arc, Mutex, atomic::{AtomicU32, Ordering}}, time::Duration};

pub const FREQS: [f64; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
#[derive(Default)]
pub struct Settings { pub duck: std::sync::atomic::AtomicBool, pub tap: crate::spectrum::Tap, version: AtomicU32, values: Mutex<(bool, [f32; 11])> }
impl Settings {
    pub fn set(&self, enabled: bool, gains: [f32; 11]) {
        *self.values.lock().unwrap() = (enabled, gains);
        self.version.fetch_add(1, Ordering::Release);
    }
}

pub struct Equalized<S> {
    input: S, settings: Arc<Settings>, seen: u32, format: (ChannelCount, SampleRate), channel: usize,
    fade: f32, batch: Vec<f32>, preamp: f64, limit: f64, on: bool, bands: Vec<[f64; 5]>, state: Vec<[f64; 2]>,
}
impl<S: Source> Equalized<S> {
    pub fn new(input: S, settings: Arc<Settings>) -> Self {
        let mut s = Self { input, settings, seen: 0, format: (0, 0), channel: 0, fade: 1.0, batch: vec![], preamp: 1.0, limit: 1.0, on: false, bands: vec![], state: vec![] };
        s.update();
        s
    }
    fn update(&mut self) {
        let format = (self.input.channels(), self.input.sample_rate());
        let version = self.settings.version.load(Ordering::Acquire);
        if format == self.format && version == self.seen { return; }
        let (on, gains) = *self.settings.values.lock().unwrap();
        self.seen = version;
        self.bands.clear();
        for (&f, &g) in FREQS.iter().zip(&gains) {
            if !on || g == 0.0 || f >= format.1 as f64 * 0.45 { continue; }
            let (a, w) = (10f64.powf(g as f64 / 40.0), 2.0 * PI * f / format.1 as f64);
            let (alpha, cos) = (w.sin() / (2.0 * 1.41), w.cos());
            let a0 = 1.0 + alpha / a;
            self.bands.push([(1.0 + alpha * a) / a0, -2.0 * cos / a0, (1.0 - alpha * a) / a0, -2.0 * cos / a0, (1.0 - alpha / a) / a0]);
        }
        self.on = on;
        self.preamp = if on { 10f64.powf(gains[10] as f64 / 20.0) } else { 1.0 };
        self.format = format;
        self.state = vec![[0.0; 2]; 10 * format.0 as usize];
        self.channel = 0;
    }
}
impl<S: Source> Iterator for Equalized<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.channel == 0 {
            self.update();
            // 25 ms ramp towards silence or full level
            let step = 40.0 / self.format.1.max(1) as f32;
            let target = if self.settings.duck.load(Ordering::Relaxed) { 0.0 } else { 1.0 };
            self.fade += (target - self.fade).clamp(-step, step);
        }
        let mut x = self.input.next()? as f64 * self.preamp;
        for (i, c) in self.bands.iter().enumerate() {
            let z = &mut self.state[self.channel * 10 + i];
            let y = c[0] * x + z[0];
            *z = [c[1] * x - c[3] * y + z[1], c[2] * x - c[4] * y];
            x = y;
        }
        if self.channel == 0 {
            self.batch.push(x as f32);
            if self.batch.len() >= 256 { self.settings.tap.push(&self.batch, self.format.1); self.batch.clear(); }
        }
        self.channel = (self.channel + 1) % (self.format.0 as usize).max(1);
        // Floating point has headroom inside the chain; only the output needs protecting.
        // Instant attack and slow recovery, instead of hard clipping.
        if self.on {
            self.limit += (1.0 - self.limit) * 0.00005;
            if x.abs() * self.limit > 1.0 { self.limit = 1.0 / x.abs(); }
            x *= self.limit;
        }
        Some(x as f32 * self.fade)
    }
}
impl<S: Source> Source for Equalized<S> {
    fn current_span_len(&self) -> Option<usize> { self.input.current_span_len() }
    fn channels(&self) -> ChannelCount { self.input.channels() }
    fn sample_rate(&self) -> SampleRate { self.input.sample_rate() }
    fn total_duration(&self) -> Option<Duration> { self.input.total_duration() }
    fn try_seek(&mut self, t: Duration) -> Result<(), SeekError> {
        self.input.try_seek(t)?;
        self.state.fill([0.0; 2]);
        self.fade = 0.0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn peak(on: bool, gain: f32, pre: f32) -> f32 {
        let tone: Vec<f32> = (0..44100).map(|i| (i as f32 * 1000.0 / 44100.0 * std::f32::consts::TAU).sin() * 0.2).collect();
        let s = Arc::new(Settings::default());
        let mut g = [0.0; 11];
        g[10] = pre;
        g[5] = gain;
        s.set(on, g);
        Equalized::new(rodio::buffer::SamplesBuffer::new(1, 44100, tone), s).skip(22050).fold(0.0, |m, v| m.max(v.abs()))
    }
    #[test]
    fn seeking_fades_in_from_silence() {
        let s = Arc::new(Settings::default());
        let mut e = Equalized::new(rodio::buffer::SamplesBuffer::new(1, 44100, vec![0.5f32; 44100]), s);
        e.try_seek(Duration::from_millis(500)).unwrap();
        assert!(e.next().unwrap() < 0.01);
        assert_eq!(e.nth(2000), Some(0.5));
    }
    #[test]
    fn changes_audio_only_when_enabled() {
        assert!((peak(false, -12.0, 12.0) - 0.2).abs() < 0.005);
        assert!((peak(true, -12.0, 0.0) - 0.05).abs() < 0.005); // -12 dB
        assert!((peak(true, 0.0, -6.0) - 0.1).abs() < 0.005);
        assert!(peak(true, 12.0, 12.0) <= 1.0);
    }
}
