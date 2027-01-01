//! Shared desktop Liquid Glass tokens; Android retains its original layout.
use egui::{Color32, Frame, Margin, RichText, Stroke, Ui, Vec2};

pub(crate) struct Palette {
    pub background: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub inset: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub selected: Color32,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        let c = Color32::from_rgb;
        if dark {
            Self {
                background: c(15, 17, 22),
                sidebar: c(23, 26, 32),
                card: Color32::from_rgba_unmultiplied(35, 38, 45, 237),
                inset: c(24, 27, 33),
                border: c(65, 69, 78),
                text: c(239, 241, 245),
                muted: c(166, 173, 184),
                accent: c(255, 143, 59),
                selected: c(62, 42, 34),
            }
        } else {
            Self {
                background: c(239, 242, 247),
                sidebar: c(248, 249, 252),
                card: Color32::from_rgba_unmultiplied(255, 255, 255, 242),
                inset: c(246, 248, 251),
                border: c(192, 198, 208),
                text: c(32, 38, 48),
                muted: c(89, 98, 114),
                accent: c(165, 65, 14),
                selected: c(255, 226, 205),
            }
        }
    }

    pub fn style(&self, ui: &mut Ui) {
        let style = ui.style_mut();
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size.y = 32.0;
        style.visuals.override_text_color = None;
        style.visuals.extreme_bg_color = self.inset;
        style.visuals.faint_bg_color = self.card;
        style.visuals.selection.bg_fill = self.selected;
        style.visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.noninteractive,
        ] {
            widget.bg_fill = self.inset;
            widget.weak_bg_fill = self.inset;
            widget.bg_stroke = Stroke::new(1.0_f32, self.border);
            widget.rounding = 8.0.into();
            widget.fg_stroke = Stroke::new(1.0_f32, self.text);
        }
        style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text);
        style.visuals.widgets.hovered.rounding = 8.0.into();
        style.visuals.widgets.hovered.bg_fill = self.selected;
        style.visuals.widgets.hovered.weak_bg_fill = self.selected;
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.accent);
        style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.text);
        style.visuals.widgets.active.rounding = 8.0.into();
        style.visuals.widgets.active.bg_fill = self.selected;
        style.visuals.widgets.active.weak_bg_fill = self.selected;
        style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
    }
    pub fn card(&self) -> Frame {
        Frame::none()
            .fill(self.card)
            .stroke(Stroke::new(1.0_f32, self.border))
            .rounding(16.0)
            .inner_margin(Margin::same(16.0))
    }
    pub fn heading(&self, ui: &mut Ui, title: &str, subtitle: &str) {
        ui.label(RichText::new(title).size(28.0).strong().color(self.text));
        ui.label(RichText::new(subtitle).size(14.0).color(self.muted));
        ui.add_space(8.0);
    }
    /// Low-alpha ambient glow behind cards, simulated in native egui.
    pub fn ambient(&self, ui: &Ui) {
        let rect = ui.max_rect();
        let painter = ui.painter().with_clip_rect(rect);
        // Contain the complete radial glow in the content rectangle: alpha
        // is exactly zero on its perimeter, avoiding clipped bright edges.
        let radii = Vec2::new(
            rect.width().min(448.0) * 0.5,
            rect.height().min(240.0) * 0.5,
        );
        let center = rect.right_top() + Vec2::new(-radii.x, radii.y);
        let tint = |alpha| Color32::from_rgba_unmultiplied(232, 109, 49, alpha);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(center, tint(18));
        const SEGMENTS: u32 = 64;
        const RINGS: u32 = 4;
        for ring in 1..=RINGS {
            let r = ring as f32 / RINGS as f32;
            let alpha = (18.0 * (1.0 - r).powi(2)).round() as u8;
            for i in 0..SEGMENTS {
                let angle = i as f32 * std::f32::consts::TAU / SEGMENTS as f32;
                mesh.colored_vertex(
                    center + Vec2::new(angle.cos() * radii.x, angle.sin() * radii.y) * r,
                    tint(alpha),
                );
            }
        }
        for i in 0..SEGMENTS {
            mesh.add_triangle(0, i + 1, (i + 1) % SEGMENTS + 1);
        }
        for ring in 1..RINGS {
            let inner = 1 + (ring - 1) * SEGMENTS;
            let outer = inner + SEGMENTS;
            for i in 0..SEGMENTS {
                let j = (i + 1) % SEGMENTS;
                mesh.add_triangle(inner + i, outer + i, outer + j);
                mesh.add_triangle(inner + i, outer + j, inner + j);
            }
        }
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// Spanish labels remain legible with egui's bundled fonts (which lack
/// several non-Latin scripts). Language IDs and translation behavior stay intact.
pub(crate) fn language_label(language: crate::lang::Language) -> &'static str {
    use crate::lang::Language::*;
    match language {
        Auto => "Auto-detectar",
        Spanish => "Español",
        English => "Inglés",
        French => "Francés",
        German => "Alemán",
        Italian => "Italiano",
        Portuguese => "Portugués",
        Chinese => "Chino",
        Japanese => "Japonés",
        Korean => "Coreano",
        Russian => "Ruso",
        Arabic => "Árabe",
        Dutch => "Neerlandés",
        Polish => "Polaco",
        Turkish => "Turco",
        Greek => "Griego",
        Hebrew => "Hebreo",
        Swedish => "Sueco",
        Danish => "Danés",
        NorwegianBokmal => "Noruego",
        Finnish => "Finés",
        Czech => "Checo",
        Hungarian => "Húngaro",
        Romanian => "Rumano",
        Ukrainian => "Ucraniano",
        Hindi => "Hindi",
        Thai => "Tailandés",
        Vietnamese => "Vietnamita",
        Indonesian => "Indonesio",
        Malay => "Malayo",
        Other => "Otro",
    }
}
