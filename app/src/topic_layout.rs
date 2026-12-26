//! Topic dimensions are in map units. Keep the line breaks, not the font atlas
//! coordinates, across frames. A zoom change must not reflow the map.
use eframe::egui::{self, pos2, text::LayoutJob, vec2, Color32, FontId, Painter, Pos2, Rect, Vec2};
use std::sync::Arc;

pub(super) const TITLE_MAX_WIDTH: f32 = 300.;

pub(super) fn padding(role: &str, compact: bool, file_theme: bool, font: f32) -> Vec2 {
    // Width is measured from visible ink, so allow a small gap for the missing
    // side bearings. Interpolate one extra unit from 20 to 30 map units and
    // cap already spacious central topics. View zoom never affects layout.
    let extra = ((font - 20.) / 10.).clamp(0., 1.);
    let base = base_padding(role, compact, file_theme);
    (base + vec2(2. + extra, 1. + extra)).min(vec2(30., 16.))
}

fn base_padding(role: &str, compact: bool, file_theme: bool) -> Vec2 {
    // ramo's compact table also applies to documents without a theme.
    if compact {
        return match role {
            "centralTopic" => vec2(22., 12.),
            "mainTopic" => vec2(12., 6.),
            "floatingTopic" => vec2(9., 9.),
            "summaryTopic" => vec2(8., 4.),
            _ => vec2(4., 4.),
        };
    }
    if !file_theme {
        return vec2(14., 8.);
    }
    match role {
        "centralTopic" => vec2(29., 15.),
        "mainTopic" => vec2(18., 10.),
        "floatingTopic" => vec2(11., 11.),
        "summaryTopic" => vec2(12., 6.),
        _ => vec2(6., 6.),
    }
}

// The shape encloses a rectangular content area. Keep its extra space out
// of the text slot even for left/right alignment and side-by-side images.
pub(super) fn shape_size(shape: &str, inner: Vec2) -> Vec2 {
    let (w, h) = (inner.x, inner.y);
    match shape {
        "ellipse" => inner * 1.42,
        "diamond" => vec2(w * 1.5, h * 3.),
        "hexagon" => vec2(w + h * 0.6, h),
        "parallelogram" => vec2(w + (w * 0.24 / 0.76).min(36.), h),
        "ellipserect" | "ellipticrectangle" => vec2(w + h * 0.3, h),
        "cloud" => vec2(w * 1.35, h * 1.7),
        _ => inner,
    }
}

pub(super) fn inset_x(shape: &str, width: f32, height: f32) -> f32 {
    match shape {
        "ellipse" => (width - width / 1.42) * 0.5,
        "diamond" => width / 6.,
        "hexagon" => height * 0.3,
        "parallelogram" => (width * 0.12).min(18.),
        "ellipserect" | "ellipticrectangle" => height * 0.15,
        "cloud" => (width - width / 1.35) * 0.5,
        _ => 0.,
    }
}

pub(super) fn wrap_width(shape: &str, width: f32, pad: Vec2, font: f32, beside: f32) -> f32 {
    // The height is only known after wrapping. Estimate one line for slanted sides.
    let line = font * 1.2 + pad.y * 2.;
    (width - 2. * (inset_x(shape, width, line) + pad.x) - beside).max(10.)
}

pub(super) struct TopicText {
    pub job: Arc<LayoutJob>,
    pub size: Vec2,
    bold_offset: f32,
}

fn ink(galley: &egui::Galley) -> Rect {
    if galley.mesh_bounds.is_positive() {
        galley.mesh_bounds
    } else {
        galley.rect
    }
}

// Convert egui's soft breaks into display-only newlines. Rebuild by section
// so a break inside a rich span or a CJK fallback run keeps its formatting.
fn fixed_rows(galley: &egui::Galley) -> LayoutJob {
    let mut job = LayoutJob { halign: galley.job.halign, ..Default::default() };
    for (i, row) in galley.rows.iter().enumerate() {
        if i != 0 {
            let format = &galley.job.sections[row.section_index_at_start as usize].format;
            job.append("\n", 0., format.clone());
        }
        let end = row.glyphs.iter().rposition(|g| !g.chr.is_whitespace()).map_or(0, |i| i + 1);
        for run in row.glyphs[..end].chunk_by(|a, b| a.section_index == b.section_index) {
            let format = &galley.job.sections[run[0].section_index as usize].format;
            let text: String = run.iter().map(|g| g.chr).collect();
            job.append(&text, 0., format.clone());
        }
    }
    job
}

impl TopicText {
    pub fn measure(p: &Painter, job: LayoutJob, font: f32, bold: bool) -> Self {
        let bold_offset = if bold { font * 0.035 } else { 0. };
        let mut galley = p.layout_job(job);
        if galley.rows.iter().take(galley.rows.len().saturating_sub(1)).any(|r| !r.ends_with_newline)
            || galley.rows.iter().any(|r| r.glyphs.last().is_some_and(|g| g.chr.is_whitespace()))
        {
            galley = p.layout_job(fixed_rows(&galley));
        }
        let bounds = ink(&galley);
        let size = vec2(
            bounds.width() + bold_offset,
            galley.size().y.max(bounds.height()).max(font * 1.2),
        );
        Self { job: galley.job.clone(), size, bold_offset }
    }

    pub fn paint(&self, p: &Painter, slot: Rect, z: f32, fg: Color32) {
        if self.job.text.is_empty() {
            return;
        }
        // Rasterize at the target size when zoomed in. At small scales use
        // the 1x glyphs so pixel rounding cannot accumulate across a line.
        let raster = z.max(1.);
        let mut job = (*self.job).clone();
        if raster != 1. {
            job.wrap.max_width = f32::INFINITY;
            for section in &mut job.sections {
                let fmt = &mut section.format;
                fmt.font_id.size *= raster;
                fmt.underline.width *= raster;
                fmt.strikethrough.width *= raster;
            }
        }
        let galley = p.layout_job(job);
        let bounds = ink(&galley);
        let offset = self.bold_offset * raster;
        let width = bounds.width() + offset;
        let scale = (z / raster)
            .min(slot.width() / width.max(f32::EPSILON))
            .min(slot.height() / bounds.height().max(f32::EPSILON));
        let left = match self.job.halign {
            egui::Align::Min => slot.left(),
            egui::Align::Max => slot.right() - width * scale,
            egui::Align::Center => slot.center().x - width * scale * 0.5,
        };
        let origin = pos2(left - bounds.left() * scale, slot.center().y - bounds.center().y * scale);
        let paint = |at: Pos2| {
            if scale == 1. {
                p.galley(at, galley.clone(), fg);
            } else {
                let mut shape = egui::Shape::galley(Pos2::ZERO, galley.clone(), fg);
                shape.transform(egui::emath::TSTransform::new(at.to_vec2(), scale));
                p.add(shape);
            }
        };
        if offset > 0. {
            paint(origin + vec2(offset * scale, 0.));
        }
        paint(origin);
    }
}

#[derive(Default)]
pub(super) struct Metadata {
    pub size: Vec2,
    pub equation: Option<TopicText>,
    pub label: Option<TopicText>,
}

impl Metadata {
    pub fn measure(p: &Painter, icons: f32, equation: Option<&str>, labels: &str, width: f32, fg: Color32) -> Self {
        if icons == 0. && equation.is_none() && labels.is_empty() {
            return Self::default();
        }
        let text = |s: &str, limit| {
            let job = LayoutJob::simple(s.to_owned(), FontId::proportional(11.), fg, limit);
            TopicText::measure(p, job, 11., false)
        };
        let equation = equation.map(|s| text(s, f32::INFINITY));
        let pill = equation.as_ref().map_or(Vec2::ZERO, |eq| eq.size + vec2(12., 2.));
        let start = icons + pill.x;
        let label = (!labels.is_empty()).then(|| text(labels, (width - start).max(20.)));
        let size = label.as_ref().map_or(Vec2::ZERO, |l| l.size);
        let size = vec2(start + size.x, 5. + size.y.max(pill.y).max(14.));
        Self { size, equation, label }
    }
}
