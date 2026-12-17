//! Lecture en cours via l'API système Windows (Spotify, navigateurs, etc.), sur un thread dédié.
use std::sync::{mpsc::Receiver, Arc, Mutex};
use std::time::Duration;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

#[derive(Clone, Default)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub position: f32,
    pub duration: f32,
    pub cover: Arc<Vec<u8>>,
    /// Change à chaque nouvelle pochette.
    pub cover_id: u64,
}

pub enum Cmd {
    Toggle,
    Next,
    Prev,
    Seek(f32),
}

pub type Shared = Arc<Mutex<Option<Track>>>;

pub fn run(shared: Shared, rx: Receiver<Cmd>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let Ok(manager) = Manager::RequestAsync().and_then(|op| op.get()) else { return };
    let mut key = String::new();
    let mut cover = Arc::new(Vec::new());
    let mut cover_id = 0;
    let mut retries = 0;
    loop {
        let cmd = rx.recv_timeout(Duration::from_millis(500)).ok();
        let session = manager.GetCurrentSession().ok();
        if let (Some(s), Some(c)) = (&session, cmd) {
            let op = match c {
                Cmd::Toggle => s.TryTogglePlayPauseAsync(),
                Cmd::Next => s.TrySkipNextAsync(),
                Cmd::Prev => s.TrySkipPreviousAsync(),
                Cmd::Seek(r) => s.TryChangePlaybackPositionAsync(s.GetTimelineProperties().and_then(|t| t.EndTime()).map(|e| (e.Duration as f64 * r as f64) as i64).unwrap_or(0)),
            };
            let _ = op.and_then(|o| o.get());
        }
        let track = session.and_then(|s| {
            let props = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
            let title = props.Title().ok()?.to_string();
            if title.is_empty() {
                return None;
            }
            let artist = props.Artist().map(|a| a.to_string()).unwrap_or_default();
            let new_key = format!("{title}\0{artist}");
            if new_key != key {
                key = new_key;
                cover = Arc::new(Vec::new());
                cover_id += 1;
                retries = 6;
            }
            // La pochette arrive parfois après le titre : on réessaie quelques fois.
            if cover.is_empty() && retries > 0 {
                retries -= 1;
                if let Some(bytes) = (|| -> windows::core::Result<Vec<u8>> {
                    let stream = props.Thumbnail()?.OpenReadAsync()?.get()?;
                    let size = stream.Size()?.min(4_000_000) as u32;
                    let reader = DataReader::CreateDataReader(&stream)?;
                    reader.LoadAsync(size)?.get()?;
                    let mut bytes = vec![0; size as usize];
                    reader.ReadBytes(&mut bytes)?;
                    Ok(bytes)
                })()
                .ok()
                {
                    cover = Arc::new(bytes);
                    cover_id += 1;
                }
            }
            let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map(|p| p == Status::Playing).unwrap_or(false);
            let (position, duration) = s
                .GetTimelineProperties()
                .ok()
                .map(|t| {
                    let secs = |v: windows::core::Result<windows::Foundation::TimeSpan>| v.map(|x| x.Duration as f32 / 1e7).unwrap_or(0.0);
                    let mut pos = secs(t.Position());
                    if playing {
                        let f = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
                        let now = ((f.dwHighDateTime as i64) << 32) | f.dwLowDateTime as i64;
                        let age = t.LastUpdatedTime().map(|u| (now - u.UniversalTime) as f32 / 1e7).unwrap_or(0.0);
                        if (0.0..3600.0).contains(&age) {
                            pos += age;
                        }
                    }
                    (pos, secs(t.EndTime()))
                })
                .unwrap_or_default();
            Some(Track { title, artist, playing, position, duration, cover: cover.clone(), cover_id })
        });
        *shared.lock().unwrap() = track;
    }
}
