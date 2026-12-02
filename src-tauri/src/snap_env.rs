//! Host environment for processes ezTerm starts from inside its classic snap.
//!
//! The snap bundles its own GTK / WebKitGTK runtime, and the launcher
//! (`snap/local/ezterm-launch`) points the process at it through environment
//! variables such as `LD_LIBRARY_PATH` and `GDK_PIXBUF_MODULE_FILE`. A local
//! shell tab or the browser opened for a terminal link must not inherit them:
//! host programs would load the snap's libraries and crash or misbehave. The
//! launcher saves each value it overrides as `EZTERM_HOST_<VAR>`; this module
//! turns that into the changes that give children the user's original
//! environment back. Outside the snap there is nothing to change.

use std::ffi::{OsStr, OsString};

use crate::packaging::{self, InstallChannel};

/// Variables the snap launcher overrides. Keep in sync with
/// `snap/local/ezterm-launch`.
const RUNTIME_VARS: &[&str] = &[
    "GDK_PIXBUF_MODULE_FILE",
    "GDK_PIXBUF_MODULEDIR",
    "GIO_MODULE_DIR",
    "GSETTINGS_SCHEMA_DIR",
    "GTK_PATH",
    "GTK_EXE_PREFIX",
    "GTK_DATA_PREFIX",
    "LIBGL_DRIVERS_PATH",
    "LD_LIBRARY_PATH",
    "__EGL_VENDOR_LIBRARY_DIRS",
    "GST_PLUGIN_SYSTEM_PATH",
    "GST_PLUGIN_SCANNER",
    "XDG_DATA_DIRS",
    "WEBKIT_DMABUF_RENDERER_FORCE_SHM",
];

/// Prefix the launcher uses to save the host's original value of a variable.
const SAVED_PREFIX: &str = "EZTERM_HOST_";

/// One change to a child's environment: `Some` sets the variable, `None`
/// removes it.
pub type EnvChange = (OsString, Option<OsString>);

/// Changes that restore the host environment for a child process. Empty
/// unless ezTerm runs as the snap.
pub fn host_env_changes() -> Vec<EnvChange> {
    if packaging::install_channel() != InstallChannel::Snap {
        return Vec::new();
    }
    changes_from(std::env::vars_os())
}

/// Apply [`host_env_changes`] to a `std` / `tokio` command.
pub fn apply_to(cmd: &mut tokio::process::Command) {
    for (key, value) in host_env_changes() {
        match value {
            Some(v) => cmd.env(key, v),
            None => cmd.env_remove(key),
        };
    }
}

fn changes_from(vars: impl IntoIterator<Item = (OsString, OsString)>) -> Vec<EnvChange> {
    let vars: Vec<(OsString, OsString)> = vars.into_iter().collect();
    let saved = |name: &str| {
        let key = format!("{SAVED_PREFIX}{name}");
        vars.iter()
            .find(|(k, _)| k.as_os_str() == OsStr::new(&key))
            .map(|(_, v)| v.clone())
    };

    let mut out: Vec<EnvChange> = RUNTIME_VARS
        .iter()
        .map(|name| (OsString::from(name), saved(name)))
        .collect();

    // snapd's own SNAP / SNAP_* variables and the launcher's saved copies
    // mean nothing to host programs.
    out.extend(
        vars.iter()
            .filter(|(k, _)| {
                k.to_str().is_some_and(|k| {
                    k == "SNAP" || k.starts_with("SNAP_") || k.starts_with(SAVED_PREFIX)
                })
            })
            .map(|(k, _)| (k.clone(), None)),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        pairs
            .iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v)))
            .collect()
    }

    fn get<'a>(changes: &'a [EnvChange], key: &str) -> Option<&'a Option<OsString>> {
        changes
            .iter()
            .find(|(k, _)| k == OsStr::new(key))
            .map(|(_, v)| v)
    }

    #[test]
    fn restores_saved_values_and_removes_the_rest() {
        let changes = changes_from(os(&[
            (
                "LD_LIBRARY_PATH",
                "/snap/ezterm/current/usr/lib/x86_64-linux-gnu",
            ),
            ("XDG_DATA_DIRS", "/snap/ezterm/current/usr/share:/usr/share"),
            ("EZTERM_HOST_XDG_DATA_DIRS", "/usr/share"),
            ("SNAP", "/snap/ezterm/12"),
            ("SNAP_NAME", "ezterm"),
            ("HOME", "/home/u"),
        ]));
        assert_eq!(get(&changes, "LD_LIBRARY_PATH"), Some(&None));
        assert_eq!(
            get(&changes, "XDG_DATA_DIRS"),
            Some(&Some(OsString::from("/usr/share")))
        );
        assert_eq!(get(&changes, "SNAP"), Some(&None));
        assert_eq!(get(&changes, "SNAP_NAME"), Some(&None));
        assert_eq!(get(&changes, "EZTERM_HOST_XDG_DATA_DIRS"), Some(&None));
        assert_eq!(get(&changes, "HOME"), None);
    }

    #[test]
    fn host_env_unchanged_outside_the_snap() {
        // `cargo test` doesn't run as the snap.
        assert!(host_env_changes().is_empty());
    }
}
