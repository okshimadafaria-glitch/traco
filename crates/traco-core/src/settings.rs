use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::eraser::EraserMode;
use crate::library::{default_app_data_dir, default_app_logs_cache_dir};
use crate::model::PenType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FingerMode {
    Erase = 0,
    Navigate = 1,
    Smart = 2,
}

impl FingerMode {
    pub const ALL: &'static [Self] = &[Self::Erase, Self::Navigate, Self::Smart];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Erase => "Dedo apaga",
            Self::Navigate => "Dedo navega",
            Self::Smart => "Inteligente",
        }
    }

    pub const fn hint(self) -> &'static str {
        match self {
            Self::Erase => "1 dedo apaga traços; 2 dedos rolam e dão zoom.",
            Self::Navigate => "1 dedo rola a página; 2 dedos dão zoom.",
            Self::Smart => "Se começar sobre tinta, apaga; se no vazio, rola.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PenButtonAction {
    EraseWhileHeld = 0,
    ToggleEraser = 1,
    None = 2,
}

impl PenButtonAction {
    pub const ALL: &'static [Self] = &[Self::EraseWhileHeld, Self::ToggleEraser, Self::None];

    pub const fn label(self) -> &'static str {
        match self {
            Self::EraseWhileHeld => "Apagar enquanto pressiona",
            Self::ToggleEraser => "Alternar caneta / borracha",
            Self::None => "Nenhuma ação",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemeMode {
    System = 0,
    Light = 1,
    Dark = 2,
}

impl ThemeMode {
    pub const ALL: &'static [Self] = &[Self::System, Self::Light, Self::Dark];

    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "Sistema",
            Self::Light => "Claro",
            Self::Dark => "Escuro",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ToolbarPosition {
    Top = 0,
    Bottom = 1,
    Left = 2,
    Right = 3,
}

impl ToolbarPosition {
    pub const ALL: &'static [Self] = &[Self::Top, Self::Bottom, Self::Left, Self::Right];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Top => "Topo",
            Self::Bottom => "Inferior",
            Self::Left => "Esquerda",
            Self::Right => "Direita",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LaserMode {
    Marker = 0,
    Glow = 1,
}

impl LaserMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Marker => "Marcador que some",
            Self::Glow => "Laser luminoso",
        }
    }
}

/// Cronômetro de sala de aula (em memória), espelhando `ClassroomTimer` em `AppSettings.kt`.
#[derive(Debug, Clone)]
pub struct ClassroomTimer {
    pub is_countdown: bool,
    pub duration_sec: i32,
    pub running: bool,
    pub show_floating_badge: bool,
    pub beep_on_finish: bool,
    pub finish_count: u64,
    elapsed_ms: u64,
    last_tick_ms: Option<u64>,
    finished_notified: bool,
}

impl Default for ClassroomTimer {
    fn default() -> Self {
        Self {
            is_countdown: true,
            duration_sec: 300, // 5 min
            running: false,
            show_floating_badge: true,
            beep_on_finish: true,
            finish_count: 0,
            elapsed_ms: 0,
            last_tick_ms: None,
            finished_notified: false,
        }
    }
}

impl ClassroomTimer {
    pub fn tick(&mut self, now_ms: u64) -> bool {
        if !self.running {
            self.last_tick_ms = None;
            return false;
        }
        let mut just_finished = false;
        if let Some(prev) = self.last_tick_ms {
            let dt = now_ms.saturating_sub(prev);
            self.elapsed_ms += dt;
        }
        self.last_tick_ms = Some(now_ms);

        if self.is_countdown && self.elapsed_ms >= (self.duration_sec as u64) * 1000 {
            self.elapsed_ms = (self.duration_sec as u64) * 1000;
            self.running = false;
            self.last_tick_ms = None;
            if !self.finished_notified {
                self.finished_notified = true;
                self.finish_count += 1;
                just_finished = true;
            }
        }
        just_finished
    }

    pub fn toggle(&mut self, now_ms: u64) {
        if self.is_finished() {
            self.reset();
            return;
        }
        self.running = !self.running;
        self.last_tick_ms = if self.running { Some(now_ms) } else { None };
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.elapsed_ms = 0;
        self.last_tick_ms = None;
        self.finished_notified = false;
    }

    pub fn set_mode(&mut self, countdown: bool) {
        self.is_countdown = countdown;
        self.reset();
    }

    pub fn set_preset_minutes(&mut self, minutes: i32) {
        self.duration_sec = (minutes * 60).clamp(10, 10800);
        self.reset();
    }

    pub fn adjust_seconds(&mut self, delta_sec: i32) {
        self.duration_sec = (self.duration_sec + delta_sec).clamp(15, 10800);
        self.reset();
    }

    pub fn display_seconds(&self) -> i32 {
        let elapsed_s = (self.elapsed_ms / 1000) as i32;
        if self.is_countdown {
            (self.duration_sec - elapsed_s).max(0)
        } else {
            elapsed_s
        }
    }

    pub fn progress(&self) -> f32 {
        if !self.is_countdown || self.duration_sec <= 0 {
            return 0.0;
        }
        let total_ms = (self.duration_sec as f32) * 1000.0;
        (1.0 - (self.elapsed_ms as f32 / total_ms)).clamp(0.0, 1.0)
    }

    pub fn is_finished(&self) -> bool {
        self.is_countdown && self.elapsed_ms >= (self.duration_sec as u64) * 1000
    }

    pub fn is_active_or_paused(&self) -> bool {
        self.running || self.elapsed_ms > 0
    }
}

pub fn format_clock(total_sec: i32) -> String {
    let s = total_sec.max(0);
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let sec = s % 60;
    if h > 0 {
        format!("{h}:{m:02}:{sec:02}")
    } else {
        format!("{m:02}:{sec:02}")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PenCalibration {
    pub color: u32,
    pub width: f32,
    pub dash: u8,
    pub sharpness: f32,
    pub sensitivity: f32,
    pub flatness: f32,
    pub stabilization: f32,
}

impl PenCalibration {
    pub fn default_for(pen: PenType) -> Self {
        match pen {
            PenType::Ballpoint => Self {
                color: 0xFF1F2329,
                width: 5.0,
                dash: 0,
                sharpness: 0.35,
                sensitivity: 0.50,
                flatness: 0.0,
                stabilization: 0.35,
            },
            PenType::Fountain => Self {
                color: 0xFF1E3A8A,
                width: 9.0,
                dash: 0,
                sharpness: 0.55,
                sensitivity: 0.55,
                flatness: 0.60,
                stabilization: 0.45,
            },
            PenType::Pencil => Self {
                color: 0xE0404040,
                width: 4.5,
                dash: 0,
                sharpness: 0.25,
                sensitivity: 0.45,
                flatness: 0.0,
                stabilization: 0.25,
            },
            PenType::Highlighter => Self {
                color: 0x66FFD400,
                width: 55.0,
                dash: 0,
                sharpness: 0.0,
                sensitivity: 0.50,
                flatness: 0.0,
                stabilization: 0.40,
            },
            PenType::Brush => Self {
                color: 0xFFB42318,
                width: 16.0,
                dash: 0,
                sharpness: 0.80,
                sensitivity: 0.70,
                flatness: 0.15,
                stabilization: 0.50,
            },
            PenType::Fineliner => Self {
                color: 0xFF1F2329,
                width: 3.5,
                dash: 0,
                sharpness: 0.0,
                sensitivity: 0.50,
                flatness: 0.0,
                stabilization: 0.40,
            },
        }
    }
}

pub const DEFAULT_FAVORITE_COLORS: [u32; 8] = [
    0xFF1F2329,
    0xFF1E3A8A,
    0xFF2563EB,
    0xFFD92D20,
    0xFF0F7B4F,
    0xFFE8590C,
    0xFF7A3FD1,
    0xFFD6336C,
];

/// Configurações persistidas do Traço (39 chaves equivalentes ao `AppSettings.kt`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub finger_mode: FingerMode,
    pub finger_draw_enabled: bool,
    pub palm_rejection: bool,
    pub palm_size_mm: f32,
    pub palm_window_ms: i32,
    pub pressure_sensitivity: f32,
    pub smoothing: f32,
    pub prediction: bool,
    pub pen_button: PenButtonAction,
    pub two_finger_tap_undo: bool,
    pub finger_draws_without_stylus: bool,
    pub theme: ThemeMode,
    pub toolbar_position: ToolbarPosition,
    pub show_sub_toolbar: bool,
    pub keep_screen_on: bool,
    pub rectangular_selection: bool,
    pub show_diagnostics: bool,
    pub bar_tools: Vec<String>,
    pub shape_hold: bool,
    pub shape_hold_ms: i32,
    pub paper_tone: i32,
    pub paper_grain: bool,
    pub laser_mode: LaserMode,
    pub laser_color: u32,
    pub laser_width_dp: f32,
    pub eraser_mode_id: i32,
    pub eraser_radius: f32,
    pub pens: HashMap<i32, PenCalibration>,
    pub favorite_colors: Vec<u32>,
    pub recent_colors: Vec<u32>,
    pub logs_cache_dir: Option<String>,
    #[serde(skip)]
    pub timer: ClassroomTimer,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut pens = HashMap::new();
        for &p in PenType::ALL {
            pens.insert(p.id(), PenCalibration::default_for(p));
        }
        Self {
            finger_mode: FingerMode::Navigate,
            finger_draw_enabled: false,
            palm_rejection: true,
            palm_size_mm: 18.0,
            palm_window_ms: 240,
            pressure_sensitivity: 0.0,
            smoothing: 0.35,
            prediction: true,
            pen_button: PenButtonAction::EraseWhileHeld,
            two_finger_tap_undo: true,
            finger_draws_without_stylus: true,
            theme: ThemeMode::Dark,
            toolbar_position: ToolbarPosition::Top,
            show_sub_toolbar: true,
            keep_screen_on: true,
            rectangular_selection: false,
            show_diagnostics: false,
            bar_tools: vec![
                "pen".into(),
                "highlighter".into(),
                "eraser".into(),
                "lasso".into(),
                "shapes".into(),
                "text".into(),
                "image".into(),
                "laser".into(),
            ],
            shape_hold: true,
            shape_hold_ms: 500,
            paper_tone: 1,
            paper_grain: true,
            laser_mode: LaserMode::Marker,
            laser_color: 0xFFFF3B30,
            laser_width_dp: 14.0,
            eraser_mode_id: EraserMode::Stroke.id(),
            eraser_radius: 40.0,
            pens,
            favorite_colors: DEFAULT_FAVORITE_COLORS.to_vec(),
            recent_colors: Vec::new(),
            logs_cache_dir: None,
            timer: ClassroomTimer::default(),
            path: None,
        }
    }
}

impl AppSettings {
    pub fn load_default() -> Self {
        Self::load_from(default_app_data_dir().join("settings.json"))
    }

    pub fn load_from(path: PathBuf) -> Self {
        let mut s = if let Ok(raw) = fs::read_to_string(&path) {
            serde_json::from_str::<AppSettings>(&raw).unwrap_or_default()
        } else {
            Self::default()
        };
        for &p in PenType::ALL {
            s.pens
                .entry(p.id())
                .or_insert_with(|| PenCalibration::default_for(p));
        }
        while s.favorite_colors.len() < 8 {
            s.favorite_colors
                .push(DEFAULT_FAVORITE_COLORS[s.favorite_colors.len()]);
        }
        s.favorite_colors.truncate(8);
        s.recent_colors.truncate(8);
        if !s.bar_tools.iter().any(|t| t == "text") {
            if let Some(pos) = s.bar_tools.iter().position(|t| t == "image") {
                s.bar_tools.insert(pos, "text".into());
            } else {
                s.bar_tools.push("text".into());
            }
        }
        s.path = Some(path);
        s
    }

    pub fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        let tmp = path.with_extension("json.tmp");
        {
            let mut file = fs::File::create(&tmp)?;
            io::Write::write_all(&mut file, json.as_bytes())?;
        }
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(path);
            fs::rename(&tmp, path)?;
        }
        Ok(())
    }

    pub fn eraser_mode(&self) -> EraserMode {
        EraserMode::from_id(self.eraser_mode_id)
    }

    pub fn set_eraser_mode(&mut self, mode: EraserMode) {
        self.eraser_mode_id = mode.id();
    }

    pub fn pen_cal(&self, pen: PenType) -> PenCalibration {
        self.pens
            .get(&pen.id())
            .cloned()
            .unwrap_or_else(|| PenCalibration::default_for(pen))
    }

    pub fn pen_cal_mut(&mut self, pen: PenType) -> &mut PenCalibration {
        self.pens
            .entry(pen.id())
            .or_insert_with(|| PenCalibration::default_for(pen))
    }

    pub fn gamma_for_pen(&self, pen: PenType) -> f32 {
        let sens = self.pen_cal(pen).sensitivity.clamp(0.0, 1.0);
        2.0_f32.powf(-((sens - 0.5) * 2.0))
    }

    pub fn set_pen_color(&mut self, pen: PenType, color: u32) {
        self.pen_cal_mut(pen).color = color;
        self.push_recent_color(color | 0xFF00_0000);
    }

    pub fn set_pen_stabilization(&mut self, pen: PenType, value: f32) {
        let c = value.clamp(0.0, 1.0);
        self.pen_cal_mut(pen).stabilization = c;
        self.smoothing = c;
    }

    pub fn reset_pen_calibration(&mut self, pen: PenType) {
        let def = PenCalibration::default_for(pen);
        let entry = self.pen_cal_mut(pen);
        entry.sharpness = def.sharpness;
        entry.sensitivity = def.sensitivity;
        entry.flatness = def.flatness;
        entry.stabilization = def.stabilization;
    }

    pub fn set_favorite_color(&mut self, index: usize, color: u32) {
        if index < self.favorite_colors.len() {
            self.favorite_colors[index] = color | 0xFF00_0000;
        }
    }

    pub fn push_recent_color(&mut self, color: u32) {
        let opaque = color | 0xFF00_0000;
        self.recent_colors.retain(|&c| c != opaque);
        self.recent_colors.insert(0, opaque);
        self.recent_colors.truncate(8);
    }

    pub fn has_custom_logs_cache_dir(&self) -> bool {
        self.logs_cache_dir
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
    }

    pub fn resolved_logs_cache_dir(&self) -> PathBuf {
        if let Some(custom) = self.logs_cache_dir.as_deref() {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
        default_app_logs_cache_dir()
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.resolved_logs_cache_dir().join("logs")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.resolved_logs_cache_dir().join("cache")
    }

    pub fn set_logs_cache_dir(&mut self, dir: Option<PathBuf>) {
        match dir {
            Some(path) => {
                let raw = path.to_string_lossy();
                let trimmed = raw.trim();
                if trimmed.is_empty() || path == default_app_logs_cache_dir() {
                    self.logs_cache_dir = None;
                } else {
                    self.logs_cache_dir = Some(trimmed.to_string());
                }
            }
            None => {
                self.logs_cache_dir = None;
            }
        }
    }
}
