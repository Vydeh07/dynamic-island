use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Graphics::Gdi::*;

pub struct RenderBuffer {
    dc: HDC,
    bitmap: HBITMAP,
    previous_bitmap: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl RenderBuffer {
    pub fn new(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }

        unsafe {
            let dc = CreateCompatibleDC(null_mut());

            if dc.is_null() {
                return None;
            }

            let mut info: BITMAPINFO = zeroed();

            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;

            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;

            let mut bits: *mut std::ffi::c_void = null_mut();

            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);

            if bitmap.is_null() || bits.is_null() {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }

                DeleteDC(dc);

                return None;
            }

            let previous_bitmap = SelectObject(dc, bitmap);

            if previous_bitmap.is_null() || previous_bitmap as isize == -1 {
                DeleteObject(bitmap);
                DeleteDC(dc);

                return None;
            }

            Some(Self {
                dc,
                bitmap,
                previous_bitmap,
                bits: bits.cast::<u8>(),
                width,
                height,
            })
        }
    }

    pub fn matches(&self, width: i32, height: i32) -> bool {
        self.width == width && self.height == height
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }

    pub fn apply_alpha(&mut self) {
        unsafe {
            // Ensure GDI drawing has completed before
            // accessing the DIB's pixel memory.
            GdiFlush();

            let width = self.width as usize;
            let height = self.height as usize;

            let pixels = std::slice::from_raw_parts_mut(self.bits, width * height * 4);

            // All interior pixels are fully opaque.
            for pixel in pixels.chunks_exact_mut(4) {
                pixel[3] = 255;
            }

            // Only the four corner areas require
            // rounded-rectangle coverage calculations.
            let corner_size = 24_usize.min(width.div_ceil(2)).min(height.div_ceil(2));

            for y in 0..height {
                if y >= corner_size && y < height - corner_size {
                    continue;
                }

                for x in 0..width {
                    if x >= corner_size && x < width - corner_size {
                        continue;
                    }

                    let alpha =
                        crate::theme::corner_coverage(x as i32, y as i32, self.width, self.height);

                    if alpha == 255 {
                        continue;
                    }

                    let index = (y * width + x) * 4;

                    let pixel = &mut pixels[index..index + 4];

                    // Premultiply RGB by the pixel alpha.
                    for channel in &mut pixel[..3] {
                        *channel = ((*channel as u16 * alpha as u16 + 127) / 255) as u8;
                    }

                    pixel[3] = alpha;
                }
            }
        }
    }
}

impl Drop for RenderBuffer {
    fn drop(&mut self) {
        unsafe {
            // Restore the original bitmap before
            // deleting the selected DIB.
            SelectObject(self.dc, self.previous_bitmap);

            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
