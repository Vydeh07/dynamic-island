use crate::hardware;
use crate::pomodoro::{Preset, TimerStatus};
use crate::shortcuts::{self, Shortcut};
use crate::theme::rgb;
use crate::{artwork, audio, media, wide};
use std::mem::zeroed;
use std::ptr::null_mut;
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};

unsafe fn draw_rounded(hdc: HDC, x: i32, y: i32, w: i32, h: i32, diameter: i32, color: u32) {
    if w <= 0 || h <= 0 {
        return;
    }
    unsafe {
        let brush = CreateSolidBrush(color);
        if brush.is_null() {
            return;
        }
        let saved = SaveDC(hdc);
        if saved == 0 {
            DeleteObject(brush);
            return;
        }
        SelectObject(hdc, brush);
        SelectObject(hdc, GetStockObject(NULL_PEN));
        let d = diameter.min(w).min(h);
        RoundRect(hdc, x, y, x + w, y + h, d, d);
        RestoreDC(hdc, saved);
        DeleteObject(brush);
    }
}

fn accent_is_light(color: u32) -> bool {
    let r = (color & 255) as f32;
    let g = ((color >> 8) & 255) as f32;
    let b = ((color >> 16) & 255) as f32;
    0.299 * r + 0.587 * g + 0.114 * b >= 130.0
}

unsafe fn draw_control(hdc: HDC, cx: i32, cy: i32, kind: u8, color: u32) {
    unsafe {
        if kind == 1 {
            draw_rounded(hdc, cx - 6, cy - 8, 4, 16, 2, color);
            draw_rounded(hdc, cx + 2, cy - 8, 4, 16, 2, color);
            return;
        }
        let brush = CreateSolidBrush(color);
        if brush.is_null() {
            return;
        }
        let saved = SaveDC(hdc);
        if saved == 0 {
            DeleteObject(brush);
            return;
        }
        SelectObject(hdc, brush);
        SelectObject(hdc, GetStockObject(NULL_PEN));
        let points = if kind == 0 {
            [
                POINT {
                    x: cx + 7,
                    y: cy - 8,
                },
                POINT { x: cx - 6, y: cy },
                POINT {
                    x: cx + 7,
                    y: cy + 8,
                },
            ]
        } else {
            [
                POINT {
                    x: cx - 6,
                    y: cy - 8,
                },
                POINT { x: cx + 8, y: cy },
                POINT {
                    x: cx - 6,
                    y: cy + 8,
                },
            ]
        };
        Polygon(hdc, points.as_ptr(), points.len() as i32);
        RestoreDC(hdc, saved);
        DeleteObject(brush);
        if kind == 0 {
            draw_rectangle(hdc, cx - 9, cy - 8, 3, 16, color);
        }
        if kind == 3 {
            draw_rectangle(hdc, cx + 8, cy - 8, 3, 16, color);
        }
    }
}
fn get_clock() -> String {
    unsafe {
        let mut time: SYSTEMTIME = zeroed();

        GetLocalTime(&mut time);

        let hour = time.wHour;

        let period = if hour >= 12 { "PM" } else { "AM" };

        let display_hour = match hour % 12 {
            0 => 12,
            h => h,
        };

        format!("{}:{:02} {}", display_hour, time.wMinute, period)
    }
}

fn get_battery() -> String {
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = zeroed();

        if GetSystemPowerStatus(&mut status) == 0 {
            return String::from("Battery N/A");
        }

        if status.BatteryFlag == 255 {
            return String::from("Battery N/A");
        }

        if status.BatteryFlag & 128 != 0 {
            return String::from("AC Power");
        }

        if status.BatteryLifePercent > 100 {
            return String::from("Battery N/A");
        }

        let percentage = status.BatteryLifePercent;

        if status.BatteryFlag & 8 != 0 {
            format!("{}% Charging", percentage)
        } else if status.ACLineStatus == 1 {
            format!("{}% Plugged in", percentage)
        } else {
            format!("{}%", percentage)
        }
    }
}

fn battery_percentage() -> Option<u8> {
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = zeroed();

        if GetSystemPowerStatus(&mut status) == 0
            || status.BatteryLifePercent > 100
            || status.BatteryFlag == 255
            || status.BatteryFlag & 128 != 0
        {
            return None;
        }

        Some(status.BatteryLifePercent)
    }
}

fn get_date() -> String {
    unsafe {
        let mut time: SYSTEMTIME = zeroed();
        GetLocalTime(&mut time);

        let days = [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ];

        let months = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];

        format!(
            "{}, {} {}",
            days[time.wDayOfWeek as usize],
            months[(time.wMonth - 1) as usize],
            time.wDay
        )
    }
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    size: i32,
    color: u32,
    weight: i32,
    alignment: u32,
) {
    unsafe {
        let face = wide("Segoe UI");

        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            face.as_ptr(),
        );

        let old_font = if !font.is_null() {
            SelectObject(hdc, font)
        } else {
            null_mut()
        };

        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, color);

        let mut rect = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };

        let text = wide(text);

        DrawTextW(
            hdc,
            text.as_ptr(),
            (text.len() - 1) as i32,
            &mut rect,
            alignment | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );

        if !font.is_null() {
            SelectObject(hdc, old_font);
            DeleteObject(font);
        }
    }
}

unsafe fn draw_rectangle(hdc: HDC, x: i32, y: i32, width: i32, height: i32, color: u32) {
    unsafe {
        let brush = CreateSolidBrush(color);

        if brush.is_null() {
            return;
        }

        let rect = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };

        FillRect(hdc, &rect, brush);
        DeleteObject(brush);
    }
}

unsafe fn draw_battery_icon(hdc: HDC, x: i32, y: i32, percentage: u8, color: u32) {
    unsafe {
        draw_rectangle(hdc, x, y, 24, 12, color);

        draw_rectangle(hdc, x + 1, y + 1, 22, 10, rgb(8, 8, 9));

        draw_rectangle(hdc, x + 24, y + 4, 2, 4, color);

        let fill_width = (18.0 * percentage as f32 / 100.0) as i32;

        draw_rectangle(hdc, x + 3, y + 3, fill_width, 6, color);
    }
}
fn format_media_time(ticks: i64) -> String {
    let seconds = ticks.max(0) / 10_000_000;

    let minutes = seconds / 60;
    let remaining_seconds = seconds % 60;

    format!("{}:{:02}", minutes, remaining_seconds)
}
unsafe fn draw_artwork(hdc: HDC, art: &artwork::Artwork, x: i32, y: i32, size: i32) {
    unsafe {
        let mut bitmap: BITMAPINFO = zeroed();

        bitmap.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;

        bitmap.bmiHeader.biWidth = art.width as i32;

        bitmap.bmiHeader.biHeight = -(art.height as i32);

        bitmap.bmiHeader.biPlanes = 1;
        bitmap.bmiHeader.biBitCount = 32;
        bitmap.bmiHeader.biCompression = BI_RGB;

        let saved = SaveDC(hdc);
        if saved != 0 {
            let diameter = if size <= 30 { 8 } else { 12 };
            let region = CreateRoundRectRgn(x, y, x + size + 1, y + size + 1, diameter, diameter);
            if !region.is_null() {
                SelectClipRgn(hdc, region);
                DeleteObject(region);
            }
        }
        SetStretchBltMode(hdc, HALFTONE);

        StretchDIBits(
            hdc,
            x,
            y,
            size,
            size,
            0,
            0,
            art.width as i32,
            art.height as i32,
            art.pixels.as_ptr().cast(),
            &bitmap,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        if saved != 0 {
            RestoreDC(hdc, saved);
        }
    }
}

unsafe fn draw_media_progress(hdc: HDC, width: i32, info: &media::MediaInfo) {
    unsafe {
        let x = 20;
        let y = 96;
        let bar_width = width - 40;
        let bar_height = 5;

        let gray = rgb(145, 145, 150);
        let green = match &info.artwork {
            Some(art) => {
                let [r, g, b] = art.accent_color;
                rgb(r, g, b)
            }

            None => rgb(30, 215, 96),
        };

        // Progress bar background
        draw_rounded(hdc, x, y, bar_width, bar_height, 5, rgb(48, 48, 51));

        if info.duration > 0 {
            let progress = (info.position as f64 / info.duration as f64).clamp(0.0, 1.0);

            let fill_width = (bar_width as f64 * progress) as i32;

            draw_rounded(hdc, x, y, fill_width, bar_height, 5, green);

            // Current playback time
            draw_text(
                hdc,
                &format_media_time(info.position),
                x,
                105,
                80,
                18,
                11,
                gray,
                400,
                DT_LEFT,
            );

            // Total duration
            draw_text(
                hdc,
                &format_media_time(info.duration),
                width - 100,
                105,
                80,
                18,
                11,
                gray,
                400,
                DT_RIGHT,
            );
        } else {
            draw_text(
                hdc,
                "Timeline unavailable",
                x,
                105,
                bar_width,
                18,
                11,
                gray,
                400,
                DT_CENTER,
            );
        }
    }
}

unsafe fn draw_waveform(hdc: HDC, x: i32, center_y: i32, color: u32, playing: bool) {
    let time = super::WAVE_START.with(|start| start.elapsed().as_secs_f32());

    for index in 0..5 {
        let height = if playing {
            let phase = time * (5.0 + index as f32 * 0.7) + index as f32 * 1.4;

            let amplitude = (phase.sin() + 1.0) * 0.5;

            (5.0 + amplitude * 17.0) as i32
        } else {
            5
        };

        unsafe {
            draw_rounded(
                hdc,
                x + index * 5,
                center_y - height / 2,
                3,
                height,
                3,
                color,
            );
        }
    }
}

unsafe fn render_media(hdc: HDC, width: i32, height: i32, info: &media::MediaInfo) {
    unsafe {
        let white = rgb(245, 245, 247);
        let gray = rgb(145, 145, 150);
        let green = match &info.artwork {
            Some(art) => {
                let [r, g, b] = art.accent_color;
                rgb(r, g, b)
            }

            None => rgb(30, 215, 96),
        };

        let background = rgb(8, 8, 9);
        let card = rgb(22, 22, 25);

        draw_rectangle(hdc, 0, 0, width, height, background);

        if height < 120 {
            let center_y = height / 2;

            // Music icon background
            if let Some(art) = &info.artwork {
                draw_artwork(hdc, art, 14, center_y - 14, 28);
            } else {
                draw_rounded(hdc, 14, center_y - 14, 28, 28, 8, card);

                draw_text(
                    hdc,
                    "♫",
                    14,
                    center_y - 14,
                    28,
                    28,
                    19,
                    green,
                    600,
                    DT_CENTER,
                );
            }

            // Song title
            draw_text(
                hdc,
                &info.title,
                50,
                center_y - 15,
                width - 85,
                18,
                12,
                white,
                600,
                DT_LEFT | DT_END_ELLIPSIS,
            );

            // Artist
            draw_text(
                hdc,
                &info.artist,
                50,
                center_y + 2,
                width - 85,
                15,
                10,
                gray,
                400,
                DT_LEFT | DT_END_ELLIPSIS,
            );

            // Playback indicator
            // Animated playback indicator
            let indicator_color = if info.playing { green } else { gray };

            draw_waveform(hdc, width - 30, center_y, indicator_color, info.playing);
        } else {
            // Expanded music card
            if let Some(art) = &info.artwork {
                draw_artwork(hdc, art, 18, 18, 56);
            } else {
                draw_rounded(hdc, 18, 18, 56, 56, 12, card);

                draw_text(hdc, "♫", 18, 18, 56, 56, 30, green, 600, DT_CENTER);
            }

            draw_text(
                hdc,
                &info.title,
                86,
                16,
                width - 104,
                25,
                15,
                white,
                600,
                DT_LEFT | DT_END_ELLIPSIS,
            );

            draw_text(
                hdc,
                &info.artist,
                86,
                42,
                width - 104,
                19,
                12,
                gray,
                400,
                DT_LEFT | DT_END_ELLIPSIS,
            );

            let status = if info.playing { "Playing" } else { "Paused" };

            let source = info.source.trim_end_matches(".exe");

            let description = format!("{}  |  {}", status, source);

            draw_text(
                hdc,
                &description,
                86,
                61,
                width - 104,
                18,
                11,
                green,
                400,
                DT_LEFT | DT_END_ELLIPSIS,
            );

            // Divider
            draw_rectangle(hdc, 20, 88, width - 40, 1, rgb(40, 40, 43));

            // Playback progress
            draw_media_progress(hdc, width, info);

            let center = width / 2;
            let button_y = 137;

            // Preserve the original 48 x 42 hit targets.
            draw_rounded(hdc, center - 90, button_y, 48, 42, 18, card);
            draw_rounded(hdc, center + 42, button_y, 48, 42, 18, card);
            draw_rounded(hdc, center - 21, button_y, 42, 42, 42, green);
            draw_control(hdc, center - 66, button_y + 21, 0, white);
            let icon_color = if accent_is_light(green) {
                rgb(0, 0, 0)
            } else {
                white
            };
            draw_control(
                hdc,
                center,
                button_y + 21,
                if info.playing { 1 } else { 2 },
                icon_color,
            );
            draw_control(hdc, center + 66, button_y + 21, 3, white);
        }
    }
}

unsafe fn render_island_content(hdc: HDC, width: i32, height: i32) {
    unsafe {
        if let Some(info) = media::get_media() {
            render_media(hdc, width, height, &info);
            return;
        }
        let background = rgb(8, 8, 9);
        let white = rgb(245, 245, 247);
        let gray = rgb(145, 145, 150);
        let green = rgb(144, 223, 164);

        draw_rectangle(hdc, 0, 0, width, height, background);

        let clock = get_clock();
        let battery = battery_percentage();

        let battery_text = match battery {
            Some(value) => format!("{}%", value),
            None => String::from("N/A"),
        };

        let battery_color = match battery {
            Some(value) if value <= 20 => rgb(255, 100, 100),
            Some(_) => green,
            None => gray,
        };

        if height < 120 {
            // Collapsed mode

            let center_y = height / 2;

            draw_text(
                hdc,
                &clock,
                18,
                center_y - 12,
                100,
                24,
                14,
                white,
                600,
                DT_LEFT,
            );

            draw_text(
                hdc,
                &battery_text,
                width - 100,
                center_y - 12,
                55,
                24,
                13,
                battery_color,
                600,
                DT_RIGHT,
            );

            if let Some(value) = battery {
                draw_battery_icon(hdc, width - 40, center_y - 6, value, battery_color);
            }
        } else {
            // Expanded mode

            draw_text(hdc, &clock, 20, 12, width - 40, 40, 30, white, 600, DT_LEFT);

            draw_text(
                hdc,
                &get_date(),
                22,
                49,
                width - 44,
                18,
                12,
                gray,
                400,
                DT_LEFT,
            );

            draw_rectangle(hdc, 20, 76, width - 40, 1, rgb(40, 40, 43));

            draw_text(hdc, "Battery", 20, 83, 100, 22, 14, white, 500, DT_LEFT);

            draw_text(
                hdc,
                &battery_text,
                width - 110,
                83,
                55,
                22,
                14,
                battery_color,
                600,
                DT_RIGHT,
            );

            if let Some(value) = battery {
                draw_battery_icon(hdc, width - 45, 88, value, battery_color);
            }

            let bar_width = width - 40;

            draw_rectangle(hdc, 20, 111, bar_width, 5, rgb(40, 40, 43));

            if let Some(value) = battery {
                let fill_width = bar_width * value as i32 / 100;

                draw_rectangle(hdc, 20, 111, fill_width, 5, battery_color);
            }

            draw_text(
                hdc,
                &get_battery(),
                20,
                123,
                width - 40,
                18,
                11,
                gray,
                400,
                DT_LEFT,
            );
        }
    }
}

unsafe fn draw_volume_controls(hdc: HDC, width: i32, offset: i32) {
    unsafe {
        let gray = rgb(170, 170, 175);
        let white = rgb(235, 235, 240);
        let track = rgb(45, 45, 49);

        draw_rectangle(hdc, 20, 191 + offset, width - 40, 1, rgb(40, 40, 43));

        let Some(state) = audio::cached_state() else {
            draw_text(
                hdc,
                "Audio unavailable",
                20,
                200 + offset,
                width - 40,
                35,
                12,
                gray,
                400,
                DT_CENTER,
            );

            return;
        };

        let accent = media::get_media()
            .and_then(|info| info.artwork)
            .map(|art| {
                let [r, g, b] = art.accent_color;

                rgb(r, g, b)
            })
            .unwrap_or(rgb(144, 223, 164));

        draw_rounded(hdc, 16, 201 + offset, 32, 32, 12, rgb(22, 22, 25));

        let symbol = if state.muted { "\u{E74F}" } else { "\u{E767}" };

        draw_audio_icon(hdc, symbol, 16, 201 + offset, 32, 32, white);

        let x = 54;
        let y = 214 + offset;
        let bar_width = width - 130;

        let effective_volume = if state.muted { 0 } else { state.volume };

        let fill = bar_width * effective_volume as i32 / 100;

        draw_rounded(hdc, x, y, bar_width, 6, 6, track);

        draw_rounded(hdc, x, y, fill, 6, 6, accent);

        draw_rounded(hdc, x + fill - 5, y - 2, 10, 10, 10, white);

        let label = if state.muted {
            String::from("Muted")
        } else {
            format!("{}%", state.volume)
        };

        draw_text(
            hdc,
            &label,
            width - 68,
            203 + offset,
            50,
            28,
            12,
            gray,
            500,
            DT_RIGHT,
        );
    }
}
unsafe fn draw_audio_icon(
    hdc: HDC,
    text: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    color: u32,
) {
    unsafe {
        let face = wide("Segoe MDL2 Assets");

        let font = CreateFontW(-17, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr());

        if font.is_null() {
            return;
        }

        let old_font = SelectObject(hdc, font);

        if old_font.is_null() || old_font as isize == -1 {
            DeleteObject(font);
            return;
        }

        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, color);

        let mut rect = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };

        let text = wide(text);

        DrawTextW(
            hdc,
            text.as_ptr(),
            (text.len() - 1) as i32,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        SelectObject(hdc, old_font);
        DeleteObject(font);
    }
}

pub(crate) unsafe fn render_island(hdc: HDC, width: i32, height: i32) {
    unsafe {
        if crate::focus_panel_open() && height >= 120 {
            render_focus_panel(hdc, width, height);
            return;
        }

        if height < 120 && crate::focus_active() {
            render_collapsed_focus(hdc, width, height);
            return;
        }

        render_island_content(hdc, width, height);

        if height >= 240 && media::get_media().is_none() {
            draw_hardware_dashboard(hdc, width);
        }

        if height >= 240 {
            if media::get_media().is_none() {
                if height >= 290 {
                    draw_shortcut_buttons(hdc, width);
                    draw_volume_controls(hdc, width, 50);
                }
            } else {
                draw_volume_controls(hdc, width, 0);
            }
        }
    }
}

unsafe fn draw_hardware_card(
    hdc: HDC,
    x: i32,
    y: i32,
    width: i32,
    label: &str,
    value: Option<f32>,
    color: u32,
) {
    unsafe {
        let card = rgb(22, 22, 25);
        let gray = rgb(150, 150, 155);
        let track = rgb(45, 45, 49);

        draw_rounded(hdc, x, y, width, 45, 12, card);

        draw_text(
            hdc,
            label,
            x + 8,
            y + 2,
            width - 16,
            14,
            10,
            gray,
            500,
            DT_LEFT,
        );

        let label_value = match value {
            Some(percent) => {
                format!("{:.0}%", percent)
            }
            None => String::from("--"),
        };

        draw_text(
            hdc,
            &label_value,
            x + 8,
            y + 15,
            width - 16,
            19,
            15,
            color,
            600,
            DT_LEFT,
        );

        let bar_width = width - 16;

        draw_rounded(hdc, x + 8, y + 36, bar_width, 3, 3, track);

        if let Some(percent) = value {
            let fill = (bar_width as f32 * percent.clamp(0.0, 100.0) / 100.0).round() as i32;

            if fill > 0 {
                draw_rounded(hdc, x + 8, y + 36, fill, 3, 3, color);
            }
        }
    }
}

unsafe fn draw_hardware_dashboard(hdc: HDC, width: i32) {
    unsafe {
        let state = hardware::cached_state();

        let gap = 8;
        let margin = 20;
        let card_width = (width - margin * 2 - gap * 2) / 3;

        let y = 143;

        let cpu_color = rgb(128, 186, 255);
        let gpu_color = rgb(183, 154, 255);

        let ram_color = match state.ram_percent {
            Some(value) if value >= 95 => rgb(255, 100, 100),

            Some(value) if value >= 80 => rgb(255, 171, 105),

            _ => rgb(144, 223, 164),
        };

        draw_hardware_card(
            hdc,
            margin,
            y,
            card_width,
            "CPU",
            state.cpu_percent,
            cpu_color,
        );

        draw_hardware_card(
            hdc,
            margin + card_width + gap,
            y,
            card_width,
            "GPU",
            state.gpu_percent,
            gpu_color,
        );

        let ram_label = if state.ram_total_bytes > 0 {
            format!(
                "RAM {:.1}/{:.1}",
                hardware::bytes_to_gib(state.ram_used_bytes),
                hardware::bytes_to_gib(state.ram_total_bytes),
            )
        } else {
            String::from("RAM")
        };

        draw_hardware_card(
            hdc,
            margin + (card_width + gap) * 2,
            y,
            card_width,
            &ram_label,
            state.ram_percent.map(|p| p as f32),
            ram_color,
        );
    }
}

unsafe fn draw_icon_line(hdc: HDC, points: &[POINT], color: u32, thickness: i32) {
    unsafe {
        let pen = CreatePen(PS_SOLID, thickness, color);

        if pen.is_null() {
            return;
        }

        let saved = SaveDC(hdc);

        if saved == 0 {
            DeleteObject(pen);
            return;
        }

        SelectObject(hdc, pen);

        Polyline(hdc, points.as_ptr(), points.len() as i32);

        RestoreDC(hdc, saved);
        DeleteObject(pen);
    }
}

unsafe fn draw_shortcut_icon(hdc: HDC, shortcut: Shortcut, cx: i32, cy: i32) {
    unsafe {
        match shortcut {
            Shortcut::ChatGPT => {
                let white = rgb(245, 245, 247);

                // Lightweight geometric AI symbol.
                for index in 0..6 {
                    let angle = index as f32 * std::f32::consts::TAU / 6.0;

                    let x = cx + (angle.cos() * 7.0).round() as i32;

                    let y = cy + (angle.sin() * 7.0).round() as i32;

                    draw_rounded(hdc, x - 4, y - 4, 8, 8, 8, white);
                }

                draw_rounded(hdc, cx - 4, cy - 4, 8, 8, 8, rgb(32, 32, 35));
            }

            Shortcut::Claude => {
                let color = rgb(223, 152, 117);

                // Claude-inspired starburst.
                for index in 0..12 {
                    let angle = index as f32 * std::f32::consts::TAU / 12.0;

                    let radius = if index % 2 == 0 { 11.0 } else { 8.0 };

                    let points = [
                        POINT { x: cx, y: cy },
                        POINT {
                            x: cx + (angle.cos() * radius).round() as i32,
                            y: cy + (angle.sin() * radius).round() as i32,
                        },
                    ];

                    draw_icon_line(hdc, &points, color, 2);
                }
            }

            Shortcut::YouTube => {
                draw_rounded(hdc, cx - 13, cy - 9, 26, 18, 6, rgb(255, 40, 40));

                draw_control(hdc, cx, cy, 2, rgb(255, 255, 255));
            }

            Shortcut::Pomodoro => {
                let color = rgb(198, 166, 255);
                let background = rgb(40, 35, 50);

                draw_rounded(hdc, cx - 10, cy - 9, 20, 20, 20, color);

                draw_rounded(hdc, cx - 8, cy - 7, 16, 16, 16, background);

                draw_rectangle(hdc, cx - 3, cy - 13, 6, 3, color);

                let hands = [
                    POINT { x: cx, y: cy - 5 },
                    POINT { x: cx, y: cy + 1 },
                    POINT {
                        x: cx + 4,
                        y: cy + 3,
                    },
                ];

                draw_icon_line(hdc, &hands, color, 2);
            }

            Shortcut::Spotify => {
                draw_rounded(hdc, cx - 12, cy - 12, 24, 24, 24, rgb(30, 215, 96));

                let dark = rgb(9, 35, 19);

                for index in 0..3 {
                    let offset = index * 5;
                    let half_width = 8 - index;

                    let points = [
                        POINT {
                            x: cx - half_width,
                            y: cy - 6 + offset,
                        },
                        POINT {
                            x: cx - 2,
                            y: cy - 8 + offset,
                        },
                        POINT {
                            x: cx + 3,
                            y: cy - 7 + offset,
                        },
                        POINT {
                            x: cx + half_width,
                            y: cy - 4 + offset,
                        },
                    ];

                    draw_icon_line(hdc, &points, dark, 2);
                }
            }
        }
    }
}

unsafe fn draw_shortcut_buttons(hdc: HDC, width: i32) {
    unsafe {
        let button_width = shortcuts::button_width(width);

        let y = shortcuts::SHORTCUT_Y;

        for (index, shortcut) in shortcuts::SHORTCUTS.iter().enumerate() {
            let x = shortcuts::button_x(width, index);

            let background = match shortcut {
                Shortcut::ChatGPT => rgb(32, 32, 35),
                Shortcut::Claude => rgb(48, 36, 30),
                Shortcut::YouTube => rgb(48, 24, 28),
                Shortcut::Pomodoro => rgb(40, 35, 50),
                Shortcut::Spotify => rgb(23, 43, 32),
            };

            draw_rounded(
                hdc,
                x,
                y,
                button_width,
                shortcuts::SHORTCUT_HEIGHT,
                12,
                background,
            );

            draw_shortcut_icon(hdc, *shortcut, x + button_width / 2, y + 17);

            draw_text(
                hdc,
                shortcut.label(),
                x,
                y + 31,
                button_width,
                13,
                10,
                rgb(185, 185, 190),
                500,
                DT_CENTER,
            );
        }
    }
}

fn focus_color(preset: Preset) -> u32 {
    match preset {
        Preset::Break => rgb(144, 223, 164),
        _ => rgb(183, 154, 255),
    }
}

unsafe fn render_collapsed_focus(hdc: HDC, width: i32, height: i32) {
    unsafe {
        let state = crate::focus_state();
        let color = focus_color(state.preset);
        let center_y = height / 2;

        draw_rectangle(hdc, 0, 0, width, height, rgb(8, 8, 9));

        draw_shortcut_icon(hdc, Shortcut::Pomodoro, 27, center_y);

        draw_text(
            hdc,
            &state.formatted_time(),
            46,
            center_y - 13,
            width - 110,
            26,
            18,
            color,
            600,
            DT_LEFT,
        );

        let label = if state.status == TimerStatus::Paused {
            "Paused"
        } else if state.preset == Preset::Break {
            "Break"
        } else {
            "Focus"
        };

        draw_text(
            hdc,
            label,
            width - 66,
            center_y - 10,
            50,
            20,
            11,
            rgb(170, 170, 175),
            400,
            DT_RIGHT,
        );
    }
}

unsafe fn draw_focus_ring(hdc: HDC, cx: i32, cy: i32, radius: i32, progress: f32, color: u32) {
    unsafe {
        let background = rgb(8, 8, 9);
        let diameter = radius * 2;

        draw_rounded(
            hdc,
            cx - radius,
            cy - radius,
            diameter,
            diameter,
            diameter,
            rgb(42, 42, 46),
        );

        draw_rounded(
            hdc,
            cx - radius + 5,
            cy - radius + 5,
            diameter - 10,
            diameter - 10,
            diameter - 10,
            background,
        );

        let segments = (progress.clamp(0.0, 1.0) * 100.0).round() as usize;

        if segments == 0 {
            return;
        }

        let mut points = Vec::with_capacity(segments + 1);

        for index in 0..=segments {
            let angle = index as f32 / 100.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;

            let r = radius as f32 - 2.5;

            points.push(POINT {
                x: cx + (angle.cos() * r).round() as i32,
                y: cy + (angle.sin() * r).round() as i32,
            });
        }

        draw_icon_line(hdc, &points, color, 5);
    }
}

unsafe fn render_focus_panel(hdc: HDC, width: i32, height: i32) {
    unsafe {
        let state = crate::focus_state();

        let color = focus_color(state.preset);
        let white = rgb(245, 245, 247);
        let gray = rgb(150, 150, 155);
        let card = rgb(25, 25, 29);

        draw_rectangle(hdc, 0, 0, width, height, rgb(8, 8, 9));

        // Back button.
        draw_rounded(hdc, 16, 10, 40, 34, 12, card);

        let arrow = [
            POINT { x: 39, y: 20 },
            POINT { x: 31, y: 27 },
            POINT { x: 39, y: 34 },
        ];

        draw_icon_line(hdc, &arrow, white, 2);

        draw_text(
            hdc,
            "Focus timer",
            60,
            10,
            width - 120,
            34,
            16,
            white,
            600,
            DT_CENTER,
        );

        // Preset buttons.
        let presets = [
            (Preset::Standard, "50 min"),
            (Preset::DeepFocus, "2 hours"),
            (Preset::Break, "10 min break"),
        ];

        for (index, (preset, label)) in presets.iter().enumerate() {
            let x = 20 + index as i32 * 110;

            let selected = *preset == state.preset;

            let background = if selected { rgb(66, 48, 87) } else { card };

            draw_rounded(hdc, x, 48, 100, 32, 10, background);

            draw_text(
                hdc,
                label,
                x,
                48,
                100,
                32,
                11,
                if selected { white } else { gray },
                600,
                DT_CENTER,
            );
        }

        // Countdown ring.
        let cx = width / 2;
        let cy = 146;

        draw_focus_ring(hdc, cx, cy, 57, state.progress(), color);

        let formatted = state.formatted_time();

        let font_size = if formatted.len() > 5 { 20 } else { 26 };

        draw_text(
            hdc,
            &formatted,
            cx - 52,
            cy - 20,
            104,
            34,
            font_size,
            white,
            600,
            DT_CENTER,
        );

        let status = match state.status {
            TimerStatus::Ready => state.preset.label(),
            TimerStatus::Running => state.preset.label(),
            TimerStatus::Paused => "Paused",
            TimerStatus::Finished => "Completed",
        };

        draw_text(
            hdc,
            status,
            cx - 50,
            cy + 15,
            100,
            18,
            10,
            gray,
            400,
            DT_CENTER,
        );

        // Reset button.
        draw_rounded(hdc, 118, 216, 42, 42, 42, card);

        draw_text(hdc, "\u{21BB}", 118, 216, 42, 42, 25, white, 600, DT_CENTER);

        // Start / pause button.
        draw_rounded(hdc, 190, 211, 52, 52, 52, color);

        let control = if state.status == TimerStatus::Running {
            1
        } else {
            2
        };

        draw_control(hdc, 216, 237, control, rgb(8, 8, 9));

        let footer = if state.status == TimerStatus::Finished {
            "Session completed"
        } else if state.preset == Preset::Break {
            "Take a 10-minute break"
        } else {
            "Automatic 10-minute break"
        };

        draw_text(
            hdc,
            footer,
            20,
            271,
            width - 40,
            18,
            11,
            gray,
            400,
            DT_CENTER,
        );
    }
}
