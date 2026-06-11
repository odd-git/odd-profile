//! Parse Chromium's `Local State` file into a list of profiles.
//!
//! Chromium stores a registry of profiles in `<config>/Local State` as JSON,
//! under `profile.info_cache`. Each key is the on-disk profile directory
//! (e.g. `Profile 1`, `Default`) and the value carries the user-facing `name`
//! plus an `active_time` we use for recency sorting.

use crate::discovery::Browser;
use std::fs;

/// A single browser profile, ready to be launched.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    /// Id of the browser this profile belongs to.
    pub browser_id: String,
    /// On-disk directory key passed to `--profile-directory`, e.g. `Profile 1`.
    pub dir_key: String,
    /// Friendly display name, e.g. `Work`.
    pub name: String,
    /// Last-used timestamp (Chromium epoch seconds); 0.0 if unknown.
    pub active_time: f64,
    /// Profile accent color as (r, g, b), if Chromium recorded one.
    pub color: Option<(u8, u8, u8)>,
}

/// Decode a Chromium color, stored as a signed 32-bit ARGB integer, into RGB.
fn decode_argb(value: i64) -> (u8, u8, u8) {
    let argb = value as u32;
    let r = ((argb >> 16) & 0xFF) as u8;
    let g = ((argb >> 8) & 0xFF) as u8;
    let b = (argb & 0xFF) as u8;
    (r, g, b)
}

/// Load and parse all profiles for a browser from its `Local State` file.
pub fn load_profiles(browser: &Browser) -> Result<Vec<Profile>, ParseError> {
    let path = browser.config_dir.join("Local State");
    let raw = fs::read_to_string(&path).map_err(|e| ParseError::Io(path.clone(), e))?;
    let mut profiles = parse_local_state(&raw, &browser.id)?;
    // Most-recently-used first.
    profiles.sort_by(|a, b| b.active_time.total_cmp(&a.active_time));
    Ok(profiles)
}

/// Pure parser over `Local State` JSON content. Separated from IO for testing.
pub fn parse_local_state(content: &str, browser_id: &str) -> Result<Vec<Profile>, ParseError> {
    let root: serde_json::Value = serde_json::from_str(content).map_err(ParseError::Json)?;

    let cache = root
        .get("profile")
        .and_then(|p| p.get("info_cache"))
        .and_then(|c| c.as_object());

    let Some(cache) = cache else {
        // No profiles registered yet — not an error, just empty.
        return Ok(Vec::new());
    };

    let mut profiles = Vec::with_capacity(cache.len());
    for (dir_key, entry) in cache {
        let name = entry
            .get("name")
            .and_then(|n| n.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(dir_key)
            .to_string();
        let active_time = entry
            .get("active_time")
            .and_then(|t| t.as_f64())
            .unwrap_or(0.0);
        let color = entry
            .get("profile_highlight_color")
            .or_else(|| entry.get("default_avatar_fill_color"))
            .and_then(|c| c.as_i64())
            .map(decode_argb);

        profiles.push(Profile {
            browser_id: browser_id.to_string(),
            dir_key: dir_key.clone(),
            name,
            active_time,
            color,
        });
    }

    Ok(profiles)
}

/// Errors that can occur while loading profiles.
#[derive(Debug)]
pub enum ParseError {
    Io(std::path::PathBuf, std::io::Error),
    Json(serde_json::Error),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::Io(p, e) => write!(f, "reading {}: {e}", p.display()),
            ParseError::Json(e) => write!(f, "parsing Local State: {e}"),
        }
    }
}

impl std::error::Error for ParseError {}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "profile": {
            "info_cache": {
                "Profile 1": { "name": "Lab", "active_time": 1781122531.84, "profile_highlight_color": -14410706 },
                "Profile 2": { "name": "Work", "active_time": 1781181196.56 },
                "Default":   { "name": "",     "active_time": 0.0 }
            }
        }
    }"#;

    #[test]
    fn parses_names_and_sorts_by_recency() {
        let mut profiles = parse_local_state(SAMPLE, "chromium").unwrap();
        profiles.sort_by(|a, b| b.active_time.total_cmp(&a.active_time));
        assert_eq!(profiles.len(), 3);
        assert_eq!(profiles[0].name, "Work"); // most recent
        assert_eq!(profiles[0].dir_key, "Profile 2");
    }

    #[test]
    fn empty_name_falls_back_to_dir_key() {
        let profiles = parse_local_state(SAMPLE, "chromium").unwrap();
        let default = profiles.iter().find(|p| p.dir_key == "Default").unwrap();
        assert_eq!(default.name, "Default");
    }

    #[test]
    fn missing_info_cache_is_empty_not_error() {
        let profiles = parse_local_state(r#"{"profile":{}}"#, "x").unwrap();
        assert!(profiles.is_empty());
    }

    #[test]
    fn invalid_json_is_error() {
        assert!(parse_local_state("not json", "x").is_err());
    }

    #[test]
    fn decodes_argb_and_handles_missing_color() {
        let profiles = parse_local_state(SAMPLE, "chromium").unwrap();
        let lab = profiles.iter().find(|p| p.dir_key == "Profile 1").unwrap();
        // -14410706 (as u32 0xFF241C2E) -> rgb (36, 28, 46)
        assert_eq!(lab.color, Some((36, 28, 46)));
        let work = profiles.iter().find(|p| p.dir_key == "Profile 2").unwrap();
        assert_eq!(work.color, None);
    }
}
