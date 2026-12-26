//! Audio engine: runs on its own thread and knows nothing about the GUI.
use rodio::{Decoder, OutputStreamBuilder, Sink, Source};
use std::{fs::File, io::BufReader, path::PathBuf, sync::{mpsc, Arc, Mutex}, time::Duration};

pub enum Cmd { Load(PathBuf), Play, Toggle, Stop, Seek(f32), Volume(f32) }

#[derive(Default, Clone)]
pub struct Status { pub position: f32, pub duration: f32, pub finished: bool, pub state: &'static str, pub error: Option<String> }

pub fn start(eq: Arc<crate::eq::Settings>) -> (mpsc::Sender<Cmd>, Arc<Mutex<Status>>) {
    let (tx, rx) = mpsc::channel();
    let status = Arc::new(Mutex::new(Status::default()));
    let shared = status.clone();
    std::thread::spawn(move || {
        let Ok(stream) = OutputStreamBuilder::open_default_stream() else {
            shared.lock().unwrap().error = Some("No audio output device".into());
            return;
        };
        let mut sink: Option<Sink> = None;
        let mut path: Option<PathBuf> = None;
        let mut volume = 0.8;
        let open = |p: &PathBuf, volume: f32| -> Result<(Sink, f32), String> {
            let file = File::open(p).map_err(|e| e.to_string())?;
            // FLAC seeking needs the stream length, which Decoder::new does not pass on
            let len = file.metadata().map_err(|e| e.to_string())?.len();
            let source = Decoder::builder().with_data(BufReader::new(file)).with_byte_len(len).with_seekable(true)
                .build().map_err(|e| e.to_string())?;
            let duration = source.total_duration().map_or(0.0, |d| d.as_secs_f32());
            let sink = Sink::connect_new(stream.mixer());
            sink.set_volume(volume);
            sink.append(crate::eq::Equalized::new(source, eq.clone()));
            Ok((sink, duration))
        };
        loop {
            let cmd = rx.recv_timeout(Duration::from_millis(100));
            let seeking = matches!(cmd, Ok(Cmd::Seek(_)));
            if seeking {
                eq.duck.store(true, std::sync::atomic::Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(45));
            }
            let mut st = shared.lock().unwrap();
            // Checked first: the match below moves the path out of `cmd`
            let play = matches!(cmd, Ok(Cmd::Play))
                || (matches!(cmd, Ok(Cmd::Toggle)) && sink.as_ref().map_or(true, |s| s.is_paused()));
            match cmd {
                Ok(Cmd::Load(p)) => { path = Some(p); sink = None; *st = Status::default(); }
                Ok(Cmd::Stop) => { sink = None; st.position = 0.0; st.finished = false; }
                Ok(Cmd::Toggle) => if let Some(s) = &sink { if !play { s.pause() } },
                Ok(Cmd::Volume(v)) => { volume = v; if let Some(s) = &sink { s.set_volume(v) } }
                Ok(Cmd::Seek(t)) => if let Some(s) = &sink {
                    if let Err(e) = s.try_seek(Duration::from_secs_f32(t.max(0.0))) { st.error = Some(format!("Seek failed: {e}")); }
                },
                Ok(Cmd::Play) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(_) => {}
            }
            if seeking { eq.duck.store(false, std::sync::atomic::Ordering::Relaxed); }
            // Load is always followed by Play
            if play {
                if let Some(s) = &sink { s.play() }
                else if let Some(p) = &path {
                    match open(p, volume) {
                        Ok((s, d)) => { sink = Some(s); st.duration = d; }
                        Err(e) => { st.error = Some(e); st.finished = true; }
                    }
                }
            }
            if let Some(s) = &sink {
                st.position = s.get_pos().as_secs_f32();
                if s.empty() { st.finished = true; sink = None; }
            }
            st.state = match &sink { None => "Stopped", Some(s) if s.is_paused() => "Paused", _ => "Playing" };
        }
    });
    (tx, status)
}

/// Length of a file in seconds, read from its headers.
pub fn duration(path: &std::path::Path) -> Option<f32> {
    let file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let source = Decoder::builder().with_data(BufReader::new(file)).with_byte_len(len).with_seekable(true).build().ok()?;
    source.total_duration().map(|d| d.as_secs_f32())
}
