//! User configuration schema persisted in `~/.config/anju/config.toml`.

use serde::{Deserialize, Serialize};

use crate::apps::{StartTileGroup, StartTileItem, TileSize};
use crate::system::ThemeMode;

/// Presentation density for taskbar application items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarItemStyle {
    #[default]
    Compact,
    Wide,
}

fn default_terminal_command() -> String {
    "gnome-terminal".to_string()
}

const fn default_output_scale() -> f64 {
    1.0
}

const fn default_workspace_count() -> usize {
    4
}

fn default_pinned_apps() -> Vec<String> {
    vec![
        "org.gnome.Terminal".to_string(),
        "firefox-esr".to_string(),
        "org.gnome.Nautilus".to_string(),
    ]
}

fn default_start_tile_groups() -> Vec<StartTileGroup> {
    vec![StartTileGroup {
        title: "Essentials".to_string(),
        items: vec![
            StartTileItem {
                app_id: "org.gnome.Terminal".to_string(),
                size: TileSize::Wide,
                custom_label: Some("Terminal".to_string()),
            },
            StartTileItem {
                app_id: "firefox-esr".to_string(),
                size: TileSize::Medium,
                custom_label: Some("Firefox".to_string()),
            },
            StartTileItem {
                app_id: "org.gnome.Nautilus".to_string(),
                size: TileSize::Medium,
                custom_label: Some("Files".to_string()),
            },
        ],
    }]
}

/// Complete persisted configuration for `anju-wm`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnjuConfig {
    #[serde(default)]
    pub theme_mode: ThemeMode,
    #[serde(default)]
    pub wallpaper_dark: Option<String>,
    #[serde(default)]
    pub wallpaper_light: Option<String>,
    #[serde(default)]
    pub taskbar_item_style: TaskbarItemStyle,
    #[serde(default = "default_pinned_apps")]
    pub pinned_apps: Vec<String>,
    #[serde(default = "default_start_tile_groups")]
    pub start_tile_groups: Vec<StartTileGroup>,
    #[serde(default = "default_terminal_command")]
    pub terminal_command: String,
    #[serde(default = "default_output_scale")]
    pub output_scale: f64,
    #[serde(default = "default_workspace_count")]
    pub workspace_count: usize,
}

impl Default for AnjuConfig {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            wallpaper_dark: None,
            wallpaper_light: None,
            taskbar_item_style: TaskbarItemStyle::Compact,
            pinned_apps: default_pinned_apps(),
            start_tile_groups: default_start_tile_groups(),
            terminal_command: default_terminal_command(),
            output_scale: default_output_scale(),
            workspace_count: default_workspace_count(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_toml_and_json_roundtrip() {
        let cfg = AnjuConfig::default();
        assert_eq!(cfg.theme_mode, ThemeMode::Dark);
        assert_eq!(cfg.terminal_command, "gnome-terminal");
        assert_eq!(cfg.pinned_apps.len(), 3);
        assert_eq!(cfg.start_tile_groups.len(), 1);

        let toml_text = toml::to_string_pretty(&cfg).expect("serialize default config to toml");
        let parsed_toml: AnjuConfig =
            toml::from_str(&toml_text).expect("deserialize config from toml");
        assert_eq!(cfg, parsed_toml);

        let json_text = serde_json::to_string(&cfg).expect("serialize default config to json");
        let parsed_json: AnjuConfig =
            serde_json::from_str(&json_text).expect("deserialize config from json");
        assert_eq!(cfg, parsed_json);
    }

    #[test]
    fn partial_toml_fills_defaults() {
        let minimal = r#"theme_mode = "light""#;
        let parsed: AnjuConfig = toml::from_str(minimal).expect("deserialize minimal toml");
        assert_eq!(parsed.theme_mode, ThemeMode::Light);
        assert_eq!(parsed.terminal_command, "gnome-terminal");
        assert_eq!(parsed.workspace_count, 4);
        assert_eq!(parsed.pinned_apps, default_pinned_apps());
    }
}
