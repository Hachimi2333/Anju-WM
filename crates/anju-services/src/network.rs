//! NetworkManager status and control via `zbus` D-Bus with graceful `nmcli` fallback.

use std::process::Command;

use anju_protocol::{NetworkKind, NetworkState};
use tracing::{debug, warn};
use zbus::zvariant::OwnedObjectPath;
use zbus::{Connection, Proxy};

use crate::error::ServiceError;

const NM_DEST: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const NM_IFACE: &str = "org.freedesktop.NetworkManager";
const NM_ACTIVE_CONN_IFACE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const NM_DEVICE_IFACE: &str = "org.freedesktop.NetworkManager.Device";
const NM_WIRELESS_IFACE: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const NM_AP_IFACE: &str = "org.freedesktop.NetworkManager.AccessPoint";

/// NetworkManager device type constants from `NMDeviceType`.
const NM_DEVICE_TYPE_ETHERNET: u32 = 1;
const NM_DEVICE_TYPE_WIFI: u32 = 2;

/// Queries the current [`NetworkState`] over system D-Bus, falling back to `nmcli`.
pub async fn read_network_state(system_bus: Option<&Connection>) -> NetworkState {
    if let Some(conn) = system_bus {
        match read_network_state_dbus(conn).await {
            Ok(state) => return state,
            Err(err) => {
                debug!(error = %err, "NetworkManager D-Bus query failed; falling back to nmcli");
            }
        }
    }

    read_network_state_nmcli()
}

/// Enables or disables NetworkManager networking via D-Bus with `nmcli` fallback.
pub async fn set_networking_enabled(
    system_bus: Option<&Connection>,
    enabled: bool,
) -> Result<NetworkState, ServiceError> {
    let mut dbus_succeeded = false;
    if let Some(conn) = system_bus {
        match set_networking_enabled_dbus(conn, enabled).await {
            Ok(()) => {
                dbus_succeeded = true;
            }
            Err(err) => {
                warn!(
                    enabled,
                    error = %err,
                    "NetworkManager D-Bus Enable() failed; trying nmcli"
                );
            }
        }
    }

    if !dbus_succeeded {
        let arg = if enabled { "on" } else { "off" };
        let status = Command::new("nmcli")
            .args(["networking", arg])
            .status()
            .map_err(|err| ServiceError::CommandFailed {
                program: "nmcli".to_string(),
                reason: err.to_string(),
            })?;
        if !status.success() {
            return Err(ServiceError::CommandFailed {
                program: "nmcli".to_string(),
                reason: format!("nmcli networking {arg} exited with status {status}"),
            });
        }
    }

    Ok(read_network_state(system_bus).await)
}

async fn set_networking_enabled_dbus(conn: &Connection, enabled: bool) -> zbus::Result<()> {
    let proxy = Proxy::new(conn, NM_DEST, NM_PATH, NM_IFACE).await?;
    proxy.call_method("Enable", &(enabled,)).await?;
    Ok(())
}

async fn read_network_state_dbus(conn: &Connection) -> zbus::Result<NetworkState> {
    let nm = Proxy::new(conn, NM_DEST, NM_PATH, NM_IFACE).await?;
    let enabled: bool = nm.get_property("NetworkingEnabled").await.unwrap_or(false);
    let primary_path: OwnedObjectPath = nm.get_property("PrimaryConnection").await?;

    if !enabled || primary_path.as_str() == "/" {
        return Ok(NetworkState {
            enabled,
            connected: false,
            kind: NetworkKind::Disconnected,
            ssid: None,
            device_name: None,
            signal_strength: None,
        });
    }

    let active_conn =
        Proxy::new(conn, NM_DEST, primary_path.as_str(), NM_ACTIVE_CONN_IFACE).await?;
    let conn_id: Option<String> = active_conn.get_property("Id").await.ok();
    let devices: Vec<OwnedObjectPath> = active_conn
        .get_property("Devices")
        .await
        .unwrap_or_default();

    let Some(device_path) = devices.first() else {
        return Ok(NetworkState {
            enabled,
            connected: true,
            kind: NetworkKind::Other,
            ssid: conn_id,
            device_name: None,
            signal_strength: None,
        });
    };

    let dev = Proxy::new(conn, NM_DEST, device_path.as_str(), NM_DEVICE_IFACE).await?;
    let device_type: u32 = dev.get_property("DeviceType").await.unwrap_or(0);
    let device_name: Option<String> = dev.get_property("Interface").await.ok();

    let (kind, ssid, signal_strength) = match device_type {
        NM_DEVICE_TYPE_ETHERNET => (NetworkKind::Ethernet, None, None),
        NM_DEVICE_TYPE_WIFI => {
            let (ap_ssid, strength) = read_wifi_ap_dbus(conn, device_path.as_str()).await;
            (NetworkKind::Wifi, ap_ssid.or(conn_id), strength)
        }
        _ => (NetworkKind::Other, conn_id, None),
    };

    Ok(NetworkState {
        enabled,
        connected: true,
        kind,
        ssid,
        device_name,
        signal_strength,
    })
}

async fn read_wifi_ap_dbus(conn: &Connection, device_path: &str) -> (Option<String>, Option<u8>) {
    let Ok(wireless) = Proxy::new(conn, NM_DEST, device_path, NM_WIRELESS_IFACE).await else {
        return (None, None);
    };
    let Ok(ap_path) = wireless
        .get_property::<OwnedObjectPath>("ActiveAccessPoint")
        .await
    else {
        return (None, None);
    };
    if ap_path.as_str() == "/" {
        return (None, None);
    }

    let Ok(ap) = Proxy::new(conn, NM_DEST, ap_path.as_str(), NM_AP_IFACE).await else {
        return (None, None);
    };
    let ssid = ap
        .get_property::<Vec<u8>>("Ssid")
        .await
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .filter(|s| !s.is_empty());
    let strength = ap.get_property::<u8>("Strength").await.ok();
    (ssid, strength)
}

fn read_network_state_nmcli() -> NetworkState {
    let enabled = Command::new("nmcli")
        .args(["networking"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .trim()
                .eq_ignore_ascii_case("enabled")
        })
        .unwrap_or(false);

    if !enabled {
        return NetworkState {
            enabled: false,
            connected: false,
            kind: NetworkKind::Disconnected,
            ssid: None,
            device_name: None,
            signal_strength: None,
        };
    }

    let dev_out = Command::new("nmcli")
        .args(["-t", "-f", "TYPE,STATE,CONNECTION,DEVICE", "dev", "status"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default();

    let mut state = parse_nmcli_device_status(enabled, &dev_out);

    if state.kind == NetworkKind::Wifi && state.connected {
        if let Ok(out) = Command::new("nmcli")
            .args(["-t", "-f", "ACTIVE,SSID,SIGNAL", "dev", "wifi"])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some((ssid, signal)) = parse_nmcli_wifi(&text) {
                    if !ssid.is_empty() {
                        state.ssid = Some(ssid);
                    }
                    state.signal_strength = signal;
                }
            }
        }
    }

    state
}

/// Parses terse `nmcli -t -f TYPE,STATE,CONNECTION,DEVICE dev status` output.
#[must_use]
pub fn parse_nmcli_device_status(enabled: bool, output: &str) -> NetworkState {
    let mut best: Option<NetworkState> = None;

    for line in output.lines() {
        let parts: Vec<&str> = line.splitn(4, ':').collect();
        if parts.len() < 4 {
            continue;
        }
        let (dev_type, dev_state, conn_name, device) = (parts[0], parts[1], parts[2], parts[3]);
        if !dev_state.starts_with("connected") {
            continue;
        }

        let kind = match dev_type {
            "ethernet" => NetworkKind::Ethernet,
            "wifi" => NetworkKind::Wifi,
            "loopback" => continue,
            _ => NetworkKind::Other,
        };

        let candidate = NetworkState {
            enabled,
            connected: true,
            kind,
            ssid: if kind == NetworkKind::Wifi && !conn_name.is_empty() && conn_name != "--" {
                Some(conn_name.to_string())
            } else {
                None
            },
            device_name: (!device.is_empty() && device != "--").then(|| device.to_string()),
            signal_strength: None,
        };

        // Prefer Ethernet over Wi-Fi over Other when multiple interfaces are connected.
        let prefer = match &best {
            None => true,
            Some(prev) => kind_priority(candidate.kind) > kind_priority(prev.kind),
        };
        if prefer {
            best = Some(candidate);
        }
    }

    best.unwrap_or(NetworkState {
        enabled,
        connected: false,
        kind: NetworkKind::Disconnected,
        ssid: None,
        device_name: None,
        signal_strength: None,
    })
}

/// Parses terse `nmcli -t -f ACTIVE,SSID,SIGNAL dev wifi` output for the active AP.
#[must_use]
pub fn parse_nmcli_wifi(output: &str) -> Option<(String, Option<u8>)> {
    for line in output.lines() {
        let mut parts = line.splitn(3, ':');
        let active = parts.next()?;
        let ssid = parts.next()?;
        let signal = parts.next().and_then(|s| s.trim().parse::<u8>().ok());
        if active.eq_ignore_ascii_case("yes") {
            return Some((ssid.to_string(), signal));
        }
    }
    None
}

const fn kind_priority(kind: NetworkKind) -> u8 {
    match kind {
        NetworkKind::Ethernet => 3,
        NetworkKind::Wifi => 2,
        NetworkKind::Other => 1,
        NetworkKind::Disconnected => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_nmcli_prefers_ethernet_and_ignores_loopback() {
        let sample = "\
loopback:connected (externally):lo:lo
wifi:disconnected:--:wlan0
ethernet:connected:Wired connection 1:ens33
";
        let state = parse_nmcli_device_status(true, sample);
        assert!(state.enabled);
        assert!(state.connected);
        assert_eq!(state.kind, NetworkKind::Ethernet);
        assert_eq!(state.device_name.as_deref(), Some("ens33"));
        assert_eq!(state.ssid, None);
    }

    #[test]
    fn parse_nmcli_wifi_active_entry() {
        let sample = "\
no:GuestWiFi:40
yes:AnjuStudio5G:88
";
        assert_eq!(
            parse_nmcli_wifi(sample),
            Some(("AnjuStudio5G".to_string(), Some(88)))
        );
    }
}
