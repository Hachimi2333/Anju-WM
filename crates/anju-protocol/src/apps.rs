//! Application catalog entries and Start Screen tile layout models.

use serde::{Deserialize, Serialize};

/// Installed freedesktop `.desktop` application entry discovered by `anju-services`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopAppEntry {
    /// Desktop entry identifier (stem of `.desktop` filename, e.g. `org.gnome.Terminal`).
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub generic_name: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
    /// Resolved filesystem path to a PNG/SVG icon if available.
    #[serde(default)]
    pub icon_path: Option<String>,
    /// Original freedesktop icon name from the `.desktop` file.
    #[serde(default)]
    pub icon_name: Option<String>,
    /// Sanitized executable command line (field codes stripped).
    pub exec: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub terminal: bool,
}

/// Grid span of a Start Screen tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TileSize {
    Small,
    #[default]
    Medium,
    Wide,
}

/// Single pinned tile inside a Start Screen group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartTileItem {
    pub app_id: String,
    #[serde(default)]
    pub size: TileSize,
    #[serde(default)]
    pub custom_label: Option<String>,
}

/// Named group of tiles on the Full-Screen Start Screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartTileGroup {
    pub title: String,
    #[serde(default)]
    pub items: Vec<StartTileItem>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_app_entry_and_tiles_roundtrip() {
        let entry = DesktopAppEntry {
            id: "firefox".to_string(),
            name: "Firefox".to_string(),
            generic_name: Some("Web Browser".to_string()),
            comment: Some("Browse the World Wide Web".to_string()),
            icon_path: Some("/usr/share/icons/hicolor/128x128/apps/firefox.png".to_string()),
            icon_name: Some("firefox".to_string()),
            exec: "firefox".to_string(),
            categories: vec!["Network".to_string(), "WebBrowser".to_string()],
            terminal: false,
        };
        let encoded = serde_json::to_string(&entry).expect("serialize app entry");
        let decoded: DesktopAppEntry =
            serde_json::from_str(&encoded).expect("deserialize app entry");
        assert_eq!(entry, decoded);

        let group = StartTileGroup {
            title: "Essentials".to_string(),
            items: vec![
                StartTileItem {
                    app_id: "org.gnome.Terminal".to_string(),
                    size: TileSize::Wide,
                    custom_label: Some("Terminal".to_string()),
                },
                StartTileItem {
                    app_id: "firefox".to_string(),
                    size: TileSize::Medium,
                    custom_label: None,
                },
            ],
        };
        let encoded_group = serde_json::to_string(&group).expect("serialize tile group");
        let decoded_group: StartTileGroup =
            serde_json::from_str(&encoded_group).expect("deserialize tile group");
        assert_eq!(group, decoded_group);
    }
}
