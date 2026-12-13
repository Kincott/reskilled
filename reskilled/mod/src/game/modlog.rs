//! The mod's own log. Its `log` crate is a registry copy, not the game's, so the game's logger never hears it: this
//! one writes the mod's lines to `logs/reskilled.log` in the game folder (the standard error stream when that file
//! cannot be opened).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

struct ModLog(Mutex<Option<File>>);

static LOG: ModLog = ModLog(Mutex::new(None));

impl log::Log for ModLog {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let (h, m, s) = ((secs / 3600) % 24, (secs / 60) % 60, secs % 60);
        let line = format!(
            "[{h:02}:{m:02}:{s:02} UTC] [{}] {}: {}\n",
            record.level(),
            record.target(),
            record.args()
        );
        let mut file = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match file.as_mut() {
            Some(file) => {
                let _ = file.write_all(line.as_bytes());
            }
            None => eprint!("{line}"),
        }
    }

    fn flush(&self) {
        if let Some(file) = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
        {
            let _ = file.flush();
        }
    }
}

/// Starts the mod's log, once; later calls do nothing.
pub fn install() {
    {
        let mut file = LOG.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if file.is_none() {
            let _ = std::fs::create_dir_all("logs");
            *file = OpenOptions::new()
                .create(true)
                .append(true)
                .open("logs/reskilled.log")
                .ok();
        }
    }
    if log::set_logger(&LOG).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
        log::info!("Reskilled {} log started", env!("CARGO_PKG_VERSION"));
    }
}
