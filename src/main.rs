#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod artwork;
mod audio;
mod fullscreen;
mod gpu;
mod hardware;
mod media;
mod pomodoro;
mod render_buffer;
mod renderer;
mod shortcuts;
mod single_instance;
mod theme;
use media::{MediaCommand, WM_MEDIA_UPDATE};
use std::cell::RefCell;
use std::mem::zeroed;
use std::ptr::null_mut;
use std::time::Instant;

use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::*, UI::Input::KeyboardAndMouse::*,
    UI::WindowsAndMessaging::*,
};

const COLLAPSED_WIDTH: i32 = 220;
const COLLAPSED_HEIGHT: i32 = 44;

const EXPANDED_WIDTH: i32 = 360;
const EXPANDED_HEIGHT: i32 = 250;
const DASHBOARD_HEIGHT: i32 = 300;

const TOP_OFFSET: i32 = 12;

const WM_MOUSELEAVE: u32 = 0x02A3;

const TIMER_ID: usize = 1;
const SYSTEM_TIMER_ID: usize = 2;
const WAVE_TIMER_ID: usize = 3;
const CLICKTHROUGH_TIMER_ID: usize = 8;
const CLICKTHROUGH_INTERVAL: u32 = 30;
const CLICKTHROUGH_IDLE_INTERVAL: u32 = 200;
const CLICKTHROUGH_MARGIN: i32 = 100;
const FULLSCREEN_TIMER_ID: usize = 7;
const FULLSCREEN_INTERVAL: u32 = 500;
const FOCUS_TIMER_ID: usize = 6;
const FOCUS_INTERVAL: u32 = 1000;
const HARDWARE_TIMER_ID: usize = 5;
const HARDWARE_INTERVAL: u32 = 1000;
const AUDIO_TIMER_ID: usize = 4;
const AUDIO_INTERVAL: u32 = 500;
const WAVE_INTERVAL: u32 = 33;
const SYSTEM_UPDATE_INTERVAL: u32 = 15000;
const FRAME_INTERVAL: u32 = 16;
const ANIMATION_DURATION: f32 = 0.28;

struct IslandState {
    width: f32,
    height: f32,

    start_width: f32,
    start_height: f32,

    target_width: f32,
    target_height: f32,

    animation_start: Instant,

    animating: bool,
    hovered: bool,
}

impl IslandState {
    fn new() -> Self {
        Self {
            width: COLLAPSED_WIDTH as f32,
            height: COLLAPSED_HEIGHT as f32,

            start_width: COLLAPSED_WIDTH as f32,
            start_height: COLLAPSED_HEIGHT as f32,

            target_width: COLLAPSED_WIDTH as f32,
            target_height: COLLAPSED_HEIGHT as f32,

            animation_start: Instant::now(),

            animating: false,
            hovered: false,
        }
    }
}

thread_local! {
    static STATE: RefCell<IslandState> =
        RefCell::new(IslandState::new());

    static WAVE_START: Instant = Instant::now();

    static CLICKTHROUGH_CURRENT_INTERVAL:
        std::cell::Cell<u32> =
        const {
            std::cell::Cell::new(CLICKTHROUGH_INTERVAL)
        };

    static RENDER_BUFFER:
        RefCell<Option<render_buffer::RenderBuffer>> =
        const { RefCell::new(None) };

    static CLICKTHROUGH_ACTIVE: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };

    static FULLSCREEN_HIDDEN: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };

    static FOCUS_CONTROLLER: RefCell<pomodoro::Pomodoro> =
        RefCell::new(pomodoro::Pomodoro::new());

    static FOCUS_PANEL: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };

    static FOCUS_TIMER_RUNNING: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };

    static HARDWARE_RUNNING: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };

    static VOLUME_DRAGGING: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };

    static WAVE_RUNNING: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

// Compose directly into a top-down 32-bit DIB, then publish premultiplied BGRA.
unsafe fn present(hwnd: HWND, width: i32, height: i32) {
    if fullscreen_hidden() {
        return;
    }

    if width <= 0 || height <= 0 {
        return;
    }

    RENDER_BUFFER.with(|storage| {
        // Take ownership temporarily so synchronous
        // Win32 messages cannot cause a RefCell panic.
        let mut cached = {
            let Ok(mut slot) = storage.try_borrow_mut() else {
                return;
            };

            slot.take()
        };

        let needs_new = cached
            .as_ref()
            .map(|buffer| !buffer.matches(width, height))
            .unwrap_or(true);

        if needs_new {
            // Release the old bitmap before allocating
            // its replacement.
            drop(cached.take());

            cached = render_buffer::RenderBuffer::new(width, height);
        }

        let Some(mut buffer) = cached else {
            return;
        };

        unsafe {
            let dc = buffer.dc();

            // Draw the current island interface.
            renderer::render_island(dc, width, height);

            // Apply per-pixel rounded-corner alpha.
            buffer.apply_alpha();

            let dst = POINT {
                x: (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
                y: TOP_OFFSET,
            };

            let src = POINT { x: 0, y: 0 };

            let size = SIZE {
                cx: width,
                cy: height,
            };

            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,

                // Preserve Alt transparency.
                SourceConstantAlpha: if clickthrough_active() { 38 } else { 255 },

                AlphaFormat: AC_SRC_ALPHA as u8,
            };

            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &dst,
                &size,
                dc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                eprintln!("Layered window update failed: {}", GetLastError(),);
            }
        }

        // Retain the reusable surface for the next frame.
        if let Ok(mut slot) = storage.try_borrow_mut() {
            if !fullscreen_hidden() && slot.is_none() {
                *slot = Some(buffer);
            }
        }
    });
}
unsafe fn redraw_island(hwnd: HWND) {
    let (w, h) = STATE.with(|s| {
        let s = s.borrow();
        (s.width.round() as i32, s.height.round() as i32)
    });
    unsafe {
        present(hwnd, w, h);
    }
}

unsafe fn resize_island(hwnd: HWND, width: i32, height: i32) {
    unsafe {
        present(hwnd, width, height);
    }
}

unsafe fn animate_to(hwnd: HWND, width: i32, height: i32) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();

        state.start_width = state.width;
        state.start_height = state.height;

        state.target_width = width as f32;
        state.target_height = height as f32;

        state.animation_start = Instant::now();
        state.animating = true;
    });

    unsafe {
        if SetTimer(hwnd, TIMER_ID, FRAME_INTERVAL, None) == 0 {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                state.width = width as f32;
                state.height = height as f32;
                state.animating = false;
            });

            resize_island(hwnd, width, height);
        }
    }
}

unsafe fn update_animation(hwnd: HWND) {
    let frame = STATE.with(|state| {
        let mut state = state.borrow_mut();

        if !state.animating {
            return None;
        }

        let elapsed = state.animation_start.elapsed().as_secs_f32();

        let progress = (elapsed / ANIMATION_DURATION).clamp(0.0, 1.0);

        let eased = ease_out_cubic(progress);

        state.width = state.start_width + (state.target_width - state.start_width) * eased;

        state.height = state.start_height + (state.target_height - state.start_height) * eased;

        let finished = progress >= 1.0;

        if finished {
            state.width = state.target_width;
            state.height = state.target_height;
            state.animating = false;
        }

        Some((
            state.width.round() as i32,
            state.height.round() as i32,
            finished,
        ))
    });

    if let Some((width, height, finished)) = frame {
        unsafe {
            resize_island(hwnd, width, height);

            if finished {
                KillTimer(hwnd, TIMER_ID);
            }
        }
    }
}

unsafe fn track_mouse_leave(hwnd: HWND) -> bool {
    unsafe {
        let mut tracking = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };

        TrackMouseEvent(&mut tracking) != 0
    }
}

unsafe fn update_wave_timer(hwnd: HWND) {
    if clickthrough_active() {
        unsafe {
            KillTimer(hwnd, WAVE_TIMER_ID);
        }

        WAVE_RUNNING.with(|running| {
            running.set(false);
        });

        return;
    }
    if fullscreen_hidden() {
        unsafe {
            KillTimer(hwnd, WAVE_TIMER_ID);
        }

        WAVE_RUNNING.with(|running| {
            running.set(false);
        });

        return;
    }
    let should_run = !focus_active()
        && media::get_media().map(|info| info.playing).unwrap_or(false)
        && STATE.with(|state| {
            let state = state.borrow();

            !state.hovered && !state.animating
        });

    WAVE_RUNNING.with(|running| unsafe {
        if should_run && !running.get() {
            let timer = SetTimer(hwnd, WAVE_TIMER_ID, WAVE_INTERVAL, None);

            running.set(timer != 0);
        } else if !should_run && running.get() {
            KillTimer(hwnd, WAVE_TIMER_ID);

            running.set(false);
        }
    });
}

unsafe fn start_audio_updates(hwnd: HWND) {
    audio::refresh_cached_state();

    unsafe {
        SetTimer(hwnd, AUDIO_TIMER_ID, AUDIO_INTERVAL, None);
    }
}

unsafe fn stop_audio_updates(hwnd: HWND) {
    VOLUME_DRAGGING.with(|dragging| dragging.set(false));

    unsafe {
        KillTimer(hwnd, AUDIO_TIMER_ID);

        if GetCapture() == hwnd {
            ReleaseCapture();
        }
    }
}

unsafe fn update_volume_from_mouse(hwnd: HWND, x: i32, width: i32) {
    let left = 54;
    let right = width - 76;

    if right <= left {
        return;
    }

    let fraction = ((x - left) as f32 / (right - left) as f32).clamp(0.0, 1.0);

    let volume = (fraction * 100.0).round() as u8;

    match audio::set_slider_volume(volume) {
        Ok(()) => unsafe {
            redraw_island(hwnd);
        },

        Err(error) => {
            eprintln!("Volume change failed: {}", error);
        }
    }
}

unsafe fn stop_hardware_updates(hwnd: HWND) {
    let was_running = HARDWARE_RUNNING.with(|running| running.replace(false));

    if was_running {
        unsafe {
            KillTimer(hwnd, HARDWARE_TIMER_ID);
        }

        hardware::stop_monitor();
    }
}

unsafe fn update_hardware_timer(hwnd: HWND) {
    if fullscreen_hidden() {
        unsafe {
            stop_hardware_updates(hwnd);
        }

        return;
    }
    let expanded = STATE.with(|state| state.borrow().hovered);

    let should_run = expanded && !focus_panel_open() && media::get_media().is_none();

    let running = HARDWARE_RUNNING.with(|r| r.get());

    if should_run && !running {
        hardware::reset_monitor();
        hardware::refresh_hardware();

        let timer = unsafe { SetTimer(hwnd, HARDWARE_TIMER_ID, HARDWARE_INTERVAL, None) };

        if timer != 0 {
            HARDWARE_RUNNING.with(|r| r.set(true));
        } else {
            hardware::stop_monitor();
        }
    } else if !should_run && running {
        unsafe {
            stop_hardware_updates(hwnd);
        }
    }
}

fn expanded_height() -> i32 {
    if focus_panel_open() {
        return DASHBOARD_HEIGHT;
    }
    if media::get_media().is_some() {
        EXPANDED_HEIGHT
    } else {
        DASHBOARD_HEIGHT
    }
}

unsafe fn update_expanded_layout(hwnd: HWND) {
    let target = expanded_height();

    let needs_resize = STATE.with(|state| {
        let state = state.borrow();

        state.hovered && state.target_height.round() as i32 != target
    });

    if needs_resize {
        VOLUME_DRAGGING.with(|d| d.set(false));

        unsafe {
            if GetCapture() == hwnd {
                ReleaseCapture();
            }

            animate_to(hwnd, EXPANDED_WIDTH, target);
        }
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBeep(utype: u32) -> i32;
}

pub(crate) fn focus_state() -> pomodoro::TimerState {
    FOCUS_CONTROLLER.with(|controller| controller.borrow().state(Instant::now()))
}

pub(crate) fn focus_panel_open() -> bool {
    FOCUS_PANEL.with(|panel| panel.get())
}

pub(crate) fn focus_active() -> bool {
    matches!(
        focus_state().status,
        pomodoro::TimerStatus::Running | pomodoro::TimerStatus::Paused
    )
}

fn play_focus_sound(event: pomodoro::TimerEvent) {
    if event != pomodoro::TimerEvent::None {
        unsafe {
            MessageBeep(0x00000040);
        }
    }
}

unsafe fn update_focus_timer(hwnd: HWND) {
    let should_run = focus_state().status == pomodoro::TimerStatus::Running;

    FOCUS_TIMER_RUNNING.with(|running| unsafe {
        if should_run && !running.get() {
            let timer = SetTimer(hwnd, FOCUS_TIMER_ID, FOCUS_INTERVAL, None);

            running.set(timer != 0);
        } else if !should_run && running.get() {
            KillTimer(hwnd, FOCUS_TIMER_ID);
            running.set(false);
        }
    });
}

unsafe fn refresh_focus(hwnd: HWND) {
    let event = FOCUS_CONTROLLER.with(|controller| controller.borrow_mut().update(Instant::now()));

    play_focus_sound(event);

    unsafe {
        update_focus_timer(hwnd);
        update_wave_timer(hwnd);
        redraw_island(hwnd);
    }
}

unsafe fn open_focus_panel(hwnd: HWND) {
    FOCUS_PANEL.with(|panel| panel.set(true));

    unsafe {
        stop_audio_updates(hwnd);
        update_hardware_timer(hwnd);
        update_expanded_layout(hwnd);
        redraw_island(hwnd);
    }
}

unsafe fn close_focus_panel(hwnd: HWND) {
    FOCUS_PANEL.with(|panel| panel.set(false));

    unsafe {
        start_audio_updates(hwnd);
        update_hardware_timer(hwnd);
        update_expanded_layout(hwnd);
        redraw_island(hwnd);
    }
}

unsafe fn handle_focus_click(hwnd: HWND, x: i32, y: i32) -> bool {
    use pomodoro::Preset;

    if !focus_panel_open() {
        return false;
    }

    // Back button.
    if (16..56).contains(&x) && (10..46).contains(&y) {
        unsafe {
            close_focus_panel(hwnd);
        }

        return true;
    }

    // Timer presets.
    if (48..80).contains(&y) {
        let preset = if (20..120).contains(&x) {
            Some(Preset::Standard)
        } else if (130..230).contains(&x) {
            Some(Preset::DeepFocus)
        } else if (240..340).contains(&x) {
            Some(Preset::Break)
        } else {
            None
        };

        if let Some(preset) = preset {
            FOCUS_CONTROLLER.with(|controller| {
                controller.borrow_mut().select(preset);
            });
        }
    }

    // Reset button.
    if (118..160).contains(&x) && (216..258).contains(&y) {
        FOCUS_CONTROLLER.with(|controller| {
            controller.borrow_mut().reset();
        });
    }

    // Start / pause / resume button.
    if (190..242).contains(&x) && (211..263).contains(&y) {
        let event =
            FOCUS_CONTROLLER.with(|controller| controller.borrow_mut().toggle(Instant::now()));

        play_focus_sound(event);
    }

    unsafe {
        update_focus_timer(hwnd);
        update_wave_timer(hwnd);
        redraw_island(hwnd);
    }

    true
}

fn fullscreen_hidden() -> bool {
    FULLSCREEN_HIDDEN.with(|hidden| hidden.get())
}

unsafe fn hide_for_fullscreen(hwnd: HWND) {
    if fullscreen_hidden() {
        return;
    }

    FULLSCREEN_HIDDEN.with(|hidden| {
        hidden.set(true);
    });

    unsafe {
        // Stop unnecessary visual updates.
        KillTimer(hwnd, TIMER_ID);
        KillTimer(hwnd, SYSTEM_TIMER_ID);
        KillTimer(hwnd, WAVE_TIMER_ID);

        WAVE_RUNNING.with(|running| {
            running.set(false);
        });

        // Suspend hardware and audio polling.
        stop_hardware_updates(hwnd);
        stop_audio_updates(hwnd);

        // Reset mouse tracking and animations.
        STATE.with(|state| {
            *state.borrow_mut() = IslandState::new();
        });

        FOCUS_PANEL.with(|panel| {
            panel.set(false);
        });

        // Preserve Pomodoro and media services.
        ShowWindow(hwnd, SW_HIDE);

        RENDER_BUFFER.with(|storage| {
            if let Ok(mut buffer) = storage.try_borrow_mut() {
                buffer.take();
            }
        });
    }
}

unsafe fn restore_after_fullscreen(hwnd: HWND) {
    if !fullscreen_hidden() {
        return;
    }

    STATE.with(|state| {
        *state.borrow_mut() = IslandState::new();
    });

    FOCUS_PANEL.with(|panel| {
        panel.set(false);
    });

    FULLSCREEN_HIDDEN.with(|hidden| {
        hidden.set(false);
    });

    unsafe {
        // Restore the collapsed window.
        resize_island(hwnd, COLLAPSED_WIDTH, COLLAPSED_HEIGHT);

        // Show without stealing keyboard focus.
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        SetTimer(hwnd, SYSTEM_TIMER_ID, SYSTEM_UPDATE_INTERVAL, None);

        update_wave_timer(hwnd);
    }
}

unsafe fn update_fullscreen_visibility(hwnd: HWND) {
    let detected = fullscreen::is_fullscreen(hwnd);
    let hidden = fullscreen_hidden();

    unsafe {
        if detected && !hidden {
            hide_for_fullscreen(hwnd);
        } else if !detected && hidden {
            restore_after_fullscreen(hwnd);
        }
    }
}

fn clickthrough_active() -> bool {
    CLICKTHROUGH_ACTIVE.with(|state| state.get())
}

unsafe fn set_clickthrough(hwnd: HWND, enabled: bool) {
    if clickthrough_active() == enabled {
        return;
    }

    unsafe {
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;

        let updated_style = if enabled {
            style | WS_EX_TRANSPARENT
        } else {
            style & !WS_EX_TRANSPARENT
        };

        SetLastError(0);

        let previous = SetWindowLongW(hwnd, GWL_EXSTYLE, updated_style as i32);

        if previous == 0 && GetLastError() != 0 {
            eprintln!("Failed to change click-through style.");
            return;
        }

        CLICKTHROUGH_ACTIVE.with(|state| {
            state.set(enabled);
        });

        if enabled {
            // Cancel active volume dragging.
            VOLUME_DRAGGING.with(|dragging| {
                dragging.set(false);
            });

            if GetCapture() == hwnd {
                ReleaseCapture();
            }

            // Cancel mouse-leave tracking.
            let mut tracking = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_CANCEL | TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };

            TrackMouseEvent(&mut tracking);

            // Stop dashboard polling.
            stop_hardware_updates(hwnd);
            stop_audio_updates(hwnd);

            FOCUS_PANEL.with(|panel| {
                panel.set(false);
            });

            // Immediately collapse the island.
            KillTimer(hwnd, TIMER_ID);

            STATE.with(|state| {
                *state.borrow_mut() = IslandState::new();
            });

            if !fullscreen_hidden() {
                resize_island(hwnd, COLLAPSED_WIDTH, COLLAPSED_HEIGHT);
            }
        }

        // Apply the extended window style without
        // moving or activating the island.
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );

        update_wave_timer(hwnd);
        redraw_island(hwnd);
    }
}

unsafe fn cursor_near_island(hwnd: HWND) -> bool {
    unsafe {
        let mut cursor: POINT = zeroed();
        let mut rect: RECT = zeroed();

        if GetCursorPos(&mut cursor) == 0 {
            return true;
        }

        if GetWindowRect(hwnd, &mut rect) == 0 {
            return true;
        }

        let margin = CLICKTHROUGH_MARGIN;

        cursor.x >= rect.left - margin
            && cursor.x <= rect.right + margin
            && cursor.y >= rect.top - margin
            && cursor.y <= rect.bottom + margin
    }
}

unsafe fn update_clickthrough_interval(hwnd: HWND) {
    let interval = if clickthrough_active() {
        CLICKTHROUGH_INTERVAL
    } else if fullscreen_hidden() {
        CLICKTHROUGH_IDLE_INTERVAL
    } else if unsafe { cursor_near_island(hwnd) } {
        CLICKTHROUGH_INTERVAL
    } else {
        CLICKTHROUGH_IDLE_INTERVAL
    };

    CLICKTHROUGH_CURRENT_INTERVAL.with(|current| {
        if current.get() != interval {
            unsafe {
                let timer = SetTimer(hwnd, CLICKTHROUGH_TIMER_ID, interval, None);

                if timer != 0 {
                    current.set(interval);
                }
            }
        }
    });
}

unsafe fn update_clickthrough(hwnd: HWND) {
    let alt_held = unsafe { GetAsyncKeyState(VK_MENU as i32) < 0 };

    if alt_held != clickthrough_active() {
        unsafe {
            set_clickthrough(hwnd, alt_held);
        }
    }

    unsafe {
        update_clickthrough_interval(hwnd);
    }
}
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_MEDIA_UPDATE => {
                update_expanded_layout(hwnd);
                update_hardware_timer(hwnd);
                update_wave_timer(hwnd);

                redraw_island(hwnd);

                0
            }
            WM_MOUSEMOVE => {
                update_clickthrough(hwnd);
                if clickthrough_active() {
                    return 0;
                }
                if fullscreen_hidden() {
                    return 0;
                }
                if VOLUME_DRAGGING.with(|d| d.get()) {
                    if wparam & 1 != 0 {
                        let mut rect: RECT = zeroed();
                        GetClientRect(hwnd, &mut rect);

                        let width = rect.right - rect.left;
                        let x = (lparam as u16) as i16 as i32;

                        update_volume_from_mouse(hwnd, x, width);

                        return 0;
                    }

                    VOLUME_DRAGGING.with(|d| d.set(false));

                    if GetCapture() == hwnd {
                        ReleaseCapture();
                    }
                }
                let entered = STATE.with(|state| !state.borrow().hovered);

                if entered && track_mouse_leave(hwnd) {
                    STATE.with(|state| {
                        state.borrow_mut().hovered = true;
                    });

                    start_audio_updates(hwnd);
                    update_hardware_timer(hwnd);
                    if focus_active() {
                        FOCUS_PANEL.with(|panel| panel.set(true));
                        stop_audio_updates(hwnd);
                        update_hardware_timer(hwnd);
                    }

                    animate_to(hwnd, EXPANDED_WIDTH, expanded_height());
                    update_wave_timer(hwnd);
                }

                0
            }

            WM_MOUSELEAVE => {
                if clickthrough_active() {
                    return 0;
                }
                if fullscreen_hidden() {
                    return 0;
                }
                FOCUS_PANEL.with(|panel| panel.set(false));
                stop_hardware_updates(hwnd);
                STATE.with(|state| {
                    state.borrow_mut().hovered = false;
                });

                stop_audio_updates(hwnd);
                animate_to(hwnd, COLLAPSED_WIDTH, COLLAPSED_HEIGHT);
                update_wave_timer(hwnd);

                0
            }

            WM_TIMER => {
                if wparam == CLICKTHROUGH_TIMER_ID {
                    update_clickthrough(hwnd);
                } else if wparam == FULLSCREEN_TIMER_ID {
                    update_fullscreen_visibility(hwnd);
                } else if wparam == TIMER_ID {
                    update_animation(hwnd);
                    update_wave_timer(hwnd);
                } else if wparam == FOCUS_TIMER_ID {
                    refresh_focus(hwnd);
                } else if wparam == HARDWARE_TIMER_ID {
                    update_hardware_timer(hwnd);

                    if HARDWARE_RUNNING.with(|r| r.get()) {
                        if hardware::refresh_hardware() {
                            redraw_island(hwnd);
                        }
                    }
                } else if wparam == SYSTEM_TIMER_ID {
                    redraw_island(hwnd);
                } else if wparam == AUDIO_TIMER_ID {
                    let hovered = STATE.with(|s| s.borrow().hovered);

                    if hovered {
                        if audio::refresh_cached_state() {
                            redraw_island(hwnd);
                        }
                    }
                } else if wparam == WAVE_TIMER_ID {
                    if WAVE_RUNNING.with(|r| r.get()) {
                        redraw_island(hwnd);
                    }
                }

                0
            }

            WM_LBUTTONDOWN => {
                if clickthrough_active() {
                    return 0;
                }
                if fullscreen_hidden() {
                    return 0;
                }
                if focus_panel_open() {
                    let settled = STATE.with(|state| {
                        let state = state.borrow();
                        state.hovered && !state.animating
                    });

                    if settled {
                        let x = (lparam as u16) as i16 as i32;
                        let y = ((lparam >> 16) as u16) as i16 as i32;

                        handle_focus_click(hwnd, x, y);
                    }

                    return 0;
                }
                if media::get_media().is_none() {
                    let mut rect: RECT = zeroed();

                    GetClientRect(hwnd, &mut rect);

                    let width = rect.right - rect.left;
                    let height = rect.bottom - rect.top;

                    let x = (lparam as u16) as i16 as i32;
                    let y = ((lparam >> 16) as u16) as i16 as i32;

                    let settled = STATE.with(|state| {
                        let state = state.borrow();

                        state.hovered && !state.animating
                    });

                    if settled && height >= 290 {
                        if let Some(shortcut) = shortcuts::hit_test(x, y, width) {
                            if shortcut == shortcuts::Shortcut::Pomodoro {
                                open_focus_panel(hwnd);
                            } else if let Err(error) = shortcuts::launch(shortcut) {
                                eprintln!("Shortcut launch failed: {}", error);
                            }

                            return 0;
                        }
                    }
                }
                let mut audio_rect: RECT = zeroed();
                GetClientRect(hwnd, &mut audio_rect);

                let audio_width = audio_rect.right - audio_rect.left;
                let audio_height = audio_rect.bottom - audio_rect.top;

                let mouse_x = (lparam as u16) as i16 as i32;
                let volume_offset = if media::get_media().is_none() { 50 } else { 0 };

                let mouse_y = ((lparam >> 16) as u16) as i16 as i32 - volume_offset;

                if audio_height >= 235 + volume_offset && (198..238).contains(&mouse_y) {
                    // Speaker button: mute/unmute.
                    if (16..48).contains(&mouse_x) {
                        if let Err(error) = audio::toggle_cached_mute() {
                            eprintln!("Mute failed: {}", error);
                        }

                        redraw_island(hwnd);

                        return 0;
                    }

                    // Volume slider: click or drag.
                    if (48..=audio_width - 70).contains(&mouse_x) {
                        VOLUME_DRAGGING.with(|d| d.set(true));

                        SetCapture(hwnd);

                        update_volume_from_mouse(hwnd, mouse_x, audio_width);

                        return 0;
                    }
                }
                if let Some(info) = media::get_media() {
                    let mut rect: RECT = zeroed();

                    GetClientRect(hwnd, &mut rect);

                    let width = rect.right - rect.left;
                    let height = rect.bottom - rect.top;

                    let x = (lparam as u16) as i16 as i32;

                    let y = ((lparam >> 16) as u16) as i16 as i32;

                    let center = width / 2;

                    if height >= 180 {
                        // Progress bar seeking
                        if info.can_seek && (88..110).contains(&y) && (20..=width - 20).contains(&x)
                        {
                            let bar_width = width - 40;

                            let fraction = ((x - 20) as f64 / bar_width as f64).clamp(0.0, 1.0);

                            let target_position =
                                info.start_position + (info.duration as f64 * fraction) as i64;

                            media::send_command(MediaCommand::Seek(target_position));
                        }
                        // Playback controls
                        else if (137..179).contains(&y) {
                            if (center - 90..center - 42).contains(&x) {
                                media::send_command(MediaCommand::Previous);
                            } else if (center - 24..center + 24).contains(&x) {
                                media::send_command(MediaCommand::PlayPause);
                            } else if (center + 42..center + 90).contains(&x) {
                                media::send_command(MediaCommand::Next);
                            }
                        }
                    }
                }

                0
            }

            WM_LBUTTONUP => {
                if VOLUME_DRAGGING.with(|d| d.replace(false)) {
                    if GetCapture() == hwnd {
                        ReleaseCapture();
                    }
                }

                0
            }

            WM_CAPTURECHANGED => {
                VOLUME_DRAGGING.with(|d| d.set(false));

                0
            }

            WM_CANCELMODE => {
                VOLUME_DRAGGING.with(|d| d.set(false));

                if GetCapture() == hwnd {
                    ReleaseCapture();
                }

                0
            }

            WM_RBUTTONDOWN => {
                if clickthrough_active() {
                    return 0;
                }
                DestroyWindow(hwnd);
                0
            }

            WM_ERASEBKGND => 1,

            // The layered window retains its last composed frame.
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = zeroed();
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
                0
            }

            WM_DESTROY => {
                RENDER_BUFFER.with(|storage| {
                    if let Ok(mut buffer) = storage.try_borrow_mut() {
                        buffer.take();
                    }
                });
                KillTimer(hwnd, CLICKTHROUGH_TIMER_ID);
                KillTimer(hwnd, FULLSCREEN_TIMER_ID);
                KillTimer(hwnd, FOCUS_TIMER_ID);

                FOCUS_TIMER_RUNNING.with(|running| {
                    running.set(false);
                });
                stop_hardware_updates(hwnd);
                stop_audio_updates(hwnd);
                media::send_command(MediaCommand::Shutdown);

                KillTimer(hwnd, TIMER_ID);
                KillTimer(hwnd, SYSTEM_TIMER_ID);
                KillTimer(hwnd, WAVE_TIMER_ID);

                PostQuitMessage(0);

                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

fn main() {
    // Prevent multiple application instances.
    let Some(_instance) = single_instance::SingleInstance::acquire() else {
        return;
    };

    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());

        let class_name = wide("DynamicIslandWindow");
        let window_name = wide("Dynamic Island");

        let mut wc: WNDCLASSW = zeroed();

        wc.style = CS_HREDRAW | CS_VREDRAW;
        wc.lpfnWndProc = Some(window_proc);
        wc.hInstance = instance;
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hbrBackground = GetStockObject(BLACK_BRUSH);
        wc.lpszClassName = class_name.as_ptr();

        if RegisterClassW(&wc) == 0 {
            eprintln!("Failed to register window class.");
            return;
        }

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
            class_name.as_ptr(),
            window_name.as_ptr(),
            WS_POPUP,
            0,
            0,
            COLLAPSED_WIDTH,
            COLLAPSED_HEIGHT,
            null_mut(),
            null_mut(),
            instance,
            std::ptr::null(),
        );

        if hwnd.is_null() {
            eprintln!("Failed to create window. Windows error: {}", GetLastError());
            return;
        }

        resize_island(hwnd, COLLAPSED_WIDTH, COLLAPSED_HEIGHT);

        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        UpdateWindow(hwnd);
        media::start_media_service(hwnd as isize);
        SetTimer(hwnd, SYSTEM_TIMER_ID, SYSTEM_UPDATE_INTERVAL, None);

        let fullscreen_timer = SetTimer(hwnd, FULLSCREEN_TIMER_ID, FULLSCREEN_INTERVAL, None);

        if fullscreen_timer == 0 {
            eprintln!("Failed to start fullscreen detection timer.");
        } else {
            update_fullscreen_visibility(hwnd);
        }

        let clickthrough_timer = SetTimer(hwnd, CLICKTHROUGH_TIMER_ID, CLICKTHROUGH_INTERVAL, None);

        if clickthrough_timer == 0 {
            eprintln!("Failed to start click-through timer.");
        }

        update_clickthrough(hwnd);

        let mut message: MSG = zeroed();

        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}
