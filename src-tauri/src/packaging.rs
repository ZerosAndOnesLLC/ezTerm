//! How this copy of ezTerm was installed.
//!
//! The same `ezterm.exe` ships in the GitHub release (MSI / NSIS / portable
//! tar.xz) and inside the Microsoft Store MSIX; on Linux the same binary ships
//! in the GitHub AppImage / deb and in the Snap Store snap. The channels differ
//! in who owns updates: GitHub builds self-update through
//! `tauri-plugin-updater`, while the stores deliver updates themselves (MSIX
//! policy forbids an app replacing its own binaries, and a snap's files are a
//! read-only squashfs). Detecting the channel at runtime keeps a single build
//! artifact per platform.

use std::sync::OnceLock;

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallChannel {
    /// Installed from the Microsoft Store (running with MSIX package identity).
    Store,
    /// Installed from the Snap Store (running inside the `ezterm` snap).
    Snap,
    /// GitHub release installer, portable archive, or a dev build.
    Direct,
}

impl InstallChannel {
    /// Name of the store that delivers updates, for user-facing messages.
    /// `None` for direct installs, where ezTerm's own updater runs.
    pub fn store_name(self) -> Option<&'static str> {
        match self {
            Self::Store => Some("the Microsoft Store"),
            Self::Snap => Some("the Snap Store"),
            Self::Direct => None,
        }
    }
}

/// The channel this process runs under. Package identity can't change during a
/// process's lifetime, so the OS is queried once and cached.
pub fn install_channel() -> InstallChannel {
    static CHANNEL: OnceLock<InstallChannel> = OnceLock::new();
    *CHANNEL.get_or_init(detect)
}

#[cfg(target_os = "windows")]
fn detect() -> InstallChannel {
    // kernel32 has exported this since Windows 8; called through a direct
    // declaration rather than pulling in the `windows` crate for one symbol.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentPackageFullName(
            package_full_name_length: *mut u32,
            package_full_name: *mut u16,
        ) -> i32;
    }
    const ERROR_INSUFFICIENT_BUFFER: i32 = 122;

    let mut len: u32 = 0;
    // SAFETY: a zero length with a null buffer is the documented way to probe
    // for identity: the call writes only `len` and returns
    // ERROR_INSUFFICIENT_BUFFER when the process has package identity, or
    // APPMODEL_ERROR_NO_PACKAGE (15700) when it doesn't.
    let rc = unsafe { GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) };
    if rc == ERROR_INSUFFICIENT_BUFFER {
        InstallChannel::Store
    } else {
        InstallChannel::Direct
    }
}

/// snapd sets `SNAP_NAME` for every process it launches from a snap. The
/// name is checked, not just the variable's presence, so a direct install
/// started from some other snap's environment (e.g. a snapped terminal or
/// IDE that leaks its variables) isn't mistaken for the ezTerm snap.
#[cfg(target_os = "linux")]
fn detect() -> InstallChannel {
    detect_from_snap_name(std::env::var_os("SNAP_NAME").as_deref())
}

#[cfg(target_os = "linux")]
fn detect_from_snap_name(name: Option<&std::ffi::OsStr>) -> InstallChannel {
    if name.is_some_and(|n| n == SNAP_NAME) {
        InstallChannel::Snap
    } else {
        InstallChannel::Direct
    }
}

/// The name ezTerm is registered under in the Snap Store (`snap/snapcraft.yaml`).
#[cfg(target_os = "linux")]
const SNAP_NAME: &str = "ezterm";

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn detect() -> InstallChannel {
    InstallChannel::Direct
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpackaged_process_is_direct() {
        // `cargo test` runs without MSIX package identity or a snap.
        assert_eq!(install_channel(), InstallChannel::Direct);
        assert_eq!(install_channel().store_name(), None);
    }

    #[test]
    fn store_channels_name_their_store() {
        assert!(InstallChannel::Store.store_name().is_some());
        assert!(InstallChannel::Snap.store_name().is_some());
        assert_eq!(InstallChannel::Direct.store_name(), None);
        assert_eq!(InstallChannel::Snap.store_name(), Some("the Snap Store"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_the_ezterm_snap_counts_as_snap() {
        use std::ffi::OsStr;
        assert_eq!(detect_from_snap_name(None), InstallChannel::Direct);
        assert_eq!(
            detect_from_snap_name(Some(OsStr::new("ezterm"))),
            InstallChannel::Snap
        );
        assert_eq!(
            detect_from_snap_name(Some(OsStr::new("code"))),
            InstallChannel::Direct
        );
    }

    #[test]
    fn channel_serializes_snake_case() {
        assert_eq!(
            serde_json::to_string(&InstallChannel::Store).unwrap(),
            "\"store\""
        );
        assert_eq!(
            serde_json::to_string(&InstallChannel::Direct).unwrap(),
            "\"direct\""
        );
        assert_eq!(
            serde_json::to_string(&InstallChannel::Snap).unwrap(),
            "\"snap\""
        );
    }
}
