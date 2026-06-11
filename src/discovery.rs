//! Detect installed chromium-based browsers, both native and flatpak.
//!
//! For each known browser we probe two independent installations:
//!   * native  — a binary on `$PATH` + a config dir under `~/.config/<name>`
//!   * flatpak — the app id installed + a config dir under
//!               `~/.var/app/<app-id>/config/<name>`
//!
//! A browser is only reported if it has BOTH a way to launch it AND a config
//! directory that actually exists (otherwise there are no profiles to show).

use std::path::PathBuf;

/// How a browser is launched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchKind {
    /// Path to a native binary on `$PATH`.
    Native(PathBuf),
    /// A flatpak application id, launched via `flatpak run <id>`.
    Flatpak(String),
}

/// A concrete, launchable browser installation with a profile config dir.
#[derive(Debug, Clone)]
pub struct Browser {
    /// Stable identifier, e.g. `chromium` or `chromium (flatpak)`.
    pub id: String,
    /// Human-friendly name for display, e.g. `Chromium`.
    pub display_name: String,
    pub kind: LaunchKind,
    /// Directory containing `Local State` and the `Profile *` dirs.
    pub config_dir: PathBuf,
    /// Freedesktop icon name to display for this browser.
    pub icon_name: String,
}

/// Static description of a chromium-based browser family.
struct Known {
    /// Friendly display name.
    display_name: &'static str,
    /// Sub-path under a config root holding the browser data
    /// (relative to `~/.config` for native, `<app>/config` for flatpak).
    config_subdir: &'static str,
    /// Candidate native binary names, in preference order.
    binaries: &'static [&'static str],
    /// Flatpak application id, if one exists.
    flatpak_id: Option<&'static str>,
    /// Freedesktop icon name (with a generic fallback if the theme lacks it).
    icon_name: &'static str,
}

const KNOWN: &[Known] = &[
    Known {
        display_name: "Chromium",
        config_subdir: "chromium",
        binaries: &["chromium", "chromium-browser"],
        flatpak_id: Some("org.chromium.Chromium"),
        icon_name: "chromium-browser",
    },
    Known {
        display_name: "Google Chrome",
        config_subdir: "google-chrome",
        binaries: &["google-chrome", "google-chrome-stable"],
        flatpak_id: Some("com.google.Chrome"),
        icon_name: "google-chrome",
    },
    Known {
        display_name: "Brave",
        config_subdir: "BraveSoftware/Brave-Browser",
        binaries: &["brave", "brave-browser"],
        flatpak_id: Some("com.brave.Browser"),
        icon_name: "brave-browser",
    },
    Known {
        display_name: "Microsoft Edge",
        config_subdir: "microsoft-edge",
        binaries: &["microsoft-edge", "microsoft-edge-stable"],
        flatpak_id: Some("com.microsoft.Edge"),
        icon_name: "microsoft-edge",
    },
    Known {
        display_name: "Vivaldi",
        config_subdir: "vivaldi",
        binaries: &["vivaldi", "vivaldi-stable"],
        flatpak_id: Some("com.vivaldi.Vivaldi"),
        icon_name: "vivaldi",
    },
    Known {
        display_name: "Opera",
        config_subdir: "opera",
        binaries: &["opera"],
        flatpak_id: Some("com.opera.Opera"),
        icon_name: "opera",
    },
    Known {
        display_name: "Thorium",
        config_subdir: "thorium",
        binaries: &["thorium", "thorium-browser"],
        flatpak_id: None,
        icon_name: "thorium-browser",
    },
];

/// Discover every launchable chromium-based browser on this machine.
pub fn discover() -> Vec<Browser> {
    let config_home = dirs::config_dir(); // ~/.config
    let var_app = dirs::home_dir().map(|h| h.join(".var/app")); // flatpak root

    let mut found = Vec::new();

    for k in KNOWN {
        // --- Native installation ---
        if let Some(cfg) = &config_home {
            let config_dir = cfg.join(k.config_subdir);
            if config_dir.is_dir() {
                if let Some(bin) = k.binaries.iter().find_map(|b| which::which(b).ok()) {
                    found.push(Browser {
                        id: native_id(k.config_subdir),
                        display_name: k.display_name.to_string(),
                        kind: LaunchKind::Native(bin),
                        config_dir,
                        icon_name: k.icon_name.to_string(),
                    });
                }
            }
        }

        // --- Flatpak installation ---
        if let (Some(app_root), Some(app_id)) = (&var_app, k.flatpak_id) {
            let config_dir = app_root.join(app_id).join("config").join(k.config_subdir);
            if config_dir.is_dir() && flatpak_installed(app_id) {
                found.push(Browser {
                    id: format!("{} (flatpak)", native_id(k.config_subdir)),
                    display_name: format!("{} (Flatpak)", k.display_name),
                    kind: LaunchKind::Flatpak(app_id.to_string()),
                    config_dir,
                    icon_name: k.icon_name.to_string(),
                });
            }
        }
    }

    found
}

/// Build a stable id from a config subdir (`BraveSoftware/Brave-Browser` -> `brave-browser`).
fn native_id(config_subdir: &str) -> String {
    config_subdir
        .rsplit('/')
        .next()
        .unwrap_or(config_subdir)
        .to_lowercase()
}

/// Check whether a flatpak app id is installed. Best-effort: if the `flatpak`
/// CLI is missing we assume not installed.
fn flatpak_installed(app_id: &str) -> bool {
    std::process::Command::new("flatpak")
        .args(["info", app_id])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_id_strips_path_and_lowercases() {
        assert_eq!(native_id("chromium"), "chromium");
        assert_eq!(native_id("BraveSoftware/Brave-Browser"), "brave-browser");
        assert_eq!(native_id("google-chrome"), "google-chrome");
    }
}
