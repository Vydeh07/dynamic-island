use std::collections::HashMap;
use std::mem::size_of;
use std::ptr::{null, null_mut};

use windows_sys::Win32::System::Performance::*;

const PDH_MORE_DATA_CODE: u32 = 0x800007D2;

const MAX_BUFFER_BYTES: usize = 16 * 1024 * 1024;

// =====================================================
// GPU MONITOR
// =====================================================

pub struct GpuMonitor {
    query: isize,
    counter: isize,

    // Reusable aligned counter buffer.
    buffer: Vec<u64>,

    // Reusable engine aggregation map.
    engines: HashMap<String, f64>,
}

impl GpuMonitor {
    pub fn new() -> Option<Self> {
        unsafe {
            let mut query: isize = 0;
            let mut counter: isize = 0;

            if PdhOpenQueryW(null(), 0, &mut query) != 0 {
                return None;
            }

            let path: Vec<u16> = r"\GPU Engine(*)\Utilization Percentage"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();

            let result = PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter);

            if result != 0 {
                PdhCloseQuery(query);
                return None;
            }

            // Collect the initial baseline.
            if PdhCollectQueryData(query) != 0 {
                PdhCloseQuery(query);
                return None;
            }

            Some(Self {
                query,
                counter,
                buffer: Vec::new(),
                engines: HashMap::new(),
            })
        }
    }

    // =================================================
    // GPU UTILIZATION SAMPLING
    // =================================================

    pub fn sample(&mut self) -> Option<f32> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }

            let mut count: u32 = 0;

            // Use the previously allocated buffer.
            let mut bytes = (self.buffer.len() * size_of::<u64>()) as u32;

            let pointer = if self.buffer.is_empty() {
                null_mut()
            } else {
                self.buffer
                    .as_mut_ptr()
                    .cast::<PDH_FMT_COUNTERVALUE_ITEM_W>()
            };

            let mut result = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                pointer,
            );

            // Resize only when Windows requires
            // additional buffer space.
            for _ in 0..3 {
                if result != PDH_MORE_DATA_CODE {
                    break;
                }

                if bytes == 0 || bytes as usize > MAX_BUFFER_BYTES {
                    return None;
                }

                let words = (bytes as usize).div_ceil(size_of::<u64>());

                self.buffer.resize(words, 0);

                bytes = (self.buffer.len() * size_of::<u64>()) as u32;

                count = 0;

                result = PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &mut bytes,
                    &mut count,
                    self.buffer
                        .as_mut_ptr()
                        .cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(),
                );
            }

            if result != 0 {
                return None;
            }

            if count == 0 {
                return Some(0.0);
            }

            let buffer_bytes = self.buffer.len() * size_of::<u64>();

            if count as usize > buffer_bytes / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() {
                return None;
            }

            let items = std::slice::from_raw_parts(
                self.buffer.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(),
                count as usize,
            );

            // Clear values while retaining map capacity.
            self.engines.clear();

            let mut valid_samples = 0;

            for item in items {
                let status = item.FmtValue.CStatus;

                if status != 0 && status != 1 {
                    continue;
                }

                let value = item.FmtValue.Anonymous.doubleValue;

                if !value.is_finite() || value < 0.0 {
                    continue;
                }

                if item.szName.is_null() {
                    continue;
                }

                let name = read_wide_string(item.szName);

                let Some((_, engine)) = name.split_once("_luid_") else {
                    continue;
                };

                valid_samples += 1;

                // Avoid allocating another key when
                // the engine already exists.
                if let Some(total) = self.engines.get_mut(engine) {
                    *total += value;
                } else {
                    self.engines.insert(engine.to_owned(), value);
                }
            }

            if valid_samples == 0 {
                return None;
            }

            let busiest = self.engines.values().copied().fold(0.0_f64, f64::max);

            Some(busiest.clamp(0.0, 100.0) as f32)
        }
    }
}

// =====================================================
// RESOURCE CLEANUP
// =====================================================

impl Drop for GpuMonitor {
    fn drop(&mut self) {
        unsafe {
            if self.query != 0 {
                PdhCloseQuery(self.query);
            }
        }
    }
}

// =====================================================
// WINDOWS STRING CONVERSION
// =====================================================

unsafe fn read_wide_string(pointer: *const u16) -> String {
    unsafe {
        let mut length = 0;

        while *pointer.add(length) != 0 {
            length += 1;
        }

        String::from_utf16_lossy(std::slice::from_raw_parts(pointer, length))
    }
}
