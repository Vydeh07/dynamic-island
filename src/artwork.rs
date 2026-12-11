use image::imageops::FilterType;

use windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties;

use windows::Storage::Streams::DataReader;

pub const ARTWORK_SIZE: u32 = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Artwork {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub accent_color: [u8; 3],
}

fn extract_accent_color(pixels: &[u8]) -> [u8; 3] {
    let mut red = 0.0_f32;
    let mut green = 0.0_f32;
    let mut blue = 0.0_f32;
    let mut total_weight = 0.0_f32;

    for pixel in pixels.chunks_exact(4) {
        let r = pixel[0] as f32;
        let g = pixel[1] as f32;
        let b = pixel[2] as f32;

        if pixel[3] < 128 {
            continue;
        }

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);

        let brightness = (r + g + b) / 3.0;

        let saturation = if max > 0.0 { (max - min) / max } else { 0.0 };

        // Ignore very dark, very bright,
        // and nearly monochrome pixels.
        if brightness < 35.0 || brightness > 235.0 || saturation < 0.15 {
            continue;
        }

        let weight = saturation * saturation;

        red += r * weight;
        green += g * weight;
        blue += b * weight;

        total_weight += weight;
    }

    // Default colour if no suitable
    // artwork colour is found.
    if total_weight <= 0.0 {
        return [30, 215, 96];
    }

    let mut r = red / total_weight;
    let mut g = green / total_weight;
    let mut b = blue / total_weight;

    // Brighten dark colours for visibility
    // against the black island.
    let brightest = r.max(g).max(b);

    if brightest < 210.0 && brightest > 0.0 {
        let factor = 210.0 / brightest;

        r *= factor;
        g *= factor;
        b *= factor;
    }

    [
        r.clamp(0.0, 255.0) as u8,
        g.clamp(0.0, 255.0) as u8,
        b.clamp(0.0, 255.0) as u8,
    ]
}

pub fn load_artwork(
    properties: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<Artwork> {
    let thumbnail = properties.Thumbnail().ok()?;

    let stream = thumbnail.OpenReadAsync().ok()?.get().ok()?;

    let size = stream.Size().ok()?;

    // Reject empty or excessively large images.
    if size == 0 || size > 5 * 1024 * 1024 {
        return None;
    }

    let input = stream.GetInputStreamAt(0).ok()?;

    let reader = DataReader::CreateDataReader(&input).ok()?;

    let loaded = reader.LoadAsync(size as u32).ok()?.get().ok()?;

    if loaded as u64 != size {
        return None;
    }

    let mut bytes = vec![0u8; size as usize];

    reader.ReadBytes(&mut bytes).ok()?;

    let decoded = image::load_from_memory(&bytes).ok()?;

    let resized = decoded.resize_to_fill(ARTWORK_SIZE, ARTWORK_SIZE, FilterType::Triangle);

    let mut pixels = resized.to_rgba8().into_raw();
    let accent_color = extract_accent_color(&pixels);

    // Convert RGBA to BGRA for Windows GDI.
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }

    Some(Artwork {
        width: ARTWORK_SIZE,
        height: ARTWORK_SIZE,
        pixels,
        accent_color,
    })
}
