//! Launch a browser in a chosen profile, fully detached from this process.
//!
//! The browser must outlive odd-profile (which stays open for further
//! launches), so we:
//!   * null all stdio, and
//!   * put the child in its own process group (`process_group(0)`),
//! so closing odd-profile never signals or blocks on the browser.

use crate::discovery::{Browser, LaunchKind};
use crate::profile::Profile;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

/// Build the command that would launch `profile` in `browser`.
/// Returned as (program, args) so it can be inspected/tested without spawning.
pub fn build_command(browser: &Browser, profile: &Profile) -> (String, Vec<String>) {
    let profile_arg = format!("--profile-directory={}", profile.dir_key);
    match &browser.kind {
        LaunchKind::Native(path) => (path.display().to_string(), vec![profile_arg]),
        LaunchKind::Flatpak(app_id) => (
            "flatpak".to_string(),
            vec!["run".to_string(), app_id.clone(), profile_arg],
        ),
    }
}

/// Spawn the browser detached. Returns once the child is spawned; we never wait.
pub fn launch(browser: &Browser, profile: &Profile) -> std::io::Result<()> {
    let (program, args) = build_command(browser, profile);

    Command::new(&program)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0) // detach from odd-profile's process group
        .spawn()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::Browser;
    use std::path::PathBuf;

    fn profile() -> Profile {
        Profile {
            browser_id: "chromium".into(),
            dir_key: "Profile 2".into(),
            name: "Work".into(),
            active_time: 0.0,
            color: None,
        }
    }

    #[test]
    fn native_command_uses_profile_directory_flag() {
        let b = Browser {
            id: "chromium".into(),
            display_name: "Chromium".into(),
            kind: LaunchKind::Native(PathBuf::from("/usr/bin/chromium-browser")),
            config_dir: PathBuf::from("/x"),
            icon_name: "chromium".into(),
        };
        let (prog, args) = build_command(&b, &profile());
        assert_eq!(prog, "/usr/bin/chromium-browser");
        assert_eq!(args, vec!["--profile-directory=Profile 2"]);
    }

    #[test]
    fn flatpak_command_wraps_in_flatpak_run() {
        let b = Browser {
            id: "brave (flatpak)".into(),
            display_name: "Brave (Flatpak)".into(),
            kind: LaunchKind::Flatpak("com.brave.Browser".into()),
            config_dir: PathBuf::from("/x"),
            icon_name: "brave-browser".into(),
        };
        let (prog, args) = build_command(&b, &profile());
        assert_eq!(prog, "flatpak");
        assert_eq!(
            args,
            vec!["run", "com.brave.Browser", "--profile-directory=Profile 2"]
        );
    }
}
