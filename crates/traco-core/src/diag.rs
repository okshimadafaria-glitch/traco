use std::sync::Mutex;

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
            }),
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
        if let Ok(mut g) = self.inner.lock() {
            g.last_error = Some(format!("{where_str}: {msg}"));
            g.error_seq += 1;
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
