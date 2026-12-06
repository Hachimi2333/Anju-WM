//! Linux desktop system services for `anju-wm`.
//!
//! Coordinates `.desktop` application discovery, PipeWire audio control via `wpctl`,
//! NetworkManager integration, the `org.freedesktop.Notifications` D-Bus daemon,
//! `systemd-logind` power management, and `~/.config/anju/config.toml` persistence.

pub mod apps;
pub mod audio;
pub mod config;
pub mod error;
pub mod network;
pub mod notifications;
pub mod power;

use std::sync::{Arc, RwLock};
use std::time::Duration;

use anju_protocol::{AudioState, DesktopAppEntry, NetworkState, NotificationItem, PowerAction};
use calloop::channel::Sender;
use tokio::runtime::{Builder as TokioBuilder, Runtime};
use tokio::sync::oneshot;
use tracing::{debug, warn};
use zbus::Connection;

use crate::apps::LaunchEnv;
use crate::error::ServiceError;
use crate::notifications::{
    start_notification_daemon, NotificationDaemonHandle, CLOSE_REASON_DISMISSED,
};

/// Asynchronous events pushed by Linux system services into the compositor's `calloop`.
#[derive(Debug, Clone)]
pub enum ServiceEvent {
    AppsUpdated(Vec<DesktopAppEntry>),
    AudioUpdated(AudioState),
    NetworkUpdated(NetworkState),
    NotificationReceived(NotificationItem),
    NotificationDismissed(u32),
    LogoutRequested,
}

/// Manages background system integrations on a dedicated lightweight Tokio runtime.
pub struct ServiceManager {
    runtime: Runtime,
    event_tx: Sender<ServiceEvent>,
    system_bus: Arc<RwLock<Option<Connection>>>,
    notifications: Arc<RwLock<Option<NotificationDaemonHandle>>>,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

impl ServiceManager {
    /// Starts the background service runtime, D-Bus notification daemon, and telemetry watchers.
    pub fn start(event_tx: Sender<ServiceEvent>) -> Result<Self, ServiceError> {
        let runtime = TokioBuilder::new_multi_thread()
            .worker_threads(2)
            .thread_name("anju-services")
            .enable_all()
            .build()
            .map_err(|err| ServiceError::RuntimeInit(err.to_string()))?;

        let system_bus = Arc::new(RwLock::new(None));
        let notifications = Arc::new(RwLock::new(None));
        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();

        let bus_slot = Arc::clone(&system_bus);
        let notif_slot = Arc::clone(&notifications);
        let tx = event_tx.clone();

        runtime.spawn(async move {
            match Connection::system().await {
                Ok(conn) => {
                    if let Ok(mut guard) = bus_slot.write() {
                        *guard = Some(conn);
                    }
                }
                Err(err) => {
                    warn!(error = %err, "unable to connect to system D-Bus; using CLI fallbacks");
                }
            }

            match start_notification_daemon(tx.clone()).await {
                Ok(handle) => {
                    if let Ok(mut guard) = notif_slot.write() {
                        *guard = Some(handle);
                    }
                }
                Err(err) => {
                    warn!(
                        error = %err,
                        "could not acquire org.freedesktop.Notifications on session D-Bus"
                    );
                }
            }

            // Initial snapshots
            let mut last_audio: Option<AudioState> = None;

            if let Ok(Ok(audio_state)) =
                tokio::task::spawn_blocking(audio::read_default_audio_state).await
            {
                let _ = tx.send(ServiceEvent::AudioUpdated(audio_state.clone()));
                last_audio = Some(audio_state);
            }

            let conn_clone = bus_slot.read().ok().and_then(|g| g.clone());
            let net_state = network::read_network_state(conn_clone.as_ref()).await;
            let _ = tx.send(ServiceEvent::NetworkUpdated(net_state.clone()));
            let mut last_network = Some(net_state);

            let mut poll = tokio::time::interval(Duration::from_millis(1500));
            poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        debug!("anju-services background monitor stopping");
                        break;
                    }
                    _ = poll.tick() => {
                        if let Ok(Ok(audio_state)) =
                            tokio::task::spawn_blocking(audio::read_default_audio_state).await
                        {
                            if last_audio.as_ref() != Some(&audio_state) {
                                let _ = tx.send(ServiceEvent::AudioUpdated(audio_state.clone()));
                                last_audio = Some(audio_state);
                            }
                        }

                        let conn_now = bus_slot.read().ok().and_then(|g| g.clone());
                        let net_state = network::read_network_state(conn_now.as_ref()).await;
                        if last_network.as_ref() != Some(&net_state) {
                            let _ = tx.send(ServiceEvent::NetworkUpdated(net_state.clone()));
                            last_network = Some(net_state);
                        }
                    }
                }
            }
        });

        Ok(Self {
            runtime,
            event_tx,
            system_bus,
            notifications,
            shutdown_tx: Some(shutdown_tx),
        })
    }

    /// Scans `.desktop` applications on a background blocking thread and emits `AppsUpdated`.
    pub fn refresh_applications(&self) {
        let tx = self.event_tx.clone();
        self.runtime.spawn_blocking(move || {
            let apps = apps::scan_applications();
            let _ = tx.send(ServiceEvent::AppsUpdated(apps));
        });
    }

    /// Launches a `.desktop` application entry asynchronously.
    pub fn launch_desktop_app(&self, entry: DesktopAppEntry, env: LaunchEnv) {
        self.runtime.spawn_blocking(move || {
            if let Err(err) = apps::spawn_desktop_app(&entry, &env) {
                warn!(app_id = %entry.id, error = %err, "desktop app launch failed");
            }
        });
    }

    /// Launches a raw command asynchronously.
    pub fn launch_command(&self, command: String, env: LaunchEnv) {
        self.runtime.spawn_blocking(move || {
            if let Err(err) = apps::spawn_command(&command, &env) {
                warn!(command = %command, error = %err, "command launch failed");
            }
        });
    }

    /// Sets the PipeWire default sink volume asynchronously and emits the refreshed state.
    pub fn set_volume(&self, volume: f64) {
        let tx = self.event_tx.clone();
        self.runtime
            .spawn_blocking(move || match audio::set_default_volume(volume) {
                Ok(state) => {
                    let _ = tx.send(ServiceEvent::AudioUpdated(state));
                }
                Err(err) => {
                    warn!(volume, error = %err, "failed to set PipeWire volume");
                }
            });
    }

    /// Toggles PipeWire default sink mute asynchronously and emits the refreshed state.
    pub fn toggle_mute(&self) {
        let tx = self.event_tx.clone();
        self.runtime
            .spawn_blocking(move || match audio::toggle_default_mute() {
                Ok(state) => {
                    let _ = tx.send(ServiceEvent::AudioUpdated(state));
                }
                Err(err) => {
                    warn!(error = %err, "failed to toggle PipeWire mute");
                }
            });
    }

    /// Enables or disables networking asynchronously and emits the refreshed [`NetworkState`].
    pub fn set_network_enabled(&self, enabled: bool) {
        let tx = self.event_tx.clone();
        let bus = self.system_bus.read().ok().and_then(|g| g.clone());
        self.runtime.spawn(async move {
            match network::set_networking_enabled(bus.as_ref(), enabled).await {
                Ok(state) => {
                    let _ = tx.send(ServiceEvent::NetworkUpdated(state));
                }
                Err(err) => {
                    warn!(enabled, error = %err, "failed to toggle NetworkManager state");
                }
            }
        });
    }

    /// Emits `NotificationClosed(id, DISMISSED)` over D-Bus if the notification daemon is active.
    pub fn notify_dismissed(&self, id: u32) {
        let handle = self.notifications.read().ok().and_then(|g| g.clone());
        if let Some(daemon) = handle {
            self.runtime.spawn(async move {
                daemon.emit_closed(id, CLOSE_REASON_DISMISSED).await;
            });
        }
    }

    /// Dispatches a session/system power action (`Logout`, `Suspend`, `Reboot`, `Shutdown`).
    pub fn execute_power_action(&self, action: PowerAction) {
        let tx = self.event_tx.clone();
        let bus = self.system_bus.read().ok().and_then(|g| g.clone());
        self.runtime.spawn(async move {
            if let Err(err) = power::execute_power_action(bus.as_ref(), action, &tx).await {
                warn!(action = ?action, error = %err, "power action failed");
            }
        });
    }
}

impl Drop for ServiceManager {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}
