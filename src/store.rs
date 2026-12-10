use serde::{de::DeserializeOwned, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::RwLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct JsonStore {
    data_dir: PathBuf,
    write_seq: AtomicU64,
    io_lock: RwLock<()>,
}

impl JsonStore {
    pub fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        Self {
            data_dir,
            write_seq: AtomicU64::new(0),
            io_lock: RwLock::new(()),
        }
    }

    pub fn data_dir(&self) -> &std::path::Path {
        self.data_dir.as_path()
    }

    pub fn file_path(&self, name: &str) -> PathBuf {
        self.data_dir.join(name)
    }

    /// Reads and parses a JSON file, returning `T::default()` only if the file does not exist.
    /// Returns `Err` on transient IO or parse errors so callers never overwrite valid user data.
    pub fn read_strict<T: DeserializeOwned + Default>(&self, name: &str) -> Result<T, String> {
        let _guard = self.io_lock.read().map_err(|_| "Store lock poisoned".to_string())?;
        let path = self.file_path(name);
        match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw)
                .map_err(|e| format!("Failed parsing {name}: {e}")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(T::default()),
            Err(e) => Err(format!("Failed reading {name}: {e}")),
        }
    }

    /// Best-effort read for read-only views and optional caches.
    pub fn read<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        self.read_strict(name).unwrap_or_default()
    }

    pub fn write<T: Serialize>(&self, name: &str, value: &T) -> Result<(), String> {
        let _guard = self.io_lock.write().map_err(|_| "Store lock poisoned".to_string())?;
        let _ = fs::create_dir_all(&self.data_dir);
        let path = self.file_path(name);
        let seq = self.write_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let tmp = self
            .data_dir
            .join(format!("{name}.{}.{ts}.{seq}.tmp", std::process::id()));

        let json = serde_json::to_string_pretty(value)
            .map_err(|e| format!("Serialize error: {e}"))?;
        fs::write(&tmp, json).map_err(|e| format!("Write temp error: {e}"))?;

        let mut last_err = None;
        for attempt in 0..6 {
            match fs::rename(&tmp, &path) {
                Ok(()) => {
                    last_err = None;
                    break;
                }
                Err(e) => {
                    last_err = Some(e);
                    if attempt < 5 {
                        std::thread::sleep(Duration::from_millis(15));
                    }
                }
            }
        }

        if let Some(e) = last_err {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Atomic persist error for {name}: {e}"));
        }
        Ok(())
    }
}
