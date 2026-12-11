use std::time::{Duration, Instant};

// =====================================================
// TIMER CONFIGURATION
// =====================================================

pub const FOCUS_SECONDS: u64 = 50 * 60;
pub const DEEP_FOCUS_SECONDS: u64 = 120 * 60;
pub const BREAK_SECONDS: u64 = 10 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Standard,
    DeepFocus,
    Break,
}

impl Preset {
    pub fn duration(self) -> Duration {
        Duration::from_secs(match self {
            Self::Standard => FOCUS_SECONDS,
            Self::DeepFocus => DEEP_FOCUS_SECONDS,
            Self::Break => BREAK_SECONDS,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard Focus",
            Self::DeepFocus => "Deep Focus",
            Self::Break => "Break",
        }
    }
}

// =====================================================
// TIMER STATE
// =====================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerStatus {
    Ready,
    Running,
    Paused,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerEvent {
    None,
    FocusCompleted,
    BreakCompleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimerState {
    pub preset: Preset,
    pub status: TimerStatus,
    pub remaining_seconds: u64,
    pub total_seconds: u64,
}

impl TimerState {
    pub fn formatted_time(&self) -> String {
        let hours = self.remaining_seconds / 3600;

        let minutes = (self.remaining_seconds % 3600) / 60;

        let seconds = self.remaining_seconds % 60;

        if hours > 0 {
            format!("{}:{:02}:{:02}", hours, minutes, seconds)
        } else {
            format!("{:02}:{:02}", minutes, seconds)
        }
    }

    pub fn progress(&self) -> f32 {
        if self.total_seconds == 0 {
            return 0.0;
        }

        (self.remaining_seconds as f32 / self.total_seconds as f32).clamp(0.0, 1.0)
    }
}

// =====================================================
// POMODORO CONTROLLER
// =====================================================

pub struct Pomodoro {
    selected_preset: Preset,
    active_preset: Preset,
    status: TimerStatus,
    remaining: Duration,
    deadline: Option<Instant>,
}

impl Pomodoro {
    pub fn new() -> Self {
        Self {
            selected_preset: Preset::Standard,
            active_preset: Preset::Standard,
            status: TimerStatus::Ready,
            remaining: Preset::Standard.duration(),
            deadline: None,
        }
    }

    // Select a new timer preset.
    // Selecting another preset resets the current session.
    pub fn select(&mut self, preset: Preset) {
        self.selected_preset = preset;
        self.reset();
    }

    // Start or resume the countdown.
    pub fn start(&mut self, now: Instant) {
        if self.status == TimerStatus::Running {
            return;
        }

        if self.status == TimerStatus::Finished {
            self.reset();
        }

        self.deadline = Some(now + self.remaining);
        self.status = TimerStatus::Running;
    }

    // Pause without losing the remaining time.
    pub fn pause(&mut self, now: Instant) -> TimerEvent {
        let event = self.update(now);

        if self.status != TimerStatus::Running {
            return event;
        }

        if let Some(deadline) = self.deadline {
            self.remaining = deadline.saturating_duration_since(now);
        }

        self.deadline = None;
        self.status = TimerStatus::Paused;

        event
    }

    // Toggle between running and paused.
    pub fn toggle(&mut self, now: Instant) -> TimerEvent {
        if self.status == TimerStatus::Running {
            self.pause(now)
        } else {
            self.start(now);
            TimerEvent::None
        }
    }

    // Reset to the originally selected preset.
    pub fn reset(&mut self) {
        self.active_preset = self.selected_preset;
        self.remaining = self.active_preset.duration();
        self.status = TimerStatus::Ready;
        self.deadline = None;
    }

    // Process timer completion and automatic break.
    pub fn update(&mut self, now: Instant) -> TimerEvent {
        if self.status != TimerStatus::Running {
            return TimerEvent::None;
        }

        let Some(deadline) = self.deadline else {
            return TimerEvent::None;
        };

        if now < deadline {
            return TimerEvent::None;
        }

        // Focus finished: automatically begin break.
        if self.active_preset != Preset::Break {
            self.active_preset = Preset::Break;
            self.remaining = Preset::Break.duration();

            // Use the original deadline to avoid
            // countdown drift caused by delayed updates.
            let break_deadline = deadline + self.remaining;

            if now >= break_deadline {
                self.remaining = Duration::ZERO;
                self.deadline = None;
                self.status = TimerStatus::Finished;

                return TimerEvent::BreakCompleted;
            }

            self.deadline = Some(break_deadline);
            self.status = TimerStatus::Running;

            return TimerEvent::FocusCompleted;
        }

        // Break finished: stop the entire cycle.
        self.remaining = Duration::ZERO;
        self.deadline = None;
        self.status = TimerStatus::Finished;

        TimerEvent::BreakCompleted
    }

    // Obtain current state for the renderer.
    pub fn state(&self, now: Instant) -> TimerState {
        let remaining = match self.deadline {
            Some(deadline) => deadline.saturating_duration_since(now),
            None => self.remaining,
        };

        // Round upward so the display does not lose
        // a second immediately after starting.
        let seconds = remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0);

        TimerState {
            preset: self.active_preset,
            status: self.status,
            remaining_seconds: seconds,
            total_seconds: self.active_preset.duration().as_secs(),
        }
    }
}

impl Default for Pomodoro {
    fn default() -> Self {
        Self::new()
    }
}
