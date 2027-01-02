//! Compact Liquid Glass surfaces, shared desktop palette and bounded viewport.
use super::desktop::Palette;
use egui::{Color32, Frame, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2};

pub(crate) fn style(palette: &Palette, ui: &mut Ui) {
    palette.style(ui);
    let style = ui.style_mut();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.interact_size.y = 32.0;
    style.visuals.widgets.open.rounding = 8.0.into();
    style.visuals.widgets.open.bg_fill = palette.selected;
    style.visuals.widgets.open.weak_bg_fill = palette.selected;
    style.visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, palette.accent);
}

pub(crate) fn shell(palette: &Palette) -> Frame {
    Frame::none()
        .fill(palette.sidebar)
        .inner_margin(Margin::symmetric(8.0, 4.0))
}

pub(crate) fn title(text: &str) -> RichText {
    RichText::new(text).size(14.0).strong()
}

pub(crate) fn action(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).size(12.0)).rounding(8.0)
}

pub(crate) fn primary<'a>(text: &'a str, palette: &Palette) -> egui::Button<'a> {
    egui::Button::new(RichText::new(text).size(12.0).strong().color(palette.text))
        .fill(palette.selected)
        .stroke(Stroke::new(1.0_f32, palette.accent))
        .rounding(8.0)
}

pub(crate) fn paint_card(ui: &Ui, rect: Rect, palette: &Palette, inset: bool) {
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        if inset { 8.0 } else { 16.0 },
        if inset { palette.inset } else { palette.card },
    );
    painter.rect_stroke(
        rect,
        if inset { 8.0 } else { 16.0 },
        Stroke::new(1.0_f32, palette.border),
    );
    // A restrained glass highlight, not an expensive real-time blur.
    if !inset && rect.width() > 32.0 {
        let color = Color32::from_rgba_unmultiplied(
            255,
            255,
            255,
            if ui.visuals().dark_mode { 18 } else { 100 },
        );
        painter.line_segment(
            [
                rect.left_top() + Vec2::new(16.0, 1.0),
                rect.right_top() + Vec2::new(-16.0, 1.0),
            ],
            Stroke::new(1.0_f32, color),
        );
    }
}

/// Reserve an exact outer card. Nested content can scroll only inside the card.
pub(crate) fn fixed<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let palette = Palette::new(ui.visuals().dark_mode);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height.max(0.0)),
        Sense::hover(),
    );
    paint_card(ui, rect, &palette, false);
    let inner = rect.shrink2(Vec2::new(
        8.0_f32.min(rect.width() * 0.5),
        8.0_f32.min(rect.height() * 0.5),
    ));
    #[allow(deprecated)]
    let mut child = ui.child_ui(inner, Layout::top_down(egui::Align::Min), None);
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    add(&mut child)
}

pub(crate) fn list<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let height = ui.available_height().max(0.0);
    fixed(ui, height, |ui| {
        egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(ui.available_height().max(0.0))
            .auto_shrink([false, false])
            .show(ui, add)
            .inner
    })
}
