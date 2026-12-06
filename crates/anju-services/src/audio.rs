//! PipeWire / WirePlumber default audio sink integration via `wpctl`.

use std::process::Command;

use anju_protocol::AudioState;
use tracing::{debug, warn};

use crate::error::ServiceError;

const DEFAULT_SINK: &str = "@DEFAULT_AUDIO_SINK@";
const MAX_VOLUME: f64 = 1.5;

/// Reads the current default audio sink volume, mute state, and display name via `wpctl`.
pub fn read_default_audio_state() -> Result<AudioState, ServiceError> {
    let output = Command::new("wpctl")
        .args(["get-volume", DEFAULT_SINK])
        .output()
        .map_err(|err| ServiceError::CommandFailed {
            program: "wpctl".to_string(),
            reason: err.to_string(),
        })?;

    if !output.status.success() {
        return Err(ServiceError::CommandFailed {
            program: "wpctl".to_string(),
            reason: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let (volume, muted) =
        parse_wpctl_volume(&stdout).ok_or_else(|| ServiceError::CommandFailed {
            program: "wpctl".to_string(),
            reason: format!("unexpected output: {}", stdout.trim()),
        })?;

    let sink_name = read_default_sink_name();
    Ok(AudioState {
        volume,
        muted,
        sink_name,
    })
}

/// Sets the default sink volume (`0.0..=1.5`) via `wpctl` and returns the updated state.
pub fn set_default_volume(volume: f64) -> Result<AudioState, ServiceError> {
    let clamped = if volume.is_finite() {
        volume.clamp(0.0, MAX_VOLUME)
    } else {
        0.0
    };
    let formatted = format!("{clamped:.2}");

    let status = Command::new("wpctl")
        .args(["set-volume", "-l", "1.5", DEFAULT_SINK, &formatted])
        .status()
        .map_err(|err| ServiceError::CommandFailed {
            program: "wpctl".to_string(),
            reason: err.to_string(),
        })?;

    if !status.success() {
        return Err(ServiceError::CommandFailed {
            program: "wpctl".to_string(),
            reason: format!("set-volume exited with status {status}"),
        });
    }

    debug!(volume = clamped, "updated PipeWire default sink volume");
    read_default_audio_state()
}

/// Toggles mute on the default PipeWire audio sink and returns the updated state.
pub fn toggle_default_mute() -> Result<AudioState, ServiceError> {
    let status = Command::new("wpctl")
        .args(["set-mute", DEFAULT_SINK, "toggle"])
        .status()
        .map_err(|err| ServiceError::CommandFailed {
            program: "wpctl".to_string(),
            reason: err.to_string(),
        })?;

    if !status.success() {
        return Err(ServiceError::CommandFailed {
            program: "wpctl".to_string(),
            reason: format!("set-mute exited with status {status}"),
        });
    }

    debug!("toggled PipeWire default sink mute");
    read_default_audio_state()
}

/// Parses `wpctl get-volume` stdout (e.g. `Volume: 0.75` or `Volume: 0.40 [MUTED]`).
#[must_use]
pub fn parse_wpctl_volume(output: &str) -> Option<(f64, bool)> {
    let line = output.lines().find(|l| !l.trim().is_empty())?.trim();
    let rest = line
        .strip_prefix("Volume:")
        .or_else(|| line.strip_prefix("volume:"))?
        .trim();

    let mut parts = rest.split_whitespace();
    let raw_value = parts.next()?;
    let volume: f64 = raw_value.parse().ok()?;
    if !volume.is_finite() || volume < 0.0 {
        return None;
    }

    let muted = parts.any(|token| token.eq_ignore_ascii_case("[MUTED]"));
    Some((volume.min(MAX_VOLUME), muted))
}

/// Parses `node.description` or `node.nick` from `wpctl inspect` output.
#[must_use]
pub fn parse_wpctl_sink_name(output: &str) -> Option<String> {
    for key in ["node.description", "node.nick", "device.description"] {
        for line in output.lines() {
            let trimmed = line.trim().trim_start_matches('*').trim();
            if let Some(rest) = trimmed.strip_prefix(key) {
                if let Some((_, value)) = rest.split_once('=') {
                    let unquoted = value.trim().trim_matches('"').trim();
                    if !unquoted.is_empty() {
                        return Some(unquoted.to_string());
                    }
                }
            }
        }
    }
    None
}

fn read_default_sink_name() -> Option<String> {
    let output = match Command::new("wpctl")
        .args(["inspect", DEFAULT_SINK])
        .output()
    {
        Ok(out) if out.status.success() => out,
        Ok(_) => return None,
        Err(err) => {
            warn!(error = %err, "failed to inspect default audio sink");
            return None;
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_wpctl_sink_name(&stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_wpctl_volume_handles_unmuted_and_muted() {
        assert_eq!(parse_wpctl_volume("Volume: 0.75\n"), Some((0.75, false)));
        assert_eq!(
            parse_wpctl_volume("Volume: 0.42 [MUTED]\n"),
            Some((0.42, true))
        );
        assert_eq!(parse_wpctl_volume("Volume: 1.00"), Some((1.0, false)));
        assert_eq!(parse_wpctl_volume("Volume: 2.00"), Some((1.5, false)));
        assert_eq!(parse_wpctl_volume("not a volume line"), None);
        assert_eq!(parse_wpctl_volume("Volume: -0.5"), None);
    }

    #[test]
    fn parse_wpctl_sink_name_extracts_description() {
        let sample = r#"
id 49, type PipeWire:Interface:Node
  * node.description = "Built-in Audio Analog Stereo"
  * node.name = "alsa_output.pci-0000_02_02.0.analog-stereo"
"#;
        assert_eq!(
            parse_wpctl_sink_name(sample).as_deref(),
            Some("Built-in Audio Analog Stereo")
        );
    }
}
