use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024; // 5 MiB

/// Garante que as subpastas `logs` e `cache` existam dentro de `base` e sejam graváveis.
pub fn prepare_logs_cache_dir(base: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let logs_dir = base.join("logs");
    let cache_dir = base.join("cache");
    fs::create_dir_all(&logs_dir)?;
    fs::create_dir_all(&cache_dir)?;
    let probe = logs_dir.join(".traco_write_probe");
    {
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&probe)?;
        f.write_all(b"ok")?;
    }
    let _ = fs::remove_file(&probe);
    Ok((logs_dir, cache_dir))
}

/// Gerenciador de logs em disco e pasta de cache do aplicativo.
#[derive(Debug)]
pub struct AppLogger {
    base_dir: Mutex<PathBuf>,
}

impl AppLogger {
    pub fn new(base_dir: PathBuf) -> Self {
        let _ = prepare_logs_cache_dir(&base_dir);
        Self {
            base_dir: Mutex::new(base_dir),
        }
    }

    pub fn base_dir(&self) -> PathBuf {
        self.base_dir
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| PathBuf::from(".traco_cache"))
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.base_dir().join("logs")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.base_dir().join("cache")
    }

    pub fn log_file_path(&self) -> PathBuf {
        self.logs_dir().join("traco.log")
    }

    /// Valida e altera a pasta base de logs e cache em tempo de execução.
    pub fn set_base_dir(&self, new_base: PathBuf) -> io::Result<()> {
        prepare_logs_cache_dir(&new_base)?;
        let prev = if let Ok(mut g) = self.base_dir.lock() {
            let old = g.clone();
            *g = new_base.clone();
            Some(old)
        } else {
            None
        };
        if let Some(old) = prev {
            if old != new_base {
                self.log(
                    "INFO",
                    &format!(
                        "Pasta de logs e cache alterada de '{}' para '{}'",
                        old.display(),
                        new_base.display()
                    ),
                );
            }
        }
        Ok(())
    }

    /// Grava uma linha de log em `<base>/logs/traco.log` com rotação simples.
    pub fn log(&self, level: &str, message: &str) {
        let Ok(base) = self.base_dir.lock() else {
            return;
        };
        let logs_dir = base.join("logs");
        if fs::create_dir_all(&logs_dir).is_err() {
            return;
        }
        let log_path = logs_dir.join("traco.log");
        if let Ok(meta) = fs::metadata(&log_path) {
            if meta.len() >= MAX_LOG_BYTES {
                let old_path = logs_dir.join("traco.log.old");
                let _ = fs::remove_file(&old_path);
                let _ = fs::rename(&log_path, &old_path);
            }
        }
        let ts_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_path) {
            let _ = writeln!(file, "[{ts_ms}] [{level}] {message}");
        }
    }

    /// Remove todos os arquivos e subpastas dentro de `<base>/cache`.
    pub fn clear_cache(&self) -> io::Result<usize> {
        let cache_dir = self.cache_dir();
        if !cache_dir.exists() {
            return Ok(0);
        }
        let mut removed = 0usize;
        for entry in fs::read_dir(&cache_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                fs::remove_dir_all(&path)?;
            } else {
                fs::remove_file(&path)?;
            }
            removed += 1;
        }
        self.log(
            "INFO",
            &format!("Cache limpo ({removed} item(ns) removido(s))"),
        );
        Ok(removed)
    }
}

#[derive(Debug, Clone)]
struct Ring {
    data: Vec<f32>,
    head: usize,
    size: usize,
}

impl Ring {
    fn new(capacity: usize) -> Self {
        Self {
            data: vec![0.0; capacity.max(1)],
            head: 0,
            size: 0,
        }
    }

    fn push(&mut self, v: f32) {
        let cap = self.data.len();
        self.data[self.head] = v;
        self.head = (self.head + 1) % cap;
        if self.size < cap {
            self.size += 1;
        }
    }

    fn percentile(&self, p: f32) -> f32 {
        if self.size == 0 {
            return f32::NAN;
        }
        let mut copy = self.data[..self.size].to_vec();
        copy.sort_by(|a, b| a.total_cmp(b));
        let idx = ((self.size - 1) as f32 * p.clamp(0.0, 1.0)) as usize;
        copy[idx]
    }

    fn clear(&mut self) {
        self.head = 0;
        self.size = 0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DiagSnapshot {
    pub lat_p50: f32,
    pub lat_p95: f32,
    pub draw_p50: f32,
    pub draw_p95: f32,
    pub samples_n: usize,
    pub frame_p50: f32,
    pub frame_p95: f32,
}

#[derive(Debug)]
#[allow(dead_code)]
struct InnerStats {
    latency: Ring,
    draw_time: Ring,
    frame_time: Ring,
    samples: u32,
    sample_window_start: u64,
    pub sample_rate_hz: f32,
    pub last_tool_type: String,
    pub last_pressure: f32,
    pub last_tilt: f32,
    pub last_buttons: u32,
    pub last_key: String,
    pub stylus_devices: String,
    pub front_buffer: String,
    pub palm_rejected: u32,
    pub frames_drawn: u64,
    pub live_draws: u64,
    pub tiles_rendered: u64,
    pub tile_failures: u64,
    pub pages_loaded: u64,
    pub strokes_committed: u64,
    pub touches: u64,
    pub last_error: Option<String>,
    pub error_seq: u64,
    pub logger: Option<Arc<AppLogger>>,
}

/// Métricas de diagnóstico de entrada e renderização, espelhando `diag/InputStats.kt`.
pub struct InputStats {
    inner: Mutex<InnerStats>,
}

impl Default for InputStats {
    fn default() -> Self {
        Self::new()
    }
}

impl InputStats {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(InnerStats {
                latency: Ring::new(512),
                draw_time: Ring::new(512),
                frame_time: Ring::new(256),
                samples: 0,
                sample_window_start: 0,
                sample_rate_hz: 0.0,
                last_tool_type: "-".to_string(),
                last_pressure: 0.0,
                last_tilt: 0.0,
                last_buttons: 0,
                last_key: "-".to_string(),
                stylus_devices: "Mouse / Mesa Digitalizadora".to_string(),
                front_buffer: "wgpu + tiny-skia (incremental)".to_string(),
                palm_rejected: 0,
                frames_drawn: 0,
                live_draws: 0,
                tiles_rendered: 0,
                tile_failures: 0,
                pages_loaded: 0,
                strokes_committed: 0,
                touches: 0,
                last_error: None,
                error_seq: 0,
                logger: None,
            }),
        }
    }

    pub fn attach_logger(&self, logger: Arc<AppLogger>) {
        if let Ok(mut g) = self.inner.lock() {
            g.logger = Some(logger);
        }
    }

    pub fn record_render(&self, latency_ms: f32, draw_nanos: u64) {
        if let Ok(mut g) = self.inner.lock() {
            g.latency.push(latency_ms.max(0.0));
            g.draw_time.push(draw_nanos as f32 / 1_000_000.0);
            g.live_draws += 1;
        }
    }

    pub fn record_frame(&self, nanos: u64) {
        if let Ok(mut g) = self.inner.lock() {
            g.frame_time.push(nanos as f32 / 1_000_000.0);
            g.frames_drawn += 1;
        }
    }

    pub fn record_samples(&self, count: u32, uptime_ms: u64) {
        if let Ok(mut g) = self.inner.lock() {
            if g.sample_window_start == 0 {
                g.sample_window_start = uptime_ms;
                g.samples = count;
                return;
            }
            g.samples += count;
            let elapsed = uptime_ms.saturating_sub(g.sample_window_start);
            if elapsed >= 500 {
                g.sample_rate_hz = g.samples as f32 * 1000.0 / elapsed as f32;
                g.samples = 0;
                g.sample_window_start = uptime_ms;
            }
        }
    }

    pub fn reset_sampling(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.samples = 0;
            g.sample_window_start = 0;
        }
    }

    pub fn set_pointer_state(&self, tool: &str, pressure: f32, tilt: f32, buttons: u32) {
        if let Ok(mut g) = self.inner.lock() {
            g.last_tool_type = tool.to_string();
            g.last_pressure = pressure;
            g.last_tilt = tilt;
            g.last_buttons = buttons;
        }
    }

    pub fn inc_strokes_committed(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.strokes_committed += 1;
        }
    }

    pub fn inc_tiles_rendered(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.tiles_rendered += 1;
        }
    }

    pub fn inc_tile_failures(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.tile_failures += 1;
        }
    }

    pub fn report_error(&self, where_str: &str, msg: &str) {
        let logger = if let Ok(mut g) = self.inner.lock() {
            g.last_error = Some(format!("{where_str}: {msg}"));
            g.error_seq += 1;
            g.logger.clone()
        } else {
            None
        };
        if let Some(logger) = logger {
            logger.log("ERROR", &format!("{where_str}: {msg}"));
        }
    }

    pub fn snapshot(&self) -> (DiagSnapshot, DiagReadout) {
        if let Ok(g) = self.inner.lock() {
            let snap = DiagSnapshot {
                lat_p50: g.latency.percentile(0.50),
                lat_p95: g.latency.percentile(0.95),
                draw_p50: g.draw_time.percentile(0.50),
                draw_p95: g.draw_time.percentile(0.95),
                samples_n: g.latency.size,
                frame_p50: g.frame_time.percentile(0.50),
                frame_p95: g.frame_time.percentile(0.95),
            };
            let readout = DiagReadout {
                front_buffer: g.front_buffer.clone(),
                stylus_devices: g.stylus_devices.clone(),
                last_pressure: g.last_pressure,
                sample_rate_hz: g.sample_rate_hz,
                palm_rejected: g.palm_rejected,
                last_error: g.last_error.clone(),
                error_seq: g.error_seq,
                tiles_rendered: g.tiles_rendered,
            };
            (snap, readout)
        } else {
            (
                DiagSnapshot {
                    lat_p50: f32::NAN,
                    lat_p95: f32::NAN,
                    draw_p50: f32::NAN,
                    draw_p95: f32::NAN,
                    samples_n: 0,
                    frame_p50: f32::NAN,
                    frame_p95: f32::NAN,
                },
                DiagReadout::default(),
            )
        }
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.latency.clear();
            g.draw_time.clear();
            g.frame_time.clear();
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct DiagReadout {
    pub front_buffer: String,
    pub stylus_devices: String,
    pub last_pressure: f32,
    pub sample_rate_hz: f32,
    pub palm_rejected: u32,
    pub last_error: Option<String>,
    pub error_seq: u64,
    pub tiles_rendered: u64,
}
