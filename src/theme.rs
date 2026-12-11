pub(crate) const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | ((g as u32) << 8) | ((b as u32) << 16)
}

// Signed distance to a rounded rectangle, sampled at pixel centres.
pub(crate) fn corner_coverage(x: i32, y: i32, w: i32, h: i32) -> u8 {
    let r = 24.0_f32.min(w as f32 / 2.0).min(h as f32 / 2.0);
    let px = x as f32 + 0.5;
    let py = y as f32 + 0.5;
    let dx = (r - px).max(px - (w as f32 - r)).max(0.0);
    let dy = (r - py).max(py - (h as f32 - r)).max(0.0);
    if dx == 0.0 || dy == 0.0 {
        return 255;
    }
    ((r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0) * 255.0).round() as u8
}
