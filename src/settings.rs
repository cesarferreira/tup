use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::project::IconStyle;

#[derive(Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    icons: Icons,
    release_hints: bool,
    /// Days without a commit after which a settled tool is skipped; 0 syncs all.
    #[serde(skip_serializing_if = "Option::is_none")]
    hide_after_days: Option<u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            icons: Icons::On(true),
            release_hints: true,
            hide_after_days: None,
        }
    }
}

/// `icons = true | false` (the default style, or none) or
/// `icons = "emoji" | "nerd" | "none"`.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(untagged)]
enum Icons {
    On(bool),
    Style(SavedStyle),
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum SavedStyle {
    Emoji,
    Nerd,
    None,
}

impl Icons {
    fn style(self) -> IconStyle {
        match self {
            Self::Style(SavedStyle::Emoji) => IconStyle::Emoji,
            Self::On(true) | Self::Style(SavedStyle::Nerd) => IconStyle::Nerd,
            Self::On(false) | Self::Style(SavedStyle::None) => IconStyle::None,
        }
    }
}

pub const FEATURE_USAGE: &str =
    "expected `--feature icons <on|off|nerd|emoji>` or `--feature release-hints <on|off>`";

/// Save `--feature <name> <value>` and return the confirmation to print, or
/// `None` when the name or value isn't recognized.
pub fn set_feature(path: &Path, name: &str, value: &str) -> Result<Option<String>> {
    let mut settings = Settings::load(path)?;
    let message = match (name, value) {
        ("icons", "on") => {
            settings.icons = Icons::On(true);
            "Project icons on"
        }
        ("icons", "nerd") => {
            settings.icons = Icons::Style(SavedStyle::Nerd);
            "Project icons on (Nerd Font)"
        }
        ("icons", "emoji") => {
            settings.icons = Icons::Style(SavedStyle::Emoji);
            "Project icons on (emoji)"
        }
        ("icons", "off") => {
            settings.icons = Icons::On(false);
            "Project icons off"
        }
        ("release-hints", "on") => {
            settings.release_hints = true;
            "Release hints on"
        }
        ("release-hints", "off") => {
            settings.release_hints = false;
            "Release hints off"
        }
        _ => return Ok(None),
    };
    settings.save(path)?;
    Ok(Some(message.into()))
}

pub const DEFAULT_HIDE_AFTER_DAYS: u64 = 6;

impl Settings {
    fn load(path: &Path) -> Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(err) => return Err(err).with_context(|| format!("reading {}", path.display())),
        };
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    fn save(&self, path: &Path) -> Result<()> {
        let dir = path.parent().context("settings path has no directory")?;
        fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        // A unique temporary file keeps concurrent toggles and readers independent.
        let mut tmp = NamedTempFile::new_in(dir)
            .with_context(|| format!("creating a temporary file in {}", dir.display()))?;
        tmp.write_all(toml::to_string_pretty(self)?.as_bytes())
            .with_context(|| format!("writing {}", tmp.path().display()))?;
        tmp.persist(path)
            .with_context(|| format!("saving {}", path.display()))?;
        Ok(())
    }
}

pub fn icon_style(path: &Path, override_style: Option<IconStyle>) -> Result<IconStyle> {
    if let Some(style) = override_style {
        return Ok(style);
    }
    Ok(Settings::load(path)?.icons.style())
}

/// Whether sync ends with a line naming tools that have untagged commits.
pub fn release_hints(path: &Path) -> Result<bool> {
    Ok(Settings::load(path)?.release_hints)
}

/// How many days without a commit make a settled tool quiet. `None` when
/// skipping is off, either by `--all` or by `hide_after_days = 0`.
pub fn hide_after_days(path: &Path, all: bool) -> Result<Option<u64>> {
    if all {
        return Ok(None);
    }
    let days = Settings::load(path)?
        .hide_after_days
        .unwrap_or(DEFAULT_HIDE_AFTER_DAYS);
    Ok((days > 0).then_some(days))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_icon_style_takes_precedence_over_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        assert!(matches!(icon_style(&path, None).unwrap(), IconStyle::Nerd));

        fs::write(&path, "icons = false\n").unwrap();
        assert!(matches!(icon_style(&path, None).unwrap(), IconStyle::None));
        assert!(matches!(
            icon_style(&path, Some(IconStyle::Nerd)).unwrap(),
            IconStyle::Nerd
        ));
        assert!(matches!(icon_style(&path, None).unwrap(), IconStyle::None));
    }

    #[test]
    fn icon_styles_are_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        assert_eq!(
            set_feature(&path, "icons", "nerd").unwrap().as_deref(),
            Some("Project icons on (Nerd Font)")
        );
        assert!(matches!(icon_style(&path, None).unwrap(), IconStyle::Nerd));
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("icons = \"nerd\"")
        );

        assert_eq!(
            set_feature(&path, "icons", "emoji").unwrap().as_deref(),
            Some("Project icons on (emoji)")
        );
        assert!(matches!(icon_style(&path, None).unwrap(), IconStyle::Emoji));
        // `on` means the default style, as `icons = true` files always did.
        set_feature(&path, "icons", "on").unwrap().unwrap();
        assert!(matches!(icon_style(&path, None).unwrap(), IconStyle::Nerd));
        assert_eq!(set_feature(&path, "icons", "maybe").unwrap(), None);
        assert_eq!(set_feature(&path, "release-hints", "nerd").unwrap(), None);

        fs::write(&path, "icons = \"none\"\n").unwrap();
        assert!(matches!(icon_style(&path, None).unwrap(), IconStyle::None));
    }

    #[test]
    fn features_are_saved_independently() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        assert!(release_hints(&path).unwrap());

        set_feature(&path, "release-hints", "off").unwrap().unwrap();
        assert!(!release_hints(&path).unwrap());
        assert!(matches!(icon_style(&path, None).unwrap(), IconStyle::Nerd));

        // Settings files written before release hints existed keep the default.
        fs::write(&path, "icons = false\n").unwrap();
        assert!(release_hints(&path).unwrap());
    }

    #[test]
    fn skips_quiet_tools_after_six_days_unless_all_or_disabled() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        assert_eq!(hide_after_days(&path, false).unwrap(), Some(6));
        assert_eq!(hide_after_days(&path, true).unwrap(), None);

        fs::write(&path, "hide_after_days = 30\n").unwrap();
        assert_eq!(hide_after_days(&path, false).unwrap(), Some(30));
        set_feature(&path, "icons", "off").unwrap().unwrap();
        assert_eq!(hide_after_days(&path, false).unwrap(), Some(30));

        fs::write(&path, "hide_after_days = 0\n").unwrap();
        assert_eq!(hide_after_days(&path, false).unwrap(), None);
    }
}
