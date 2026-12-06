//! Session and system power management via `systemd-logind` D-Bus (`org.freedesktop.login1`).

use std::process::Command;

use anju_protocol::PowerAction;
use calloop::channel::Sender;
use tracing::{info, warn};
use zbus::{Connection, Proxy};

use crate::error::ServiceError;
use crate::ServiceEvent;

const LOGIN1_DEST: &str = "org.freedesktop.login1";
const LOGIN1_PATH: &str = "/org/freedesktop/login1";
const LOGIN1_IFACE: &str = "org.freedesktop.login1.Manager";

/// Executes a requested [`PowerAction`] using `systemd-logind` D-Bus (with `systemctl`
/// fallback), or signals graceful compositor termination for [`PowerAction::Logout`].
pub async fn execute_power_action(
    system_bus: Option<&Connection>,
    action: PowerAction,
    event_tx: &Sender<ServiceEvent>,
) -> Result<(), ServiceError> {
    match action {
        PowerAction::Logout => {
            info!("logout requested; signaling compositor shutdown");
            let _ = event_tx.send(ServiceEvent::LogoutRequested);
            Ok(())
        }
        PowerAction::Reboot => invoke_logind_or_systemctl(system_bus, "Reboot", "reboot").await,
        PowerAction::Shutdown => {
            invoke_logind_or_systemctl(system_bus, "PowerOff", "poweroff").await
        }
        PowerAction::Suspend => invoke_logind_or_systemctl(system_bus, "Suspend", "suspend").await,
    }
}

async fn invoke_logind_or_systemctl(
    system_bus: Option<&Connection>,
    dbus_method: &str,
    systemctl_arg: &str,
) -> Result<(), ServiceError> {
    if let Some(conn) = system_bus {
        match call_logind(conn, dbus_method).await {
            Ok(()) => {
                info!(
                    method = dbus_method,
                    "dispatched power action via systemd-logind"
                );
                return Ok(());
            }
            Err(err) => {
                warn!(
                    method = dbus_method,
                    error = %err,
                    "systemd-logind D-Bus call failed; falling back to systemctl"
                );
            }
        }
    }

    let status = Command::new("systemctl")
        .arg(systemctl_arg)
        .status()
        .map_err(|err| ServiceError::CommandFailed {
            program: "systemctl".to_string(),
            reason: err.to_string(),
        })?;

    if !status.success() {
        return Err(ServiceError::CommandFailed {
            program: "systemctl".to_string(),
            reason: format!("systemctl {systemctl_arg} exited with status {status}"),
        });
    }

    Ok(())
}

async fn call_logind(conn: &Connection, method: &str) -> zbus::Result<()> {
    let proxy = Proxy::new(conn, LOGIN1_DEST, LOGIN1_PATH, LOGIN1_IFACE).await?;
    proxy.call_method(method, &(false,)).await?;
    Ok(())
}
