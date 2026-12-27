//! Touches multimédias et fenêtre « À l'écoute » de Windows.

use m36_core::library::Track;
use m36_core::playback::player::Player;
use m36_core::playback::{Command, PlaybackController, PlayerState};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct SystemMedia {
    controls: MediaControls,
    track: Option<i64>,
    playing: Option<bool>,
    sent: Instant,
}

impl SystemMedia {
    pub fn new(window: &impl HasWindowHandle, player: Arc<Player>) -> Option<Self> {
        let RawWindowHandle::Win32(h) = window.window_handle().ok()?.as_raw() else { return None };
        let config = PlatformConfig {
            display_name: "36MusicPC",
            dbus_name: "musicpc36",
            hwnd: Some(h.hwnd.get() as *mut std::ffi::c_void),
        };
        let mut controls = MediaControls::new(config)
            .inspect_err(|e| tracing::warn!("contrôles multimédias : {e:?}"))
            .ok()?;
        controls
            .attach(move |e| {
                player.execute(match command(e) {
                    Some(c) => c,
                    None => return,
                })
            })
            .ok()?;
        Some(Self { controls, track: None, playing: None, sent: Instant::now() })
    }

    /// Transmet le titre et la position ; ne parle à Windows que si quelque chose a changé.
    pub fn update(&mut self, s: &PlayerState, cover: impl Fn(&Track) -> Option<std::path::PathBuf>) {
        let id = s.track.as_ref().map(|t| t.id);
        if id != self.track {
            self.track = id;
            self.playing = None;
            if let Some(t) = &s.track {
                let url = cover(t).filter(|p| p.exists()).map(|p| format!("file://{}", p.display()));
                let result = self.controls.set_metadata(MediaMetadata {
                    title: Some(&t.title),
                    artist: Some(&t.artist),
                    album: Some(&t.album),
                    cover_url: url.as_deref(),
                    duration: Some(Duration::from_secs_f64(t.duration.max(0.0))),
                });
                if let Err(e) = result {
                    tracing::debug!("métadonnées Windows : {e:?}");
                }
            }
        }
        if self.playing != Some(s.playing) || self.sent.elapsed() > Duration::from_secs(5) {
            self.playing = Some(s.playing);
            self.sent = Instant::now();
            let progress = Some(MediaPosition(Duration::from_secs_f64(s.position.max(0.0))));
            let _ = self.controls.set_playback(match (s.playing, &s.track) {
                (true, _) => MediaPlayback::Playing { progress },
                (false, Some(_)) => MediaPlayback::Paused { progress },
                _ => MediaPlayback::Stopped,
            });
        }
    }
}

fn command(e: MediaControlEvent) -> Option<Command> {
    Some(match e {
        MediaControlEvent::Play => Command::Play,
        MediaControlEvent::Pause => Command::Pause,
        MediaControlEvent::Toggle => Command::Toggle,
        MediaControlEvent::Next => Command::Next,
        MediaControlEvent::Previous => Command::Previous,
        MediaControlEvent::Stop => Command::Stop,
        MediaControlEvent::Seek(SeekDirection::Forward) => Command::SeekBy(10.0),
        MediaControlEvent::Seek(SeekDirection::Backward) => Command::SeekBy(-10.0),
        MediaControlEvent::SeekBy(d, t) => {
            let s = t.as_secs_f64();
            Command::SeekBy(if d == SeekDirection::Forward { s } else { -s })
        }
        MediaControlEvent::SetPosition(p) => Command::Seek(p.0.as_secs_f64()),
        MediaControlEvent::SetVolume(v) => Command::SetVolume(v as f32),
        _ => return None,
    })
}
