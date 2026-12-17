//! Componentes de UI reutilizables

use egui::{Color32, RichText, Ui, Vec2};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::lang::Language;

/// Simple toast notification system (reemplazo de egui-notify)
#[derive(Default, Clone)]
pub struct Toasts {
    toasts: VecDeque<Toast>,
    anchor: Anchor,
    margin: Vec2,
}

#[derive(Clone)]
struct Toast {
    message: String,
    kind: ToastKind,
    created: Instant,
    duration: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
    Warning,
    Info,
}

impl Toasts {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    pub fn with_margin(mut self, margin: Vec2) -> Self {
        self.margin = margin;
        self
    }

    pub fn success(&mut self, message: &str) {
        self.toasts.push_back(Toast {
            message: message.to_string(),
            kind: ToastKind::Success,
            created: Instant::now(),
            duration: Duration::from_secs(4),
        });
    }

    pub fn error(&mut self, message: &str) {
        self.toasts.push_back(Toast {
            message: message.to_string(),
            kind: ToastKind::Error,
            created: Instant::now(),
            duration: Duration::from_secs(6),
        });
    }

    pub fn warning(&mut self, message: &str) {
        self.toasts.push_back(Toast {
            message: message.to_string(),
            kind: ToastKind::Warning,
            created: Instant::now(),
            duration: Duration::from_secs(5),
        });
    }

    pub fn info(&mut self, message: &str) {
        self.toasts.push_back(Toast {
            message: message.to_string(),
            kind: ToastKind::Info,
            created: Instant::now(),
            duration: Duration::from_secs(4),
        });
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        let mut toasts_to_remove = Vec::new();

        for (i, toast) in self.toasts.iter_mut().enumerate() {
            let elapsed = toast.created.elapsed();
            if elapsed >= toast.duration {
                toasts_to_remove.push(i);
                continue;
            }

            // Calcular posición
            let (x, y) = match self.anchor {
                Anchor::TopLeft => (self.margin.x, self.margin.y + i as f32 * 80.0),
                Anchor::TopRight => (
                    ctx.screen_rect().width() - self.margin.x - 300.0,
                    self.margin.y + i as f32 * 80.0,
                ),
                Anchor::BottomLeft => (
                    self.margin.x,
                    ctx.screen_rect().height() - self.margin.y - (i as f32 + 1.0) * 80.0,
                ),
                Anchor::BottomRight => (
                    ctx.screen_rect().width() - self.margin.x - 300.0,
                    ctx.screen_rect().height() - self.margin.y - (i as f32 + 1.0) * 80.0,
                ),
            };

            let color = match toast.kind {
                ToastKind::Success => Color32::GREEN,
                ToastKind::Error => Color32::RED,
                ToastKind::Warning => Color32::YELLOW,
                ToastKind::Info => Color32::LIGHT_BLUE,
            };

            egui::Area::new(egui::Id::new(format!("toast_{}", i)))
                .fixed_pos(egui::pos2(x, y))
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(color.gamma_multiply(0.9))
                        .stroke(egui::Stroke::new(1.0_f32, Color32::BLACK))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&toast.message)
                                        .color(Color32::WHITE)
                                        .size(14.0),
                                );
                            });
                        });
                });
        }

        // Remover toasts expirados (en orden inverso para mantener índices)
        for &i in toasts_to_remove.iter().rev() {
            self.toasts.remove(i);
        }
    }
}

/// Combo box para selección de idioma
pub fn language_combo_box(ui: &mut Ui, label: &str, current: &mut Language, id_salt: &str) {
    ui.label(label);
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(format!("{} {}", current.flag(), current.name()))
        .width(180.0)
        .show_ui(ui, |ui| {
            for lang in Language::common() {
                ui.selectable_value(current, lang, format!("{} {}", lang.flag(), lang.name()));
            }
        });
}

/// Panel de idiomas (selector fuente/destino con intercambio)
pub fn language_selector_panel(
    ui: &mut Ui,
    source: &mut Language,
    target: &mut Language,
    on_swap: impl FnOnce(),
) {
    ui.horizontal(|ui| {
        language_combo_box(ui, "De:", source, "source_lang");
        if ui
            .button(RichText::new("⇄").size(20.0))
            .on_hover_text("Intercambiar idiomas")
            .clicked()
        {
            on_swap();
        }
        language_combo_box(ui, "A:", target, "target_lang");
    });
}

/// Indicador de estado con punto de color
pub fn status_indicator(ui: &mut Ui, label: &str, status: StatusKind) {
    let (color, symbol) = match status {
        StatusKind::Ready => (Color32::GREEN, "●"),
        StatusKind::Loading => (Color32::YELLOW, "◐"),
        StatusKind::Error => (Color32::RED, "●"),
        StatusKind::Warning => (Color32::ORANGE, "●"),
    };

    ui.horizontal(|ui| {
        ui.label(RichText::new(symbol).size(12.0).color(color));
        ui.label(RichText::new(label).size(12.0));
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Ready,
    Loading,
    Error,
    Warning,
}

/// Toast personalizado para &mut Toasts
pub fn show_toast(toasts: &mut Toasts, message: &str, kind: ToastKind) {
    match kind {
        ToastKind::Success => {
            toasts.success(message);
        }
        ToastKind::Error => {
            toasts.error(message);
        }
        ToastKind::Warning => {
            toasts.warning(message);
        }
        ToastKind::Info => {
            toasts.info(message);
        }
    }
}

/// Toast personalizado para Mutex<Toasts>
pub fn show_toast_mutex(toasts: &parking_lot::Mutex<Toasts>, message: &str, kind: ToastKind) {
    let mut toasts_guard = toasts.lock();
    match kind {
        ToastKind::Success => {
            toasts_guard.success(message);
        }
        ToastKind::Error => {
            toasts_guard.error(message);
        }
        ToastKind::Warning => {
            toasts_guard.warning(message);
        }
        ToastKind::Info => {
            toasts_guard.info(message);
        }
    }
}

/// Barra de progreso con texto
pub fn progress_bar_with_text(ui: &mut Ui, progress: f32, text: &str) {
    ui.horizontal(|ui| {
        ui.add(
            egui::ProgressBar::new(progress)
                .desired_width(200.0)
                .show_percentage(),
        );
        ui.label(
            RichText::new(text)
                .size(12.0)
                .color(ui.style().visuals.weak_text_color()),
        );
    });
}

/// Spinner de carga
pub fn loading_spinner(ui: &mut Ui, size: f32) {
    ui.add(egui::Spinner::new().size(size));
}

/// Separador con texto
pub fn separator_with_text(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label(
            RichText::new(text)
                .size(11.0)
                .color(ui.style().visuals.weak_text_color()),
        );
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
    });
}
