use eframe::egui::{self, Color32, Stroke, Visuals};
use traco_core::settings::ThemeMode;

#[allow(dead_code)]
pub const BRAND_ACCENT: Color32 = Color32::from_rgb(0x4A, 0x6C, 0xF7);
pub const BRAND_INDIGO: Color32 = Color32::from_rgb(0x5B, 0x7C, 0xFF);
pub const TOP_BAR_DARK: Color32 = Color32::from_rgb(0x17, 0x19, 0x1F);
pub const TOP_BAR_LIGHT: Color32 = Color32::from_rgb(0x1D, 0x20, 0x28);
pub const TOP_HAIRLINE: Color32 = Color32::from_rgb(0x2B, 0x2F, 0x3C);

pub const HIGHLIGHTER_COLORS: [u32; 6] = [
    0x66FFD60A,
    0x667CE38B,
    0x6664B5F6,
    0x66FF8FB1,
    0x66FFAA5A,
    0x66C59BFF,
];

pub const LASER_COLORS: [u32; 6] = [
    0xFFFF3B30,
    0xFFFF9500,
    0xFFFFCC00,
    0xFF34C759,
    0xFF5B7CFF,
    0xFFAF52DE,
];

pub const LASER_WIDTH_PRESETS: [f32; 4] = [5.0, 11.0, 20.0, 32.0];

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct Palette {
    pub dark: bool,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub background: Color32,
    pub on_background: Color32,
    pub surface: Color32,
    pub on_surface: Color32,
    pub surface_variant: Color32,
    pub on_surface_variant: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub top_bar: Color32,
    pub sub_bg: Color32,
    pub sub_group_bg: Color32,
    pub sub_fg: Color32,
    pub sub_fg_dim: Color32,
    pub sub_divider: Color32,
    pub sub_active_slot: Color32,
}

impl Palette {
    pub fn for_dark(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                primary: Color32::from_rgb(0x5B, 0x7C, 0xFF),
                on_primary: Color32::WHITE,
                primary_container: Color32::from_rgb(0x25, 0x31, 0x59),
                on_primary_container: Color32::from_rgb(0xE0, 0xE7, 0xFF),
                background: Color32::from_rgb(0x11, 0x13, 0x18),
                on_background: Color32::from_rgb(0xED, 0xEE, 0xF3),
                surface: Color32::from_rgb(0x1A, 0x1C, 0x23),
                on_surface: Color32::from_rgb(0xED, 0xEE, 0xF3),
                surface_variant: Color32::from_rgb(0x23, 0x26, 0x30),
                on_surface_variant: Color32::from_rgb(0x98, 0x9F, 0xAD),
                outline: Color32::from_rgb(0x34, 0x38, 0x46),
                outline_variant: Color32::from_rgb(0x28, 0x2B, 0x36),
                top_bar: TOP_BAR_DARK,
                sub_bg: Color32::from_rgb(0x12, 0x14, 0x19),
                sub_group_bg: Color32::from_rgb(0x1D, 0x20, 0x28),
                sub_fg: Color32::from_rgb(0xF2, 0xF4, 0xF8),
                sub_fg_dim: Color32::from_rgb(0x94, 0x9B, 0xA9),
                sub_divider: Color32::from_rgb(0x2D, 0x31, 0x3E),
                sub_active_slot: Color32::from_rgb(0x2E, 0x34, 0x46),
            }
        } else {
            Self {
                dark: false,
                primary: Color32::from_rgb(0x43, 0x61, 0xEE),
                on_primary: Color32::WHITE,
                primary_container: Color32::from_rgb(0xE0, 0xE6, 0xFF),
                on_primary_container: Color32::from_rgb(0x14, 0x21, 0x5C),
                background: Color32::from_rgb(0xF4, 0xF5, 0xF8),
                on_background: Color32::from_rgb(0x18, 0x1A, 0x20),
                surface: Color32::WHITE,
                on_surface: Color32::from_rgb(0x18, 0x1A, 0x20),
                surface_variant: Color32::from_rgb(0xEC, 0xEE, 0xF4),
                on_surface_variant: Color32::from_rgb(0x5C, 0x63, 0x73),
                outline: Color32::from_rgb(0xCF, 0xD4, 0xE0),
                outline_variant: Color32::from_rgb(0xE2, 0xE6, 0xF0),
                top_bar: TOP_BAR_LIGHT,
                sub_bg: Color32::from_rgb(0xF2, 0xF4, 0xF8),
                sub_group_bg: Color32::from_rgb(0xE4, 0xE7, 0xF0),
                sub_fg: Color32::from_rgb(0x18, 0x1A, 0x22),
                sub_fg_dim: Color32::from_rgb(0x64, 0x6C, 0x7C),
                sub_divider: Color32::from_rgb(0xD5, 0xDA, 0xE6),
                sub_active_slot: Color32::from_rgb(0xD6, 0xDD, 0xF2),
            }
        }
    }
}

pub fn resolve_dark(mode: ThemeMode, ctx: &egui::Context) -> bool {
    match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => ctx.style().visuals.dark_mode,
    }
}

pub fn apply_egui_theme(ctx: &egui::Context, pal: &Palette) {
    let mut visuals = if pal.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.panel_fill = pal.background;
    visuals.window_fill = pal.surface;
    visuals.window_stroke = Stroke::new(1.0_f32, pal.outline);
    visuals.widgets.noninteractive.bg_fill = pal.surface;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.on_surface);
    visuals.widgets.inactive.bg_fill = pal.surface_variant;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.on_surface);
    visuals.widgets.hovered.bg_fill = pal.primary_container;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.on_primary_container);
    visuals.widgets.active.bg_fill = pal.primary;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.on_primary);
    visuals.selection.bg_fill = pal.primary;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.on_primary);
    ctx.set_visuals(visuals);
}

#[inline]
#[allow(dead_code)]
pub fn argb_to_egui(argb: u32) -> Color32 {
    let a = ((argb >> 24) & 0xFF) as u8;
    let r = ((argb >> 16) & 0xFF) as u8;
    let g = ((argb >> 8) & 0xFF) as u8;
    let b = (argb & 0xFF) as u8;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

#[inline]
pub fn argb_opaque_egui(argb: u32) -> Color32 {
    let r = ((argb >> 16) & 0xFF) as u8;
    let g = ((argb >> 8) & 0xFF) as u8;
    let b = (argb & 0xFF) as u8;
    Color32::from_rgb(r, g, b)
}
