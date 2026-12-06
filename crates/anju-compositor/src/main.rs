//! Entry point for `anju-wm` — a single-process Rust + Smithay 0.7 + embedded
//! `libflutter_engine.so` stacking Wayland compositor and desktop environment.

mod backend;
mod bridge;
mod input;
mod state;
mod wayland;
mod wm;

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anju_services::config::{default_config_path, load_or_init_config};
use anyhow::{anyhow, Context, Result};
use clap::{Parser, ValueEnum};
use tracing::{info, warn};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::EnvFilter;

use crate::backend::{BackendChoice, BackendOptions, BundlePaths};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliBackend {
    Auto,
    Drm,
    Winit,
}

impl From<CliBackend> for BackendChoice {
    fn from(value: CliBackend) -> Self {
        match value {
            CliBackend::Auto => Self::Auto,
            CliBackend::Drm => Self::Drm,
            CliBackend::Winit => Self::Winit,
        }
    }
}

/// Anju Desktop — Stacking Wayland Window Manager & Embedded Flutter Desktop Shell.
#[derive(Debug, Parser)]
#[command(name = "anju-wm", version, about)]
struct CliArgs {
    /// Display backend to use (`auto` selects Winit inside an existing session, DRM on TTY/GDM3).
    #[arg(long, value_enum, default_value_t = CliBackend::Auto)]
    backend: CliBackend,

    /// Path to the Flutter bundle directory containing `flutter_assets/`, `icudtl.dat`, and optional `libapp.so`.
    #[arg(long)]
    bundle: Option<PathBuf>,

    /// Path to `config.toml` (defaults to `~/.config/anju/config.toml`).
    #[arg(long)]
    config: Option<PathBuf>,

    /// Capture a PNG screenshot of the rendered Flutter desktop after startup and exit (Winit test mode).
    #[arg(long)]
    screenshot: Option<PathBuf>,

    /// Milliseconds to wait after Flutter's first rendered frame before capturing `--screenshot`.
    #[arg(long, default_value_t = 1500)]
    screenshot_delay_ms: u64,

    /// Initial logical window width in nested Winit mode.
    #[arg(long, default_value_t = 1280)]
    width: i32,

    /// Initial logical window height in nested Winit mode.
    #[arg(long, default_value_t = 800)]
    height: i32,
}

fn main() -> Result<()> {
    let args = CliArgs::parse();
    init_logging();
    init_session_environment();

    let config_path = args.config.unwrap_or_else(default_config_path);
    let config = load_or_init_config(&config_path)
        .with_context(|| format!("failed to load config at {}", config_path.display()))?;

    let bundle = resolve_bundle_paths(args.bundle.as_deref())?;
    info!(
        assets = %bundle.assets_path.display(),
        icu = %bundle.icu_data_path.display(),
        aot = ?bundle.aot_elf_path,
        config = %config_path.display(),
        "starting anju-wm"
    );

    let chosen_backend = match BackendChoice::from(args.backend) {
        BackendChoice::Auto => {
            if env::var_os("WAYLAND_DISPLAY").is_some() || env::var_os("DISPLAY").is_some() {
                BackendChoice::Winit
            } else {
                BackendChoice::Drm
            }
        }
        explicit => explicit,
    };

    let options = BackendOptions {
        bundle,
        config_path,
        config,
        screenshot: args.screenshot,
        screenshot_delay_ms: args.screenshot_delay_ms,
        initial_width: args.width,
        initial_height: args.height,
    };

    match chosen_backend {
        BackendChoice::Winit => backend::winit::run(options),
        BackendChoice::Drm => backend::drm::run(options),
        BackendChoice::Auto => unreachable!("Auto resolved above"),
    }
}

fn init_session_environment() {
    env::set_var("XDG_CURRENT_DESKTOP", "Anju");
    env::set_var("XDG_SESSION_TYPE", "wayland");
    env::set_var("GDK_BACKEND", "wayland,x11");
    env::set_var("QT_QPA_PLATFORM", "wayland;xcb");
    env::set_var("MOZ_ENABLE_WAYLAND", "1");
}

fn resolve_bundle_paths(explicit: Option<&Path>) -> Result<BundlePaths> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = explicit {
        candidates.push(dir.to_path_buf());
    } else {
        if let Ok(exe) = env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                candidates.push(exe_dir.join("bundle"));
                candidates.push(exe_dir.join("bundle-debug"));
            }
        }
        candidates.push(PathBuf::from("dist/bundle"));
        candidates.push(PathBuf::from("dist/bundle-debug"));
        candidates.push(PathBuf::from("/usr/local/share/anju-wm/bundle"));
    }

    for root in &candidates {
        let assets_path = root.join("flutter_assets");
        if !assets_path.is_dir() {
            continue;
        }

        let icu_data_path = find_icu_data(root).ok_or_else(|| {
            anyhow!(
                "found flutter_assets at {} but icudtl.dat is missing",
                assets_path.display()
            )
        })?;

        let aot_candidate = root.join("libapp.so");
        let aot_elf_path = aot_candidate.is_file().then_some(aot_candidate);

        return Ok(BundlePaths {
            assets_path,
            icu_data_path,
            aot_elf_path,
        });
    }

    Err(anyhow!(
        "could not locate Flutter bundle directory (`flutter_assets/`); searched {:?}. Pass `--bundle <path>` or run `scripts/vm-build.sh`.",
        candidates
    ))
}

fn find_icu_data(bundle_root: &Path) -> Option<PathBuf> {
    let candidates = [
        bundle_root.join("icudtl.dat"),
        bundle_root.join("data").join("icudtl.dat"),
        PathBuf::from("/usr/local/share/anju-wm/bundle/icudtl.dat"),
        PathBuf::from("/opt/anju-flutter-engine/release/icudtl.dat"),
        PathBuf::from("/opt/anju-flutter-engine/debug/icudtl.dat"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

/// Tees `tracing` output to both `stderr` and `~/.local/state/anju-wm/anju.log`
/// for easy GDM3 session diagnostics.
struct TeeWriter {
    file: Option<Mutex<fs::File>>,
}

struct TeeGuard<'a> {
    file: Option<&'a Mutex<fs::File>>,
}

impl Write for TeeGuard<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(buf);
        if let Some(mutex) = self.file {
            if let Ok(mut f) = mutex.lock() {
                let _ = f.write_all(buf);
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let _ = std::io::stderr().flush();
        if let Some(mutex) = self.file {
            if let Ok(mut f) = mutex.lock() {
                let _ = f.flush();
            }
        }
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for TeeWriter {
    type Writer = TeeGuard<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        TeeGuard {
            file: self.file.as_ref(),
        }
    }
}

fn init_logging() {
    let log_file = open_session_log_file();
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new("info,anju_wm=debug,anju_flutter=debug,anju_services=debug")
    });

    let writer = TeeWriter {
        file: log_file.map(Mutex::new),
    };

    if let Err(err) = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_ansi(false)
        .with_writer(writer)
        .try_init()
    {
        eprintln!("anju-wm: failed to initialize tracing subscriber: {err}");
    }
}

fn open_session_log_file() -> Option<fs::File> {
    let state_dir = dirs::state_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local").join("state")))?
        .join("anju-wm");

    if let Err(err) = fs::create_dir_all(&state_dir) {
        warn!(path = %state_dir.display(), error = %err, "failed to create state log dir");
        return None;
    }

    let log_path = state_dir.join("anju.log");
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .ok()
}
