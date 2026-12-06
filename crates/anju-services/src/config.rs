//! Loading, initialization, and atomic persistence for `~/.config/anju/config.toml`.

use std::fs;
use std::path::{Path, PathBuf};

use anju_protocol::AnjuConfig;
use tracing::{info, warn};

use crate::error::ServiceError;

/// System-wide default configuration installed by `scripts/vm-install.sh`.
pub const SYSTEM_DEFAULT_CONFIG_PATH: &str = "/usr/local/share/anju-wm/default-config.toml";

/// Returns the user's canonical configuration path (`~/.config/anju/config.toml`).
#[must_use]
pub fn default_config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from(".config"))
        .join("anju")
        .join("config.toml")
}

/// Strictly loads and parses an [`AnjuConfig`] from `path`.
pub fn load_config(path: &Path) -> Result<AnjuConfig, ServiceError> {
    let raw = fs::read_to_string(path).map_err(|source| ServiceError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    toml::from_str(&raw).map_err(|source| ServiceError::ConfigParse {
        path: path.to_path_buf(),
        source,
    })
}

/// Loads [`AnjuConfig`] from `path`, automatically initializing it when absent.
///
/// Initialization checks `/usr/local/share/anju-wm/default-config.toml` first and
/// falls back to [`AnjuConfig::default()`]. If an existing file fails to parse, a
/// warning is logged and defaults are returned without overwriting the user's file.
pub fn load_or_init_config(path: &Path) -> Result<AnjuConfig, ServiceError> {
    load_or_init_config_with_template(path, Path::new(SYSTEM_DEFAULT_CONFIG_PATH))
}

/// Internal testable helper allowing a custom system default template path.
fn load_or_init_config_with_template(
    path: &Path,
    system_template: &Path,
) -> Result<AnjuConfig, ServiceError> {
    if path.exists() {
        match load_config(path) {
            Ok(config) => return Ok(config),
            Err(err) => {
                warn!(
                    path = %path.display(),
                    error = %err,
                    "invalid config.toml; falling back to defaults without overwriting user file"
                );
                return Ok(AnjuConfig::default());
            }
        }
    }

    let initial = if system_template.exists() {
        match load_config(system_template) {
            Ok(cfg) => {
                info!(
                    template = %system_template.display(),
                    dest = %path.display(),
                    "initializing user config from system default template"
                );
                cfg
            }
            Err(err) => {
                warn!(
                    template = %system_template.display(),
                    error = %err,
                    "system default config template invalid; using built-in defaults"
                );
                AnjuConfig::default()
            }
        }
    } else {
        info!(
            dest = %path.display(),
            "initializing user config from built-in defaults"
        );
        AnjuConfig::default()
    };

    if let Err(err) = save_config(path, &initial) {
        warn!(
            path = %path.display(),
            error = %err,
            "failed to persist newly initialized config.toml"
        );
    }

    Ok(initial)
}

/// Atomically persists `config` as pretty-printed TOML to `path`.
pub fn save_config(path: &Path, config: &AnjuConfig) -> Result<(), ServiceError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|source| ServiceError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
    }

    let encoded = toml::to_string_pretty(config)?;
    let tmp_path = path.with_extension("toml.tmp");
    fs::write(&tmp_path, encoded).map_err(|source| ServiceError::Io {
        path: tmp_path.clone(),
        source,
    })?;
    fs::rename(&tmp_path, path).map_err(|source| ServiceError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use anju_protocol::{TaskbarItemStyle, ThemeMode};

    use super::*;

    fn unique_test_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!(
            "anju-services-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn load_or_init_creates_default_config_and_roundtrips() {
        let dir = unique_test_dir("roundtrip");
        let cfg_path = dir.join("nested").join("config.toml");
        let missing_template = dir.join("does-not-exist.toml");

        let loaded = load_or_init_config_with_template(&cfg_path, &missing_template)
            .expect("initialize config");
        assert_eq!(loaded, AnjuConfig::default());
        assert!(cfg_path.exists());

        let mut modified = loaded;
        modified.theme_mode = ThemeMode::Light;
        modified.taskbar_item_style = TaskbarItemStyle::Wide;
        modified.terminal_command = "alacritty".to_string();

        save_config(&cfg_path, &modified).expect("save modified config");
        let reloaded = load_config(&cfg_path).expect("reload config");
        assert_eq!(reloaded, modified);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_or_init_copies_system_template_when_present() {
        let dir = unique_test_dir("template");
        let template_path = dir.join("default-config.toml");
        let cfg_path = dir.join("user-config.toml");

        let template = AnjuConfig {
            theme_mode: ThemeMode::Light,
            workspace_count: 6,
            ..AnjuConfig::default()
        };
        save_config(&template_path, &template).expect("write template");

        let loaded = load_or_init_config_with_template(&cfg_path, &template_path)
            .expect("init from template");
        assert_eq!(loaded.theme_mode, ThemeMode::Light);
        assert_eq!(loaded.workspace_count, 6);
        assert!(cfg_path.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_config_falls_back_without_clobbering_file() {
        let dir = unique_test_dir("malformed");
        let cfg_path = dir.join("broken.toml");
        let broken_content = "theme_mode = [unclosed";
        fs::write(&cfg_path, broken_content).expect("write malformed file");

        let loaded = load_or_init_config_with_template(&cfg_path, Path::new("/nonexistent"))
            .expect("fallback to default");
        assert_eq!(loaded, AnjuConfig::default());
        assert_eq!(
            fs::read_to_string(&cfg_path).expect("read preserved broken file"),
            broken_content
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
