use crate::gpu::GpuMonitor;
use std::cell::RefCell;
use std::mem::zeroed;

use windows_sys::Win32::Foundation::FILETIME;

use windows_sys::Win32::System::Threading::GetSystemTimes;

use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

// =====================================================
// HARDWARE STATE
// =====================================================

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HardwareState {
    pub cpu_percent: Option<f32>,
    pub gpu_percent: Option<f32>,
    pub ram_percent: Option<u8>,
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
}

// =====================================================
// CPU MONITOR
// =====================================================

#[derive(Clone, Copy)]
struct CpuSnapshot {
    idle: u64,
    kernel: u64,
    user: u64,
}

fn filetime_to_u64(time: FILETIME) -> u64 {
    ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
}

fn read_cpu_snapshot() -> Option<CpuSnapshot> {
    unsafe {
        let mut idle: FILETIME = zeroed();
        let mut kernel: FILETIME = zeroed();
        let mut user: FILETIME = zeroed();

        if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
            return None;
        }

        Some(CpuSnapshot {
            idle: filetime_to_u64(idle),
            kernel: filetime_to_u64(kernel),
            user: filetime_to_u64(user),
        })
    }
}

fn calculate_cpu_usage(previous: CpuSnapshot, current: CpuSnapshot) -> Option<f32> {
    let idle = current.idle.checked_sub(previous.idle)?;

    let kernel = current.kernel.checked_sub(previous.kernel)?;

    let user = current.user.checked_sub(previous.user)?;

    let total = kernel.checked_add(user)?;

    if total == 0 {
        return None;
    }

    let active = total.saturating_sub(idle);

    let usage = active as f64 / total as f64 * 100.0;

    Some(usage.clamp(0.0, 100.0) as f32)
}

// =====================================================
// RAM MONITOR
// =====================================================

fn read_memory() -> Option<(u8, u64, u64)> {
    unsafe {
        let mut memory: MEMORYSTATUSEX = zeroed();

        memory.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;

        if GlobalMemoryStatusEx(&mut memory) == 0 {
            return None;
        }

        let total = memory.ullTotalPhys;

        let available = memory.ullAvailPhys;

        let used = total.saturating_sub(available);

        let percentage = memory.dwMemoryLoad.min(100) as u8;

        Some((percentage, used, total))
    }
}

// =====================================================
// MONITORING CACHE
// =====================================================

#[derive(Default)]

struct HardwareMonitor {
    previous_cpu: Option<CpuSnapshot>,
    gpu: Option<GpuMonitor>,
    state: HardwareState,
}

thread_local! {
    static MONITOR: RefCell<HardwareMonitor> =
        RefCell::new(HardwareMonitor::default());
}

// Reset CPU baseline whenever monitoring starts.
pub fn reset_monitor() {
    MONITOR.with(|monitor| {
        *monitor.borrow_mut() = HardwareMonitor {
            previous_cpu: None,
            gpu: GpuMonitor::new(),
            state: HardwareState::default(),
        };
    });
}
pub fn stop_monitor() {
    MONITOR.with(|monitor| {
        *monitor.borrow_mut() = HardwareMonitor::default();
    });
}

// Refresh hardware readings.

pub fn refresh_hardware() -> bool {
    let current_cpu = read_cpu_snapshot();
    let memory = read_memory();

    MONITOR.with(|monitor| {
        let mut monitor = monitor.borrow_mut();

        let previous_state = monitor.state;

        // CPU utilization.
        monitor.state.cpu_percent = match (monitor.previous_cpu, current_cpu) {
            (Some(previous), Some(current)) => calculate_cpu_usage(previous, current),

            _ => None,
        };

        monitor.previous_cpu = current_cpu;

        // GPU utilization.
        let gpu_usage = monitor.gpu.as_mut().and_then(|gpu| gpu.sample());

        monitor.state.gpu_percent = gpu_usage;

        // RAM statistics.
        if let Some((percent, used, total)) = memory {
            monitor.state.ram_percent = Some(percent);
            monitor.state.ram_used_bytes = used;
            monitor.state.ram_total_bytes = total;
        } else {
            monitor.state.ram_percent = None;
            monitor.state.ram_used_bytes = 0;
            monitor.state.ram_total_bytes = 0;
        }

        previous_state != monitor.state
    })
}

// Retrieve cached values without Windows API calls.
pub fn cached_state() -> HardwareState {
    MONITOR.with(|monitor| monitor.borrow().state)
}

// Convert bytes into GiB.
pub fn bytes_to_gib(bytes: u64) -> f64 {
    bytes as f64 / 1_073_741_824.0
}
