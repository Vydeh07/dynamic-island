use std::io;
use std::path::PathBuf;
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    ChatGPT,
    Claude,
    YouTube,
    Pomodoro,
    Spotify,
}

pub const SHORTCUTS: [Shortcut; 5] = [
    Shortcut::ChatGPT,
    Shortcut::Claude,
    Shortcut::YouTube,
    Shortcut::Pomodoro,
    Shortcut::Spotify,
];

pub const SHORTCUT_Y: i32 = 194;
pub const SHORTCUT_HEIGHT: i32 = 46;
pub const SHORTCUT_MARGIN: i32 = 20;
pub const SHORTCUT_GAP: i32 = 8;

impl Shortcut {
    pub fn label(self) -> &'static str {
        match self {
            Self::ChatGPT => "ChatGPT",
            Self::Claude => "Claude",
            Self::YouTube => "YouTube",
            Self::Pomodoro => "Focus",
            Self::Spotify => "Spotify",
        }
    }

    pub fn url(self) -> Option<&'static str> {
        match self {
            Self::ChatGPT => Some("https://chatgpt.com"),
            Self::Claude => Some("https://claude.ai"),
            Self::YouTube => Some("https://www.youtube.com"),
            Self::Spotify => Some("https://open.spotify.com"),
            Self::Pomodoro => None,
        }
    }
}

pub fn button_width(width: i32) -> i32 {
    (width - SHORTCUT_MARGIN * 2 - SHORTCUT_GAP * 4) / 5
}

pub fn button_x(width: i32, index: usize) -> i32 {
    SHORTCUT_MARGIN + index as i32 * (button_width(width) + SHORTCUT_GAP)
}

pub fn hit_test(x: i32, y: i32, width: i32) -> Option<Shortcut> {
    if !(SHORTCUT_Y..SHORTCUT_Y + SHORTCUT_HEIGHT).contains(&y) {
        return None;
    }

    let button_width = button_width(width);

    for (index, shortcut) in SHORTCUTS.iter().enumerate() {
        let left = button_x(width, index);

        if (left..left + button_width).contains(&x) {
            return Some(*shortcut);
        }
    }

    None
}

fn find_brave() -> Option<PathBuf> {
    let relative_path = "BraveSoftware/Brave-Browser/Application/brave.exe";

    for variable in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(directory) = std::env::var_os(variable) {
            let path = PathBuf::from(directory).join(relative_path);

            if path.is_file() {
                return Some(path);
            }
        }
    }

    None
}

pub fn launch(shortcut: Shortcut) -> io::Result<()> {
    let Some(url) = shortcut.url() else {
        return Ok(());
    };

    let brave = find_brave().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "Brave browser executable was not found",
        )
    })?;

    Command::new(brave).arg(url).spawn()?;

    Ok(())
}
