// SPDX-License-Identifier: GPL-3.0-or-later
//! Graphical session assessment for rotation safety (ROT-013).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    Ready,
    Unavailable,
    Locked,
    Ambiguous,
    Unknown,
}

impl SessionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Unavailable => "unavailable",
            Self::Locked => "locked",
            Self::Ambiguous => "ambiguous",
            Self::Unknown => "unknown",
        }
    }
}

/// Read-only inspection. Never starts, stops or modifies a compositor.
pub fn assess() -> SessionStatus {
    #[cfg(debug_assertions)]
    {
        if std::env::var("RICEKIT_TEST_SESSION_READY").as_deref() == Ok("1") {
            return SessionStatus::Ready;
        }
    }
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .map(|value| value.to_ascii_lowercase().contains("hyprland"))
        .unwrap_or(false);
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").is_some();

    if !(signature && desktop && wayland && runtime) {
        return SessionStatus::Unavailable;
    }
    // A locked session cannot be detected reliably without a compositor
    // protocol query; use the conservative policy when lock state is unknown.
    SessionStatus::Unknown
}

pub fn lock_check_available() -> bool {
    crate::system::process::command_exists("hyprctl")
}
