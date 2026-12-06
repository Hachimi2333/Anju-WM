//! Freedesktop `.desktop` application discovery, icon resolution, and detached launching.

use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};

use anju_protocol::DesktopAppEntry;
use freedesktop_desktop_entry::{default_paths, get_languages_from_env, Iter};
use tracing::{debug, info, warn};

use crate::error::ServiceError;

/// Compositor session environment passed to spawned desktop applications.
#[derive(Debug, Clone)]
pub struct LaunchEnv {
    pub wayland_display: String,
    pub x11_display: Option<String>,
    pub terminal_command: String,
}

impl Default for LaunchEnv {
    fn default() -> Self {
        Self {
            wayland_display: "wayland-0".to_string(),
            x11_display: None,
            terminal_command: "gnome-terminal".to_string(),
        }
    }
}

/// Scans standard XDG application directories (`/usr/share/applications`,
/// `~/.local/share/applications`, etc.) and returns visible applications sorted by name.
#[must_use]
pub fn scan_applications() -> Vec<DesktopAppEntry> {
    let locales = get_languages_from_env();
    let mut by_id: HashMap<String, DesktopAppEntry> = HashMap::new();

    // `default_paths()` yields user directories before system directories, so keep
    // the first valid entry seen for each desktop ID (standard XDG precedence).
    for entry in Iter::new(default_paths()).entries(Some(&locales)) {
        if entry.no_display() || entry.hidden() {
            continue;
        }
        if let Some(entry_type) = entry.type_() {
            if entry_type != "Application" {
                continue;
            }
        }

        let Some(name) = entry.name(&locales) else {
            continue;
        };
        let Some(raw_exec) = entry.exec() else {
            continue;
        };

        let sanitized_exec = sanitize_exec(raw_exec);
        if sanitized_exec.is_empty() {
            continue;
        }

        let id = entry.id().to_string();
        let dedup_key = id.to_ascii_lowercase();
        if by_id.contains_key(&dedup_key) {
            continue;
        }

        let icon_name = entry.icon().map(ToOwned::to_owned);
        let icon_path = icon_name.as_deref().and_then(resolve_icon_path);

        let categories = entry
            .categories()
            .map(|cats| cats.into_iter().map(ToOwned::to_owned).collect())
            .unwrap_or_default();

        by_id.insert(
            dedup_key,
            DesktopAppEntry {
                id,
                name: name.into_owned(),
                generic_name: entry.generic_name(&locales).map(|v| v.into_owned()),
                comment: entry.comment(&locales).map(|v| v.into_owned()),
                icon_path,
                icon_name,
                exec: sanitized_exec,
                categories,
                terminal: entry.terminal(),
            },
        );
    }

    let mut apps: Vec<DesktopAppEntry> = by_id.into_values().collect();
    apps.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    debug!(count = apps.len(), "scanned freedesktop applications");
    apps
}

/// Resolves a freedesktop icon name or filesystem path to a readable PNG or SVG file.
#[must_use]
pub fn resolve_icon_path(icon: &str) -> Option<String> {
    let trimmed = icon.trim();
    if trimmed.is_empty() {
        return None;
    }

    let direct = Path::new(trimmed);
    if direct.is_absolute() && direct.is_file() {
        return Some(trimmed.to_string());
    }

    for size in [48_u16, 64, 128, 32] {
        if let Some(found) = freedesktop_icons::lookup(trimmed).with_size(size).find() {
            if is_supported_icon_file(&found) {
                return Some(found.to_string_lossy().into_owned());
            }
        }
    }

    for theme in ["Adwaita", "Papirus", "hicolor"] {
        if let Some(found) = freedesktop_icons::lookup(trimmed)
            .with_theme(theme)
            .with_size(48)
            .find()
        {
            if is_supported_icon_file(&found) {
                return Some(found.to_string_lossy().into_owned());
            }
        }
    }

    None
}

fn is_supported_icon_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "svg" | "webp" | "jpg" | "jpeg")
    )
}

/// Strips freedesktop `.desktop` `Exec` field codes (`%u`, `%U`, `%f`, `%F`, `%i`,
/// `%c`, `%k`, etc.) and normalizes spacing while preserving quoted arguments.
#[must_use]
pub fn sanitize_exec(raw: &str) -> String {
    let tokens = split_command_line(raw);
    let mut cleaned = Vec::with_capacity(tokens.len());

    for token in tokens {
        let mut out = String::with_capacity(token.len());
        let mut chars = token.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '%' {
                match chars.peek().copied() {
                    Some('%') => {
                        chars.next();
                        out.push('%');
                    }
                    Some(
                        'f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'i' | 'c' | 'k' | 'v' | 'm',
                    ) => {
                        chars.next();
                    }
                    Some(_) | None => out.push('%'),
                }
            } else {
                out.push(ch);
            }
        }

        if !out.is_empty() {
            cleaned.push(quote_if_needed(&out));
        }
    }

    cleaned.join(" ")
}

/// Splits a sanitized command string into argv tokens respecting quotes and escapes.
#[must_use]
pub fn split_command_line(command: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut token_started = false;

    for ch in command.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            token_started = true;
            continue;
        }

        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                current.push(ch);
            }
            continue;
        }

        if in_double {
            match ch {
                '\\' => escaped = true,
                '"' => in_double = false,
                _ => current.push(ch),
            }
            continue;
        }

        match ch {
            '\\' => {
                escaped = true;
                token_started = true;
            }
            '\'' => {
                in_single = true;
                token_started = true;
            }
            '"' => {
                in_double = true;
                token_started = true;
            }
            c if c.is_whitespace() => {
                if token_started {
                    args.push(std::mem::take(&mut current));
                    token_started = false;
                }
            }
            _ => {
                current.push(ch);
                token_started = true;
            }
        }
    }

    if token_started {
        args.push(current);
    }

    args
}

fn quote_if_needed(token: &str) -> String {
    if token.chars().any(char::is_whitespace) {
        let escaped = token.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    } else {
        token.to_string()
    }
}

/// Launches a discovered [`DesktopAppEntry`] detached inside the Anju Wayland session.
pub fn spawn_desktop_app(entry: &DesktopAppEntry, env: &LaunchEnv) -> Result<(), ServiceError> {
    if entry.terminal {
        let wrapped = format!("{} -- {}", env.terminal_command, entry.exec);
        spawn_command(&wrapped, env)
    } else {
        spawn_command(&entry.exec, env)
    }
}

/// Launches an arbitrary command line detached with Anju Wayland/XWayland environment variables.
pub fn spawn_command(command: &str, env: &LaunchEnv) -> Result<(), ServiceError> {
    let args = split_command_line(command);
    let Some((program, rest)) = args.split_first() else {
        return Err(ServiceError::Launch {
            command: command.to_string(),
            reason: "empty command".to_string(),
        });
    };

    let mut cmd = Command::new(program);
    cmd.args(rest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env("WAYLAND_DISPLAY", &env.wayland_display)
        .env("XDG_CURRENT_DESKTOP", "Anju")
        .env("XDG_SESSION_TYPE", "wayland")
        .env("GDK_BACKEND", "wayland,x11")
        .env("QT_QPA_PLATFORM", "wayland;xcb")
        .env("MOZ_ENABLE_WAYLAND", "1");

    if let Some(display) = env.x11_display.as_deref() {
        cmd.env("DISPLAY", display);
    }

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: `libc::setsid()` is async-signal-safe and detaches the spawned
        // application into its own session before `exec`, preventing signals sent
        // to the compositor's process group from terminating user applications.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    let err = std::io::Error::last_os_error();
                    if err.raw_os_error() != Some(libc::EPERM) {
                        return Err(err);
                    }
                }
                Ok(())
            });
        }
    }

    match cmd.spawn() {
        Ok(child) => {
            info!(pid = child.id(), program = %program, "spawned detached desktop application");
            Ok(())
        }
        Err(err) => {
            warn!(program = %program, error = %err, "failed to spawn application");
            Err(ServiceError::Launch {
                command: command.to_string(),
                reason: err.to_string(),
            })
        }
    }
}

/// Resolves an application icon by matching against known desktop entries and icon themes.
#[must_use]
pub fn find_icon_for_app_id(app_id: &str, apps: &[DesktopAppEntry]) -> Option<String> {
    if app_id.is_empty() {
        return None;
    }
    let needle = app_id.to_ascii_lowercase();
    if let Some(entry) = apps.iter().find(|app| {
        app.id.eq_ignore_ascii_case(&needle)
            || app
                .id
                .rsplit('.')
                .next()
                .is_some_and(|suffix| suffix.eq_ignore_ascii_case(&needle))
    }) {
        if entry.icon_path.is_some() {
            return entry.icon_path.clone();
        }
    }

    resolve_icon_path(app_id).or_else(|| resolve_icon_path(&needle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_exec_strips_freedesktop_field_codes() {
        assert_eq!(sanitize_exec("/usr/bin/firefox %u"), "/usr/bin/firefox");
        assert_eq!(
            sanitize_exec("nautilus --new-window %U"),
            "nautilus --new-window"
        );
        assert_eq!(
            sanitize_exec("code --reuse-window %F %i %c %k"),
            "code --reuse-window"
        );
        assert_eq!(sanitize_exec("env FOO=100%% bar %f"), "env FOO=100% bar");
    }

    #[test]
    fn sanitize_exec_preserves_quoted_paths() {
        assert_eq!(
            sanitize_exec("\"/opt/My App/bin/app\" --open %U"),
            "\"/opt/My App/bin/app\" --open"
        );
    }

    #[test]
    fn split_command_line_handles_quotes_and_escapes() {
        let parts =
            split_command_line(r#"gnome-terminal --title "Anju Shell" -- bash -c 'echo hi'"#);
        assert_eq!(
            parts,
            vec![
                "gnome-terminal",
                "--title",
                "Anju Shell",
                "--",
                "bash",
                "-c",
                "echo hi"
            ]
        );
    }

    #[test]
    fn find_icon_matches_suffix_app_id() {
        let apps = vec![DesktopAppEntry {
            id: "org.gnome.Terminal".to_string(),
            name: "Terminal".to_string(),
            generic_name: None,
            comment: None,
            icon_path: Some("/usr/share/icons/terminal.svg".to_string()),
            icon_name: Some("utilities-terminal".to_string()),
            exec: "gnome-terminal".to_string(),
            categories: vec![],
            terminal: false,
        }];

        assert_eq!(
            find_icon_for_app_id("org.gnome.Terminal", &apps).as_deref(),
            Some("/usr/share/icons/terminal.svg")
        );
        assert_eq!(
            find_icon_for_app_id("terminal", &apps).as_deref(),
            Some("/usr/share/icons/terminal.svg")
        );
    }
}
