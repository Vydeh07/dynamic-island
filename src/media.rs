use crate::artwork::{self, Artwork};

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use windows::Foundation::TypedEventHandler;

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};

use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_MEDIA_UPDATE: u32 = WM_APP + 1;

const FALLBACK_INTERVAL: Duration = Duration::from_secs(2);
const MAX_CONSECUTIVE_ERRORS: u32 = 3;
const ARTWORK_RECHECK_INTERVAL: Duration = Duration::from_secs(10);

// =====================================================
// MEDIA DATA
// =====================================================

#[derive(Clone, Debug, PartialEq)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub source: String,
    pub playing: bool,
    pub artwork: Option<Arc<Artwork>>,
    pub position: i64,
    pub duration: i64,
    pub start_position: i64,
    pub can_seek: bool,
}

// =====================================================
// MEDIA COMMANDS
// =====================================================

#[derive(Clone, Copy)]
pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
    Seek(i64),
    Refresh,
    Shutdown,
}

// =====================================================
// SHARED STATE
// =====================================================

static MEDIA_INFO: Mutex<Option<MediaInfo>> = Mutex::new(None);

static COMMAND_SENDER: OnceLock<Sender<MediaCommand>> = OnceLock::new();

pub fn get_media() -> Option<MediaInfo> {
    MEDIA_INFO.lock().ok()?.clone()
}

pub fn send_command(command: MediaCommand) {
    if let Some(sender) = COMMAND_SENDER.get() {
        let _ = sender.send(command);
    }
}

// =====================================================
// UI NOTIFICATION
// =====================================================

fn publish_media(info: Option<MediaInfo>, window_handle: isize) {
    let Ok(mut current) = MEDIA_INFO.lock() else {
        return;
    };

    // Avoid unnecessary UI updates.
    if *current == info {
        return;
    }

    *current = info;

    // Release the mutex before notifying the UI.
    drop(current);

    unsafe {
        PostMessageW(window_handle as _, WM_MEDIA_UPDATE, 0, 0);
    }
}

// =====================================================
// MEDIA INFORMATION
// =====================================================

fn read_media(
    session: &GlobalSystemMediaTransportControlsSession,
    artwork_dirty: &AtomicBool,
    last_artwork_check: &mut Option<Instant>,
) -> windows::core::Result<Option<MediaInfo>> {
    let properties = session.TryGetMediaPropertiesAsync()?.get()?;

    let title = properties.Title()?.to_string_lossy();

    if title.is_empty() {
        return Ok(None);
    }

    let artist = properties.Artist()?.to_string_lossy();

    let source = session.SourceAppUserModelId()?.to_string_lossy();

    let playback = session.GetPlaybackInfo()?;
    let status = playback.PlaybackStatus()?;

    let playing = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;

    let paused = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused;

    if !playing && !paused {
        return Ok(None);
    }

    // -------------------------------------------------
    // Artwork caching and automatic refresh
    // -------------------------------------------------

    let previous = get_media();

    let cached = previous
        .as_ref()
        .filter(|old| old.title == title && old.artist == artist && old.source == source);

    let dirty = artwork_dirty.swap(false, Ordering::AcqRel);

    let due = last_artwork_check
        .map(|last| last.elapsed() >= ARTWORK_RECHECK_INTERVAL)
        .unwrap_or(true);

    let artwork = if cached.is_none() || dirty || due {
        *last_artwork_check = Some(Instant::now());

        match artwork::load_artwork(&properties) {
            Some(new_art) => {
                // Reuse the existing allocation
                // if the image has not changed.
                match cached.and_then(|old| old.artwork.as_ref()) {
                    Some(old) if old.as_ref() == &new_art => Some(Arc::clone(old)),

                    _ => Some(Arc::new(new_art)),
                }
            }

            // Preserve cached artwork if the
            // current request temporarily fails.
            None => cached.and_then(|old| old.artwork.clone()),
        }
    } else {
        cached.and_then(|old| old.artwork.clone())
    };

    // -------------------------------------------------
    // Playback timeline
    // -------------------------------------------------

    let mut position: i64 = 0;
    let mut duration: i64 = 0;
    let mut start_position: i64 = 0;

    if let Ok(timeline) = session.GetTimelineProperties() {
        let start = timeline.StartTime().map(|v| v.Duration).unwrap_or(0);

        let end = timeline.EndTime().map(|v| v.Duration).unwrap_or(0);

        let current = timeline.Position().map(|v| v.Duration).unwrap_or(0);

        start_position = start;

        duration = end.saturating_sub(start).max(0);

        position = current.saturating_sub(start).clamp(0, duration);
    }

    let can_seek = playback
        .Controls()
        .and_then(|controls| controls.IsPlaybackPositionEnabled())
        .unwrap_or(false)
        && duration > 0;

    Ok(Some(MediaInfo {
        title,
        artist,
        source,
        playing,
        artwork,
        position,
        duration,
        start_position,
        can_seek,
    }))
}

// =====================================================
// PLAYBACK CONTROLS
// =====================================================

fn execute_command(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    command: MediaCommand,
) -> windows::core::Result<bool> {
    match command {
        MediaCommand::Refresh | MediaCommand::Shutdown => {
            return Ok(true);
        }

        _ => {}
    }

    let session = manager.GetCurrentSession()?;

    match command {
        MediaCommand::PlayPause => session.TryTogglePlayPauseAsync()?.get(),

        MediaCommand::Next => session.TrySkipNextAsync()?.get(),

        MediaCommand::Previous => session.TrySkipPreviousAsync()?.get(),

        MediaCommand::Seek(position) => session.TryChangePlaybackPositionAsync(position)?.get(),

        MediaCommand::Refresh | MediaCommand::Shutdown => Ok(true),
    }
}

// =====================================================
// EVENT COALESCING
// =====================================================

fn request_refresh(sender: &Sender<MediaCommand>, pending: &AtomicBool) {
    // Only queue one pending refresh notification.
    if !pending.swap(true, Ordering::AcqRel) {
        if sender.send(MediaCommand::Refresh).is_err() {
            pending.store(false, Ordering::Release);
        }
    }
}

// =====================================================
// SESSION EVENT SUBSCRIPTIONS
// =====================================================

#[derive(Default)]
struct SessionSubscriptions {
    session: Option<GlobalSystemMediaTransportControlsSession>,

    media_token: Option<i64>,
    playback_token: Option<i64>,
    timeline_token: Option<i64>,
}

impl SessionSubscriptions {
    fn clear(&mut self) {
        if let Some(session) = self.session.take() {
            if let Some(token) = self.media_token.take() {
                let _ = session.RemoveMediaPropertiesChanged(token);
            }

            if let Some(token) = self.playback_token.take() {
                let _ = session.RemovePlaybackInfoChanged(token);
            }

            if let Some(token) = self.timeline_token.take() {
                let _ = session.RemoveTimelinePropertiesChanged(token);
            }
        }
    }

    fn bind(
        &mut self,
        session: GlobalSystemMediaTransportControlsSession,
        sender: &Sender<MediaCommand>,
        pending: &Arc<AtomicBool>,
        artwork_dirty: &Arc<AtomicBool>,
    ) {
        // Avoid registering duplicate event handlers.
        if self.session.as_ref() == Some(&session) {
            return;
        }

        // Remove events from the previous session.
        self.clear();

        // Force an artwork refresh for a new session.
        artwork_dirty.store(true, Ordering::Release);

        // ---------------------------------------------
        // Song title, artist and artwork changes
        // ---------------------------------------------

        let tx = sender.clone();
        let flag = Arc::clone(pending);
        let dirty = Arc::clone(artwork_dirty);

        self.media_token = session
            .MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                // Invalidate cached artwork whenever
                // Windows reports a metadata change.
                dirty.store(true, Ordering::Release);

                request_refresh(&tx, &flag);

                Ok(())
            }))
            .ok();

        // ---------------------------------------------
        // Play and pause changes
        // ---------------------------------------------

        let tx = sender.clone();
        let flag = Arc::clone(pending);

        self.playback_token = session
            .PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                request_refresh(&tx, &flag);

                Ok(())
            }))
            .ok();

        // ---------------------------------------------
        // Playback position and duration changes
        // ---------------------------------------------

        let tx = sender.clone();
        let flag = Arc::clone(pending);

        self.timeline_token = session
            .TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                request_refresh(&tx, &flag);

                Ok(())
            }))
            .ok();

        self.session = Some(session);
    }
}

impl Drop for SessionSubscriptions {
    fn drop(&mut self) {
        self.clear();
    }
}

// =====================================================
// BACKGROUND MEDIA SERVICE
// =====================================================

pub fn start_media_service(window_handle: isize) {
    let (sender, receiver) = mpsc::channel();

    if COMMAND_SENDER.set(sender.clone()).is_err() {
        return;
    }

    thread::spawn(move || {
        // Initialize Windows Runtime on this thread.
        let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };

        if let Err(error) = initialized {
            eprintln!("Media initialization failed: {}", error);

            return;
        }

        let result = (|| -> windows::core::Result<()> {
            let manager =
                GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;

            let refresh_pending = Arc::new(AtomicBool::new(false));

            let artwork_dirty = Arc::new(AtomicBool::new(true));

            let mut last_artwork_check: Option<Instant> = None;

            // -----------------------------------------
            // Current media session changed
            // -----------------------------------------

            let tx = sender.clone();
            let flag = Arc::clone(&refresh_pending);

            let manager_token = manager
                .CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
                    request_refresh(&tx, &flag);

                    Ok(())
                }))
                .ok();

            let mut subscriptions = SessionSubscriptions::default();

            let mut consecutive_errors: u32 = 0;

            // -----------------------------------------
            // Main media worker loop
            // -----------------------------------------

            loop {
                match manager.GetCurrentSession() {
                    Ok(session) => {
                        subscriptions.bind(
                            session.clone(),
                            &sender,
                            &refresh_pending,
                            &artwork_dirty,
                        );

                        match read_media(&session, &artwork_dirty, &mut last_artwork_check) {
                            Ok(info) => {
                                consecutive_errors = 0;

                                publish_media(info, window_handle);
                            }

                            Err(_) => {
                                consecutive_errors = consecutive_errors.saturating_add(1);

                                // Preserve the last valid
                                // information during brief
                                // Windows API failures.
                                if consecutive_errors >= MAX_CONSECUTIVE_ERRORS {
                                    publish_media(None, window_handle);
                                }
                            }
                        }
                    }

                    Err(_) => {
                        subscriptions.clear();

                        last_artwork_check = None;

                        artwork_dirty.store(true, Ordering::Release);

                        consecutive_errors = 0;

                        publish_media(None, window_handle);
                    }
                }

                // Wait for a media event, playback
                // command or fallback timeout.
                match receiver.recv_timeout(FALLBACK_INTERVAL) {
                    Ok(MediaCommand::Shutdown) => {
                        break;
                    }

                    Ok(MediaCommand::Refresh) => {
                        refresh_pending.store(false, Ordering::Release);
                    }

                    Ok(command) => match execute_command(&manager, command) {
                        Ok(true) => {}

                        Ok(false) => {
                            eprintln!("Media command rejected.");
                        }

                        Err(error) => {
                            eprintln!("Media command failed: {}", error);
                        }
                    },

                    Err(RecvTimeoutError::Timeout) => {}

                    Err(RecvTimeoutError::Disconnected) => {
                        break;
                    }
                }
            }

            // -----------------------------------------
            // Clean up registered Windows events
            // -----------------------------------------

            subscriptions.clear();

            if let Some(token) = manager_token {
                let _ = manager.RemoveCurrentSessionChanged(token);
            }

            Ok(())
        })();

        if let Err(error) = result {
            eprintln!("Media service failed: {}", error);
        }

        publish_media(None, window_handle);

        unsafe {
            RoUninitialize();
        }
    });
}
