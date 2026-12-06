//! Freedesktop `org.freedesktop.Notifications` D-Bus daemon implementation.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anju_protocol::{NotificationItem, NotificationUrgency};
use calloop::channel::Sender;
use tracing::{debug, info, warn};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::OwnedValue;
use zbus::{connection, interface, Connection};

use crate::apps::resolve_icon_path;
use crate::error::ServiceError;
use crate::ServiceEvent;

const NOTIFICATIONS_BUS_NAME: &str = "org.freedesktop.Notifications";
const NOTIFICATIONS_OBJECT_PATH: &str = "/org/freedesktop/Notifications";

/// Freedesktop specification close reason: dismissed by user.
pub const CLOSE_REASON_DISMISSED: u32 = 2;
/// Freedesktop specification close reason: closed by `CloseNotification` call.
pub const CLOSE_REASON_CLOSED_BY_CALL: u32 = 3;

/// Handle to the active `org.freedesktop.Notifications` D-Bus connection so the
/// compositor can emit `NotificationClosed` signals when users dismiss items.
#[derive(Clone)]
pub struct NotificationDaemonHandle {
    connection: Connection,
}

impl NotificationDaemonHandle {
    /// Emits `org.freedesktop.Notifications.NotificationClosed(id, reason)`.
    pub async fn emit_closed(&self, id: u32, reason: u32) {
        match self
            .connection
            .object_server()
            .interface::<_, NotificationsService>(NOTIFICATIONS_OBJECT_PATH)
            .await
        {
            Ok(iface_ref) => {
                if let Err(err) = NotificationsService::notification_closed(
                    iface_ref.signal_emitter(),
                    id,
                    reason,
                )
                .await
                {
                    warn!(id, error = %err, "failed to emit NotificationClosed signal");
                }
            }
            Err(err) => {
                warn!(id, error = %err, "failed to look up Notifications interface");
            }
        }
    }
}

struct NotificationsService {
    next_id: AtomicU32,
    event_tx: Sender<ServiceEvent>,
}

#[interface(name = "org.freedesktop.Notifications")]
impl NotificationsService {
    fn get_capabilities(&self) -> Vec<String> {
        vec![
            "body".to_string(),
            "icon-static".to_string(),
            "persistence".to_string(),
        ]
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "anju-wm".to_string(),
            "Anju Desktop".to_string(),
            env!("CARGO_PKG_VERSION").to_string(),
            "1.2".to_string(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        _actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id > 0 {
            replaces_id
        } else {
            self.next_id.fetch_add(1, Ordering::Relaxed)
        };

        let urgency = extract_urgency(&hints);
        let resolved_icon = if app_icon.trim().is_empty() {
            None
        } else {
            resolve_icon_path(&app_icon).or(Some(app_icon))
        };

        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));

        let item = NotificationItem {
            id,
            app_name: if app_name.trim().is_empty() {
                "System".to_string()
            } else {
                app_name
            },
            app_icon: resolved_icon,
            summary,
            body,
            urgency,
            timestamp_ms,
        };

        debug!(id, app = %item.app_name, summary = %item.summary, "received D-Bus notification");
        if let Err(err) = self.event_tx.send(ServiceEvent::NotificationReceived(item)) {
            warn!(id, error = %err, "failed to forward notification to compositor");
        }

        id
    }

    async fn close_notification(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        id: u32,
    ) -> zbus::fdo::Result<()> {
        debug!(id, "CloseNotification called over D-Bus");
        let _ = self.event_tx.send(ServiceEvent::NotificationDismissed(id));
        if let Err(err) = Self::notification_closed(&emitter, id, CLOSE_REASON_CLOSED_BY_CALL).await
        {
            warn!(id, error = %err, "failed to emit NotificationClosed signal");
        }
        Ok(())
    }

    #[zbus(signal)]
    async fn notification_closed(
        emitter: &SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;
}

/// Starts serving `org.freedesktop.Notifications` on the user's session D-Bus.
pub async fn start_notification_daemon(
    event_tx: Sender<ServiceEvent>,
) -> Result<NotificationDaemonHandle, ServiceError> {
    let service = NotificationsService {
        next_id: AtomicU32::new(1),
        event_tx,
    };

    let connection = connection::Builder::session()?
        .name(NOTIFICATIONS_BUS_NAME)?
        .serve_at(NOTIFICATIONS_OBJECT_PATH, service)?
        .build()
        .await?;

    info!("serving org.freedesktop.Notifications on session D-Bus");
    Ok(NotificationDaemonHandle { connection })
}

fn extract_urgency(hints: &HashMap<String, OwnedValue>) -> NotificationUrgency {
    let Some(val) = hints.get("urgency") else {
        return NotificationUrgency::Normal;
    };

    let raw = u8::try_from(val.clone())
        .ok()
        .or_else(|| {
            u32::try_from(val.clone())
                .ok()
                .and_then(|v| u8::try_from(v).ok())
        })
        .or_else(|| {
            i32::try_from(val.clone())
                .ok()
                .and_then(|v| u8::try_from(v).ok())
        });

    match raw {
        Some(0) => NotificationUrgency::Low,
        Some(2) => NotificationUrgency::Critical,
        _ => NotificationUrgency::Normal,
    }
}
