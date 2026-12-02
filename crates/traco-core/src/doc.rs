use crate::model::RectBox;

/// Modelos de folha (14 tipos), espelhando `app.traco.core.doc.PaperType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaperType {
    Blank = 0,
    Lined = 1,
    LinedNarrow = 7,
    LinedWide = 8,
    LinedMargin = 9,
    Cornell = 4,
    TwoColumn = 12,
    Grid = 2,
    Dotted = 3,
    Millimeter = 5,
    Isometric = 10,
    Hexagonal = 11,
    Planner = 13,
    Music = 6,
}

impl PaperType {
    pub const ALL: &'static [PaperType] = &[
        PaperType::Blank,
        PaperType::Lined,
        PaperType::LinedNarrow,
        PaperType::LinedWide,
        PaperType::LinedMargin,
        PaperType::Cornell,
        PaperType::TwoColumn,
        PaperType::Grid,
        PaperType::Dotted,
        PaperType::Millimeter,
        PaperType::Isometric,
        PaperType::Hexagonal,
        PaperType::Planner,
        PaperType::Music,
    ];

    pub const fn id(self) -> i32 {
        self as i32
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Blank => "Em branco",
            Self::Lined => "Pautado",
            Self::LinedNarrow => "Pautado fino",
            Self::LinedWide => "Pautado largo",
            Self::LinedMargin => "Universitário",
            Self::Cornell => "Cornell",
            Self::TwoColumn => "Duas colunas",
            Self::Grid => "Quadriculado",
            Self::Dotted => "Pontilhado",
            Self::Millimeter => "Milimetrado",
            Self::Isometric => "Isométrico",
            Self::Hexagonal => "Hexagonal",
            Self::Planner => "Checklist",
            Self::Music => "Partitura",
        }
    }

    pub const fn category(self) -> &'static str {
        match self {
            Self::Blank => "Básicas",
            Self::Lined
            | Self::LinedNarrow
            | Self::LinedWide
            | Self::LinedMargin
            | Self::Cornell
            | Self::TwoColumn => "Escrita",
            Self::Grid | Self::Dotted | Self::Millimeter | Self::Isometric | Self::Hexagonal => {
                "Exatas"
            }
            Self::Planner | Self::Music => "Estudo",
        }
    }

    pub const fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Blank,
            1 => Self::Lined,
            2 => Self::Grid,
            3 => Self::Dotted,
            4 => Self::Cornell,
            5 => Self::Millimeter,
            6 => Self::Music,
            7 => Self::LinedNarrow,
            8 => Self::LinedWide,
            9 => Self::LinedMargin,
            10 => Self::Isometric,
            11 => Self::Hexagonal,
            12 => Self::TwoColumn,
            13 => Self::Planner,
            _ => Self::Blank,
        }
    }
}

/// Tamanhos padrão de folha (em décimos de milímetro), espelhando `PageSize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageSize {
    A4 = 0,
    A5 = 1,
    Letter = 2,
    A3 = 3,
    Widescreen = 4,
    Square = 5,
}

impl PageSize {
    pub const ALL: &'static [PageSize] = &[
        PageSize::A4,
        PageSize::A5,
        PageSize::Letter,
        PageSize::A3,
        PageSize::Widescreen,
        PageSize::Square,
    ];

    pub const fn id(self) -> i32 {
        self as i32
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A5 => "A5",
            Self::Letter => "Carta",
            Self::A3 => "A3",
            Self::Widescreen => "Slide 16:9",
            Self::Square => "Quadrado",
        }
    }

    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::A4 => "210 × 297 mm",
            Self::A5 => "148 × 210 mm",
            Self::Letter => "216 × 279 mm",
            Self::A3 => "297 × 420 mm",
            Self::Widescreen => "Aula / Lousa",
            Self::Square => "210 × 210 mm",
        }
    }

    pub const fn width(self) -> f32 {
        match self {
            Self::A4 => 2100.0,
            Self::A5 => 1480.0,
            Self::Letter => 2159.0,
            Self::A3 => 2970.0,
            Self::Widescreen => 1670.0,
            Self::Square => 2100.0,
        }
    }

    pub const fn height(self) -> f32 {
        match self {
            Self::A4 => 2970.0,
            Self::A5 => 2100.0,
            Self::Letter => 2794.0,
            Self::A3 => 4200.0,
            Self::Widescreen => 2970.0,
            Self::Square => 2100.0,
        }
    }

    pub fn dimensions(self, landscape: bool) -> (f32, f32) {
        if self == Self::Square {
            return (self.width(), self.height());
        }
        let short_side = self.width().min(self.height());
        let long_side = self.width().max(self.height());
        if landscape {
            (long_side, short_side)
        } else {
            (short_side, long_side)
        }
    }

    pub const fn from_id(id: i32) -> Self {
        match id {
            0 => Self::A4,
            1 => Self::A5,
            2 => Self::Letter,
            3 => Self::A3,
            4 => Self::Widescreen,
            5 => Self::Square,
            _ => Self::A4,
        }
    }
}

/// Especificação de uma página no documento, espelhando `PageSpec`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSpec {
    pub width: f32,
    pub height: f32,
    pub paper: PaperType,
    pub pdf_index: i32,
}

impl PageSpec {
    pub const LINE_SPACING: f32 = 80.0;
    pub const GRID_SPACING: f32 = 50.0;
    pub const TOP_MARGIN: f32 = 250.0;
    pub const UNITS_PER_PDF_POINT: f32 = 254.0 / 72.0;

    pub const fn new(width: f32, height: f32, paper: PaperType, pdf_index: i32) -> Self {
        Self {
            width,
            height,
            paper,
            pdf_index,
        }
    }

    pub const fn is_pdf(self) -> bool {
        self.pdf_index >= 0
    }
}

/// Layout imutável de páginas empilhadas verticalmente, espelhando `DocumentLayout`.
#[derive(Debug, Clone)]
pub struct DocumentLayout {
    pub specs: Vec<PageSpec>,
    pub gap: f32,
    pub rects: Vec<RectBox>,
    pub width: f32,
    pub height: f32,
}

impl DocumentLayout {
    pub const DEFAULT_GAP: f32 = 70.0;

    pub fn new(specs: Vec<PageSpec>, gap: f32) -> Self {
        let width = specs
            .iter()
            .map(|s| s.width)
            .fold(0.0_f32, f32::max);
        let width = if width > 0.0 { width } else { 2100.0 };

        let mut rects = Vec::with_capacity(specs.len());
        let mut y = gap;
        for s in &specs {
            let x = (width - s.width) * 0.5;
            rects.push(RectBox::new(x, y, x + s.width, y + s.height));
            y += s.height + gap;
        }
        Self {
            specs,
            gap,
            rects,
            width,
            height: y,
        }
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn page_at(&self, x: f32, y: f32) -> Option<usize> {
        let i = self.nearest_page(y)?;
        if self.rects[i].contains(x, y) {
            Some(i)
        } else {
            None
        }
    }

    pub fn nearest_page(&self, y: f32) -> Option<usize> {
        if self.rects.is_empty() {
            return None;
        }
        let mut lo = 0usize;
        let mut hi = self.rects.len() - 1;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.rects[mid].bottom + self.gap * 0.5 < y {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        Some(lo)
    }

    pub fn pages_in(&self, b: RectBox) -> Option<std::ops::RangeInclusive<usize>> {
        if self.rects.is_empty() {
            return None;
        }
        let first = self.nearest_page(b.top)?;
        let mut last = first;
        while last + 1 < self.rects.len() && self.rects[last + 1].top <= b.bottom {
            last += 1;
        }
        Some(first..=last)
    }
}
