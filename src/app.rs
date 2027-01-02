//! Estado principal de la aplicación y loop de eventos

use std::sync::Arc;
use std::time::Instant;

use egui::Context;
use parking_lot::{Mutex, RwLock};
use tracing::info;

use crate::lang::{Language, LanguageDetector};
use crate::ocr::{OcrEngine, OcrFactory};
use crate::settings::{AppSettings, ModelManager};
use crate::translation::{TranslationCache, Translator};
use crate::ui::components::Toasts;
use crate::ui::{
    history_panel::HistoryPanel, models_panel::ModelsPanel, ocr_panel::OcrPanel,
    settings_panel::SettingsPanel, translator_panel::TranslatorPanel, UiState,
};

/// Estado global compartido entre paneles
pub struct AppState {
    pub settings: Arc<RwLock<AppSettings>>,
    pub translator: Arc<Translator>,
    pub ocr_engine: Arc<dyn OcrEngine>,
    pub lang_detector: Arc<LanguageDetector>,
    pub translation_cache: Arc<TranslationCache>,
    pub model_manager: Arc<ModelManager>,
    pub ui_state: Arc<RwLock<UiState>>,
    pub toasts: Arc<Mutex<Toasts>>,
    pub history: Arc<RwLock<Vec<TranslationRecord>>>,
}

impl AppState {
    pub fn set_languages(&self, source: Language, target: Language) {
        if target == Language::Auto {
            return;
        }
        let changed = {
            let mut settings = self.settings.write();
            let changed = settings.translation.source_lang != source
                || settings.translation.target_lang != target;
            settings.translation.source_lang = source;
            settings.translation.auto_detect = source == Language::Auto;
            settings.translation.target_lang = target;
            changed
        };
        if changed {
            self.ui_state.write().settings_changed = true;
        }
    }

    pub fn record_translation(&self, record: TranslationRecord) {
        let limit = self.settings.read().advanced.max_history_entries;
        let mut history = self.history.write();
        history.insert(0, record);
        history.truncate(limit);
    }
}

/// Registro de traducción para historial
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TranslationRecord {
    pub id: uuid::Uuid,
    pub timestamp: chrono::DateTime<chrono::Local>,
    pub source_lang: Language,
    pub target_lang: Language,
    pub source_text: String,
    pub translated_text: String,
    pub source_type: SourceType,
    pub duration_ms: u64,
}

/// Tipo de fuente del texto
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SourceType {
    Text,
    Image,
    Clipboard,
    Camera,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum MobileTab {
    #[default]
    Translate,
    Ocr,
    History,
    Settings,
    Models,
}

/// Aplicación principal
pub struct TraductorApp {
    state: AppState,
    last_frame_time: Instant,
    translator_panel: TranslatorPanel,
    ocr_panel: OcrPanel,
    settings_panel: SettingsPanel,
    history_panel: HistoryPanel,
    models_panel: ModelsPanel,
    mobile_tab: MobileTab,
    desktop_logo: Option<egui::TextureHandle>,
    #[cfg(test)]
    desktop_bounds: Option<(egui::Vec2, egui::Rect)>,
    #[cfg(test)]
    mobile_bounds: Option<(egui::Rect, egui::Rect)>,
    #[cfg(feature = "global-hotkeys")]
    hotkeys: Option<(
        crate::utils::shortcuts::HotkeyManager,
        std::sync::mpsc::Receiver<crate::utils::shortcuts::HotkeyAction>,
    )>,
}

impl TraductorApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::from_settings(
            AppSettings::load().unwrap_or_default(),
            Self::load_history(),
        );
        #[cfg(feature = "global-hotkeys")]
        app.setup_hotkeys();
        app
    }

    fn from_settings(settings: AppSettings, records: Vec<TranslationRecord>) -> Self {
        let settings = Arc::new(RwLock::new(settings));

        let lang_detector = Arc::new(LanguageDetector::new());
        let translation_cache = TranslationCache::new(1000);
        let model_manager = Arc::new(ModelManager::new(
            AppSettings::models_dir().join("translation"),
            AppSettings::models_dir().join("ocr"),
        ));

        let translator = Arc::new(Translator::new(
            settings.read().translation.clone(),
            model_manager.clone(),
            translation_cache.clone(),
        ));

        let ocr_engine: Arc<dyn OcrEngine> = OcrFactory::create(settings.read().ocr.clone());

        let history = Arc::new(RwLock::new(records));

        let ui_state = Arc::new(RwLock::new(UiState::default()));
        let toasts = Arc::new(Mutex::new(
            crate::ui::components::Toasts::new()
                .with_anchor(crate::ui::components::Anchor::BottomRight)
                .with_margin(egui::Vec2::new(16.0, 16.0)),
        ));

        let state = AppState {
            settings,
            translator,
            ocr_engine,
            lang_detector,
            translation_cache,
            model_manager,
            ui_state,
            toasts,
            history,
        };

        let translator_panel = TranslatorPanel::new();
        let ocr_panel = OcrPanel::new();
        let settings_panel = SettingsPanel::new();
        let history_panel = HistoryPanel::new();

        info!("Aplicación inicializada correctamente");

        Self {
            state,
            last_frame_time: Instant::now(),
            translator_panel,
            ocr_panel,
            settings_panel,
            history_panel,
            models_panel: ModelsPanel::default(),
            mobile_tab: MobileTab::Translate,
            desktop_logo: None,
            #[cfg(test)]
            desktop_bounds: None,
            #[cfg(test)]
            mobile_bounds: None,
            #[cfg(feature = "global-hotkeys")]
            hotkeys: None,
        }
    }

    fn history_path() -> std::path::PathBuf {
        AppSettings::data_dir()
            .unwrap_or_else(|_| std::path::PathBuf::from("RustyTranslate"))
            .join("history.msgpack")
    }

    fn load_history() -> Vec<TranslationRecord> {
        let history_path = Self::history_path();

        // Migración: historial de la época "TraductorRust" (data_local_dir)
        if !history_path.exists() {
            let legacy_path = dirs::data_local_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("."))
                .join("TraductorRust")
                .join("history.msgpack");
            if legacy_path.exists() {
                if let Some(parent) = history_path.parent() {
                    std::fs::create_dir_all(parent).ok();
                }
                std::fs::copy(&legacy_path, &history_path).ok();
                info!("Historial migrado desde TraductorRust");
            }
        }

        if history_path.exists() {
            if let Ok(data) = std::fs::read(&history_path) {
                if let Ok(records) = rmp_serde::from_slice::<Vec<TranslationRecord>>(&data) {
                    info!("Historial cargado: {} registros", records.len());
                    return records;
                }
            }
        }
        Vec::new()
    }

    fn save_history(&self) {
        let history_path = Self::history_path();

        if let Some(parent) = history_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }

        let records = self.state.history.read().clone();
        if let Ok(data) = rmp_serde::to_vec(&records) {
            if let Err(e) = crate::utils::atomic_write(&history_path, &data) {
                tracing::warn!("No se pudo guardar el historial: {e}");
            }
        }
    }

    pub fn add_to_history(&self, record: TranslationRecord) {
        let mut history = self.state.history.write();
        history.insert(0, record);
        if history.len() > 1000 {
            history.truncate(1000);
        }
    }

    fn toast_success(&self, msg: &str) {
        self.state.toasts.lock().success(msg);
    }

    fn toast_error(&self, msg: &str) {
        self.state.toasts.lock().error(msg);
    }

    fn _toast_warning(&self, msg: &str) {
        self.state.toasts.lock().warning(msg);
    }

    fn toast_info(&self, msg: &str) {
        self.state.toasts.lock().info(msg);
    }
}

impl TraductorApp {
    #[cfg(feature = "global-hotkeys")]
    fn setup_hotkeys(&mut self) {
        use crate::utils::shortcuts::{parse_hotkey, HotkeyAction, HotkeyManager};
        self.hotkeys = None;
        let settings = self.state.settings.read().hotkeys.clone();
        if !settings.enabled {
            return;
        }
        let manager = match HotkeyManager::new() {
            Ok(manager) => manager,
            Err(e) => {
                self.toast_info(&format!(
                    "Atajos globales no disponibles en este entorno: {e}"
                ));
                return;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel();
        for (action, shortcut) in [
            (
                HotkeyAction::TranslateClipboard,
                settings.translate_clipboard,
            ),
            (HotkeyAction::OcrClipboard, settings.ocr_clipboard),
            (HotkeyAction::CaptureScreen, settings.capture_screen),
            (HotkeyAction::ToggleWindow, settings.toggle_window),
            (HotkeyAction::SwapLanguages, settings.swap_languages),
        ] {
            let Some((modifiers, key)) = parse_hotkey(&shortcut) else {
                self.toast_info(&format!("Atajo inválido: {shortcut}"));
                continue;
            };
            let tx = tx.clone();
            if let Err(e) = manager.register(action, modifiers, key, move || {
                let _ = tx.send(action);
            }) {
                self.toast_info(&format!("Atajo no registrado ({shortcut}): {e}"));
            }
        }
        self.hotkeys = Some((manager, rx));
    }

    #[cfg(feature = "global-hotkeys")]
    fn process_hotkeys(&mut self, ctx: &Context) {
        use crate::utils::shortcuts::HotkeyAction;
        let actions = if let Some((manager, rx)) = &self.hotkeys {
            manager.process_events();
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
            rx.try_iter().collect::<Vec<_>>()
        } else {
            vec![]
        };
        for action in actions {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            match action {
                HotkeyAction::TranslateClipboard => self.translate_clipboard(ctx),
                HotkeyAction::OcrClipboard => {
                    #[cfg(not(target_os = "android"))]
                    match arboard::Clipboard::new().and_then(|mut c| c.get_image()) {
                        Ok(data) => {
                            if let Some(img) = image::RgbaImage::from_raw(
                                data.width as u32,
                                data.height as u32,
                                data.bytes.into_owned(),
                            ) {
                                self.ocr_panel.load_image(img);
                                self.mobile_tab = MobileTab::Ocr;
                                self.state.ui_state.write().show_ocr = true;
                            }
                        }
                        Err(e) => self.toast_error(&format!("Portapapeles: {e}")),
                    }
                }
                HotkeyAction::CaptureScreen => self.capture_screen(),
                HotkeyAction::SwapLanguages => self.swap_languages(),
                HotkeyAction::ToggleWindow => {}
            }
        }
    }

    fn render(&mut self, ctx: &Context) {
        let _dt = self.last_frame_time.elapsed().as_secs_f32();
        self.last_frame_time = Instant::now();
        #[cfg(feature = "global-hotkeys")]
        self.process_hotkeys(ctx);

        #[cfg(target_os = "android")]
        for event in crate::android_bridge::poll(ctx) {
            match event {
                crate::android_bridge::BridgeEvent::Clipboard(text) if !text.trim().is_empty() => {
                    self.accept_mobile_text(text, SourceType::Clipboard);
                }
                crate::android_bridge::BridgeEvent::TypedText(text) => {
                    self.accept_mobile_text(text, SourceType::Text);
                }
                crate::android_bridge::BridgeEvent::HistoryFilter(text) => {
                    self.history_panel.set_mobile_filter(text);
                    self.mobile_tab = MobileTab::History;
                }
                crate::android_bridge::BridgeEvent::Clipboard(_) => {
                    self.toast_info("El portapapeles no contiene texto.")
                }
                crate::android_bridge::BridgeEvent::Image(img) => {
                    self.ocr_panel.load_image(img);
                    self.mobile_tab = MobileTab::Ocr;
                    self.state.ui_state.write().show_ocr = true;
                }
                crate::android_bridge::BridgeEvent::ImageError(e) => {
                    self.ocr_panel.report_image_error(e);
                    self.mobile_tab = MobileTab::Ocr;
                    self.state.ui_state.write().show_ocr = true;
                }
                crate::android_bridge::BridgeEvent::Error(e) => self.toast_error(&e),
            }
        }
        let theme = self.state.settings.read().ui.theme;
        ctx.set_theme(match theme {
            crate::settings::Theme::Light => egui::ThemePreference::Light,
            crate::settings::Theme::Dark => egui::ThemePreference::Dark,
            crate::settings::Theme::System => egui::ThemePreference::System,
        });
        let ui_settings = self.state.settings.read().ui.clone();
        let font_cap = if cfg!(target_os = "android") || ctx.screen_rect().width() < 600.0 {
            16.0
        } else {
            24.0
        };
        ctx.style_mut(|style| {
            for text_style in [egui::TextStyle::Body, egui::TextStyle::Button] {
                if let Some(font) = style.text_styles.get_mut(&text_style) {
                    font.size = ui_settings.font_size.clamp(10.0, font_cap);
                }
            }
            style.animation_time = if ui_settings.animations { 0.12 } else { 0.0 };
        });
        self.state.toasts.lock().show(ctx);

        // Android always uses the mobile layout, including landscape.
        // Narrow desktop windows use the same adaptive panels and enter text via egui.
        if cfg!(target_os = "android") || ctx.screen_rect().width() < 600.0 {
            #[cfg(not(target_os = "android"))]
            if self.settings_panel.leave_desktop() {
                self.toast_info("Cambios de Ajustes no guardados descartados.");
            }
            self.render_mobile(ctx);
            self.flush_ui_state(ctx);
            return;
        }

        let palette = crate::ui::desktop::Palette::new(ctx.style().visuals.dark_mode);
        self.ensure_original_logo(ctx);
        // Menú superior
        egui::TopBottomPanel::top("menu_bar")
            .frame(
                egui::Frame::none()
                    .fill(palette.sidebar)
                    .inner_margin(egui::Margin::symmetric(16.0, 8.0)),
            )
            .show(ctx, |ui| {
                palette.style(ui);
                egui::menu::bar(ui, |ui| {
                    ui.menu_button("Archivo", |ui| {
                        if ui.button("Nuevo").clicked() {
                            self.translator_panel.clear();
                            self.mobile_tab = MobileTab::Translate;
                            ui.close_menu();
                        }
                        if ui.button("Abrir imagen…").clicked() {
                            self.state.ui_state.write().request_image_open = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Salir").clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });

                    ui.menu_button("Editar", |ui| {
                        if ui.button("Intercambiar idiomas").clicked() {
                            self.swap_languages();
                            ui.close_menu();
                        }
                        if ui.button("Traducir portapapeles").clicked() {
                            self.translate_clipboard(ui.ctx());
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Herramientas", |ui| {
                        if ui.button("Modelos offline…").clicked() {
                            self.models_panel.select_for_current(&self.state);
                            self.mobile_tab = MobileTab::Models;
                            ui.close_menu();
                        }
                        if ui.button("Capturar pantalla").clicked() {
                            self.capture_screen();
                            ui.close_menu();
                        }
                        if ui.button("Configuración…").clicked() {
                            self.mobile_tab = MobileTab::Settings;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Ayuda", |ui| {
                        if ui.button("Acerca de").clicked() {
                            self.state.ui_state.write().show_about = true;
                            ui.close_menu();
                        }
                    });
                });
            });

        let tabs = [
            (MobileTab::Translate, "Traductor"),
            (MobileTab::Ocr, "OCR / Imagen"),
            (MobileTab::History, "Historial"),
        ];
        let toolbar =
            self.state.settings.read().ui.show_toolbar && ctx.screen_rect().width() >= 880.0;
        if toolbar {
            egui::SidePanel::left("desktop_sidebar")
                .exact_width(232.0)
                .resizable(false)
                .frame(
                    egui::Frame::none()
                        .fill(palette.sidebar)
                        .inner_margin(egui::Margin::same(16.0)),
                )
                .show(ctx, |ui| {
                    palette.style(ui);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if let Some(logo) = &self.desktop_logo {
                                ui.add(
                                    egui::Image::new(logo)
                                        .fit_to_exact_size(egui::vec2(40.0, 40.0)),
                                );
                            }
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new("RustyTranslate").size(17.0).strong());
                                ui.label(
                                    egui::RichText::new("ROCAN Studio")
                                        .size(12.0)
                                        .color(palette.muted),
                                );
                            });
                        });
                        ui.add_space(24.0);
                        ui.label(
                            egui::RichText::new("ESPACIO DE TRABAJO")
                                .size(11.0)
                                .color(palette.muted),
                        );
                        for (tab, label) in tabs {
                            if ui
                                .add_sized(
                                    [ui.available_width(), 40.0],
                                    egui::Button::new(label)
                                        .rounding(8.0)
                                        .wrap()
                                        .selected(self.mobile_tab == tab),
                                )
                                .clicked()
                            {
                                self.mobile_tab = tab;
                            }
                        }
                        ui.add_space(24.0);
                        ui.label(
                            egui::RichText::new("ACCIONES RÁPIDAS")
                                .size(11.0)
                                .color(palette.muted),
                        );
                        if ui
                            .add_sized(
                                [ui.available_width(), 40.0],
                                egui::Button::new("Traducir portapapeles").wrap(),
                            )
                            .clicked()
                        {
                            self.translate_clipboard(ui.ctx());
                        }
                        if ui
                            .add_sized(
                                [ui.available_width(), 40.0],
                                egui::Button::new("Capturar pantalla").wrap(),
                            )
                            .clicked()
                        {
                            self.capture_screen();
                        }
                        if ui
                            .add_sized(
                                [ui.available_width(), 40.0],
                                egui::Button::new("Modelos offline")
                                    .wrap()
                                    .rounding(8.0)
                                    .selected(self.mobile_tab == MobileTab::Models),
                            )
                            .clicked()
                        {
                            self.models_panel.select_for_current(&self.state);
                            self.mobile_tab = MobileTab::Models;
                        }
                        if ui
                            .add_sized(
                                [ui.available_width(), 40.0],
                                egui::Button::new("Ajustes")
                                    .wrap()
                                    .rounding(8.0)
                                    .selected(self.mobile_tab == MobileTab::Settings),
                            )
                            .clicked()
                        {
                            self.mobile_tab = MobileTab::Settings;
                        }
                        ui.add_space(16.0);
                        ui.hyperlink_to("GitHub", "https://github.com/Rocan2007yt/RustyTranslate");
                    });
                });
        }
        if self.state.settings.read().ui.show_statusbar {
            egui::TopBottomPanel::bottom("desktop_status")
                .frame(
                    egui::Frame::none()
                        .fill(palette.sidebar)
                        .inner_margin(egui::Margin::symmetric(16.0, 8.0)),
                )
                .show(ctx, |ui| {
                    palette.style(ui);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("Procesamiento local")
                                .size(12.0)
                                .color(palette.muted),
                        );
                        let (trans, ocr) = (
                            self.state.translator.is_ready(),
                            self.state.ocr_engine.is_ready(),
                        );
                        let label = if trans && ocr {
                            "Modelos listos"
                        } else if trans || ocr {
                            "Modelos parciales"
                        } else {
                            "Modelos faltantes"
                        };
                        ui.colored_label(
                            if trans && ocr {
                                palette.text
                            } else {
                                ui.visuals().warn_fg_color
                            },
                            label,
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.small(format!("ROCAN Studio  ·  v{}", env!("CARGO_PKG_VERSION")));
                        });
                    });
                });
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(palette.background)
                    .inner_margin(egui::Margin::same(24.0)),
            )
            .show(ctx, |ui| {
                palette.style(ui);
                palette.ambient(ui);
                if !toolbar {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(logo) = &self.desktop_logo {
                            ui.add(
                                egui::Image::new(logo).fit_to_exact_size(egui::vec2(32.0, 32.0)),
                            );
                        }
                        for (tab, label) in tabs.into_iter().chain([
                            (MobileTab::Settings, "Ajustes"),
                            (MobileTab::Models, "Modelos offline"),
                        ]) {
                            if ui.selectable_label(self.mobile_tab == tab, label).clicked() {
                                if tab == MobileTab::Models && self.mobile_tab != MobileTab::Models
                                {
                                    self.models_panel.select_for_current(&self.state);
                                }
                                self.mobile_tab = tab;
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
                if self.mobile_tab != MobileTab::Settings && self.settings_panel.leave_desktop() {
                    self.toast_info("Cambios de Ajustes no guardados descartados.");
                }
                // Poll work even while another screen is visible.
                if self.mobile_tab != MobileTab::Translate {
                    self.translator_panel.poll_desktop(ui.ctx(), &self.state);
                }
                if self.mobile_tab != MobileTab::Ocr {
                    self.ocr_panel.poll_result(&self.state);
                }
                self.models_panel.poll();
                let available_height = ui.available_height();
                let scroll = egui::ScrollArea::vertical()
                    .id_salt(format!("desktop_page_{:?}", self.mobile_tab))
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.mobile_tab {
                        MobileTab::Translate => {
                            palette.heading(
                                ui,
                                "Traductor",
                                "Traduce texto de forma privada, sin conexión.",
                            );
                            self.translator_panel.show_desktop(
                                ui,
                                &self.state,
                                &palette,
                                available_height,
                            );
                        }
                        MobileTab::Ocr => {
                            palette.heading(
                                ui,
                                "OCR / Imagen",
                                "Extrae el texto de una imagen y tradúcelo.",
                            );
                            palette.card().show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                let (mut source, mut target) = {
                                    let settings = self.state.settings.read();
                                    (
                                        settings.translation.source_lang,
                                        settings.translation.target_lang,
                                    )
                                };
                                ui.horizontal_wrapped(|ui| {
                                    self.language_combo(ui, "De:", &mut source, true);
                                    if ui
                                        .add_enabled(
                                            source != Language::Auto,
                                            egui::Button::new("Cambiar"),
                                        )
                                        .clicked()
                                    {
                                        std::mem::swap(&mut source, &mut target);
                                    }
                                    self.language_combo(ui, "A:", &mut target, false);
                                });
                                self.state.set_languages(source, target);
                                self.ocr_panel.show(ui, &self.state);
                            });
                        }
                        MobileTab::History => {
                            palette.heading(
                                ui,
                                "Historial",
                                "Consulta, busca y exporta tus traducciones guardadas.",
                            );
                            palette.card().show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                self.history_panel.show(ui, &self.state);
                            });
                        }
                        MobileTab::Settings => {
                            palette.heading(ui, "Ajustes", "Configura RustyTranslate a tu medida.");
                            self.settings_panel.show_desktop(ui, &self.state, &palette);
                        }
                        MobileTab::Models => {
                            palette.heading(
                                ui,
                                "Modelos offline",
                                "Gestiona los idiomas disponibles sin conexión.",
                            );
                            self.models_panel.show_desktop(ui, &self.state, &palette);
                        }
                    });
                #[cfg(test)]
                {
                    self.desktop_bounds = Some((scroll.content_size, scroll.inner_rect));
                }
                #[cfg(not(test))]
                let _ = scroll;
                if self.models_panel.take_installed() {
                    self.translator_panel.retry();
                }
                let (mut about, open_image) = {
                    let mut state = self.state.ui_state.write();
                    (
                        state.show_about,
                        std::mem::take(&mut state.request_image_open),
                    )
                };
                if about {
                    self.show_about_dialog(ui, &mut about);
                }
                {
                    let mut state = self.state.ui_state.write();
                    state.show_about = about;
                }
                if open_image {
                    self.handle_image_open_dialog(ui.ctx());
                }
            });

        self.flush_ui_state(ctx);
    }

    fn accept_mobile_text(&mut self, text: String, kind: SourceType) {
        self.translator_panel.set_text(text, kind);
        self.mobile_tab = MobileTab::Translate;
        self.state.ui_state.write().show_translator = true;
    }

    fn ensure_original_logo(&mut self, ctx: &Context) {
        if self.desktop_logo.is_none() {
            if let Ok(logo) = image::load_from_memory(include_bytes!("../assets/icons/icon.png")) {
                let logo = logo.thumbnail(96, 96).to_rgba8();
                self.desktop_logo = Some(ctx.load_texture(
                    "rustytranslate-original-logo",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [logo.width() as usize, logo.height() as usize],
                        logo.as_raw(),
                    ),
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
    }

    fn render_mobile(&mut self, ctx: &Context) {
        use crate::ui::{desktop::Palette, mobile};
        self.ensure_original_logo(ctx);
        self.models_panel.poll();
        let palette = Palette::new(ctx.style().visuals.dark_mode);
        let short = ctx.screen_rect().height() < 440.0;
        egui::TopBottomPanel::top("mobile_header")
            .exact_height(if short { 40.0 } else { 48.0 })
            .frame(mobile::shell(&palette))
            .show(ctx, |ui| {
                mobile::style(&palette, ui);
                ui.horizontal(|ui| {
                    if let Some(logo) = &self.desktop_logo {
                        let size = if short { 24.0 } else { 32.0 };
                        ui.add(egui::Image::new(logo).fit_to_exact_size(egui::vec2(size, size)));
                    }
                    ui.label(
                        egui::RichText::new("RustyTranslate")
                            .size(if short { 15.0 } else { 18.0 })
                            .strong()
                            .color(palette.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                mobile::action(if self.mobile_tab == MobileTab::Models {
                                    "Volver"
                                } else {
                                    "Modelos"
                                })
                                .min_size(egui::vec2(64.0, 32.0)),
                            )
                            .clicked()
                        {
                            if self.mobile_tab == MobileTab::Models {
                                self.mobile_tab = MobileTab::Translate;
                            } else {
                                self.models_panel.select_for_current(&self.state);
                                self.mobile_tab = MobileTab::Models;
                            }
                        }
                    });
                });
            });
        egui::TopBottomPanel::bottom("mobile_navigation")
            .exact_height(if short { 40.0 } else { 48.0 })
            .frame(mobile::shell(&palette))
            .show(ctx, |ui| {
                mobile::style(&palette, ui);
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.columns(4, |cols| {
                    for (col, (tab, label)) in cols.iter_mut().zip([
                        (MobileTab::Translate, "Traducir"),
                        (MobileTab::Ocr, "OCR"),
                        (MobileTab::History, "Historial"),
                        (MobileTab::Settings, "Ajustes"),
                    ]) {
                        let selected = self.mobile_tab == tab;
                        // Compact navigation labels remain within a 320-point phone even
                        // when the user has selected the largest body font.
                        let anim = ctx.animate_bool_with_time(
                            egui::Id::new(("mobile_nav_selection", label)),
                            selected,
                            ctx.style().animation_time,
                        );
                        let button = mobile::action(label)
                            .selected(selected)
                            .fill(palette.inset.lerp_to_gamma(palette.selected, anim))
                            .stroke(egui::Stroke::new(
                                1.0,
                                palette.border.lerp_to_gamma(palette.accent, anim),
                            ));
                        let response = col.add_sized(
                            [col.available_width(), if short { 32.0 } else { 40.0 }],
                            button,
                        );
                        if response.clicked() {
                            self.mobile_tab = tab;
                        }
                        if anim > 0.0 {
                            let y = response.rect.bottom() - 3.0;
                            let x = response.rect.center().x;
                            let radius = 8.0 * anim;
                            col.painter().line_segment(
                                [egui::pos2(x - radius, y), egui::pos2(x + radius, y)],
                                egui::Stroke::new(2.0_f32, palette.accent.gamma_multiply(anim)),
                            );
                        }
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(palette.background)
                    .inner_margin(egui::Margin::same(8.0)),
            )
            .show(ctx, |ui| {
                mobile::style(&palette, ui);
                palette.ambient(ui);
                // No page-level ScrollArea. Each screen reserves space for its
                // controls and scrolls only text results / record lists.
                match self.mobile_tab {
                    MobileTab::Translate => {
                        if self.translator_panel.show_mobile(ui, &self.state) {
                            self.models_panel.select_for_current(&self.state);
                            self.mobile_tab = MobileTab::Models;
                        }
                    }
                    MobileTab::Ocr => self.ocr_panel.show_mobile(ui, &self.state),
                    MobileTab::History => self.history_panel.show_mobile(ui, &self.state),
                    MobileTab::Settings => {
                        if self.settings_panel.show_mobile(ui, &self.state) {
                            self.models_panel.select_for_current(&self.state);
                            self.mobile_tab = MobileTab::Models;
                        }
                    }
                    MobileTab::Models => self.models_panel.show_mobile(ui, &self.state),
                }
                if self.models_panel.take_installed() {
                    self.translator_panel.retry();
                }
                #[cfg(test)]
                {
                    self.mobile_bounds = Some((ui.min_rect(), ui.max_rect()));
                }
            });
    }

    fn flush_ui_state(&mut self, ctx: &Context) {
        // Guardar configuración si cambió
        let (settings_changed, needs_repaint, engines_changed, history_changed) = {
            let mut state = self.state.ui_state.write();
            (
                std::mem::take(&mut state.settings_changed),
                std::mem::take(&mut state.needs_repaint),
                std::mem::take(&mut state.engines_changed),
                std::mem::take(&mut state.history_changed),
            )
        };
        if history_changed {
            self.save_history();
        }
        if engines_changed {
            self.state.ocr_engine = OcrFactory::create(self.state.settings.read().ocr.clone());
            self.translator_panel.retry();
            #[cfg(feature = "global-hotkeys")]
            self.setup_hotkeys();
            ctx.request_repaint();
        }
        if settings_changed {
            if let Err(e) = self.state.settings.read().save() {
                self.toast_error(&format!("Error guardando configuración: {e}"));
            }
        }
        if needs_repaint {
            ctx.request_repaint();
        }
    }
}

impl eframe::App for TraductorApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        info!("Cerrando aplicación...");
        self.save_history();
        self.state.settings.write().save().ok();
        self.state.translator.shutdown();
        info!("Aplicación cerrada correctamente");
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        self.save_history();
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        self.state
            .settings
            .read()
            .advanced
            .auto_save_interval
            .max(std::time::Duration::from_secs(5))
    }
}

impl TraductorApp {
    fn language_combo(&self, ui: &mut egui::Ui, label: &str, lang: &mut Language, is_source: bool) {
        ui.label(label);
        egui::ComboBox::from_id_salt(format!(
            "lang_combo_{}",
            if is_source { "src" } else { "tgt" }
        ))
        .selected_text(format!("{} {}", lang.flag(), lang.name()))
        .show_ui(ui, |ui| {
            for lang_option in Language::common() {
                if !is_source && lang_option == Language::Auto {
                    continue;
                }
                ui.selectable_value(
                    lang,
                    lang_option,
                    format!("{} {}", lang_option.flag(), lang_option.name()),
                );
            }
        });
    }

    fn swap_languages(&self) {
        let (source, target) = {
            let settings = self.state.settings.read();
            (
                settings.translation.source_lang,
                settings.translation.target_lang,
            )
        };
        // Auto is valid only on the source side.
        if source == Language::Auto {
            self.toast_info("Selecciona primero un idioma de origen para intercambiar.");
            return;
        }
        self.state.set_languages(target, source);
        self.toast_success("Idiomas intercambiados");
    }

    #[cfg(target_os = "android")]
    fn translate_clipboard(&mut self, ctx: &egui::Context) {
        if let Err(e) = crate::android_bridge::read_clipboard(ctx) {
            self.toast_error(&e.to_string());
        }
    }

    #[cfg(not(target_os = "android"))]
    fn translate_clipboard(&mut self, _ctx: &egui::Context) {
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) {
            Ok(text) if !text.trim().is_empty() => {
                self.translator_panel.set_text(text, SourceType::Clipboard);
                self.mobile_tab = MobileTab::Translate;
                self.state.ui_state.write().show_translator = true;
            }
            Ok(_) => self.toast_info("El portapapeles no contiene texto."),
            Err(e) => self.toast_error(&format!("Error accediendo al portapapeles: {e}")),
        }
    }

    fn capture_screen(&self) {
        self.toast_info("Usa la captura de tu sistema (Win+Shift+S, Cmd+Shift+4 o Impr Pant); pega la imagen en OCR o abre el archivo guardado.");
    }

    #[cfg(target_os = "android")]
    fn handle_image_open_dialog(&mut self, ctx: &egui::Context) {
        if let Err(e) = crate::android_bridge::pick_image(ctx) {
            self.toast_error(&e.to_string());
        }
    }

    #[cfg(not(target_os = "android"))]
    fn handle_image_open_dialog(&mut self, _ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Imágenes",
                &["png", "jpg", "jpeg", "bmp", "tiff", "webp", "gif"],
            )
            .pick_file()
        {
            match crate::utils::image::load_image(&path) {
                Ok(img) => {
                    self.ocr_panel.load_image(img);
                    self.mobile_tab = MobileTab::Ocr;
                    self.state.ui_state.write().show_ocr = true;
                }
                Err(e) => self.toast_error(&format!("No se pudo abrir la imagen: {e}")),
            }
        }
    }

    fn show_about_dialog(&self, ui: &mut egui::Ui, open: &mut bool) {
        egui::Window::new("ℹ️ Acerca de RustyTranslate")
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui.ctx(), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(16.0);
                    ui.heading("🌐 RustyTranslate");
                    ui.label(format!("Versión {}", env!("CARGO_PKG_VERSION")));
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.label("Traductor nativo offline con OCR integrado");
                    ui.label("Construido con ❤️ en Rust");
                    ui.add_space(8.0);
                    ui.label("Tecnologías:");
                    ui.label("• egui - GUI inmediata nativa");
                    ui.label("• ONNX Runtime - OCR PP-OCRv4");
                    ui.label("• Marian OPUS-MT - Traducción offline");
                    ui.label("• lingua-rs - Detección de idioma");
                    ui.add_space(16.0);
                    if ui.button("Cerrar").clicked() {
                        *open = false;
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn initial_frame_does_not_deadlock() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut app = TraductorApp::from_settings(AppSettings::default(), vec![]);
            let ctx = egui::Context::default();
            let _ = ctx.run(egui::RawInput::default(), |ctx| app.render(ctx));
            tx.send(()).unwrap();
        });
        assert!(
            rx.recv_timeout(std::time::Duration::from_secs(30)).is_ok(),
            "initial GUI frame blocked"
        );
    }
    fn test_frame(app: &mut TraductorApp, ctx: &Context, size: [f32; 2], events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(size[0], size[1]),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.render(ctx));
    }

    #[test]
    fn desktop_pages_fit_and_keep_single_navigation() {
        let mut app = TraductorApp::from_settings(AppSettings::default(), vec![]);
        let ctx = egui::Context::default();
        for theme in [crate::settings::Theme::Light, crate::settings::Theme::Dark] {
            app.state.settings.write().ui.theme = theme;
            for size in [[1200.0, 800.0], [880.0, 560.0], [640.0, 480.0]] {
                for tab in [
                    MobileTab::Translate,
                    MobileTab::Ocr,
                    MobileTab::History,
                    MobileTab::Settings,
                    MobileTab::Models,
                ] {
                    app.mobile_tab = tab;
                    // Repeated frame settles egui's scroll and panel geometry.
                    for _ in 0..2 {
                        test_frame(&mut app, &ctx, size, vec![]);
                    }
                    assert_eq!(app.mobile_tab, tab);
                    let (content, viewport) = app.desktop_bounds.unwrap();
                    assert!(
                        content.x <= viewport.width() + 2.0,
                        "{tab:?} at {size:?}: width {content:?} / {viewport:?}"
                    );
                    if size[0] == 1200.0 && tab == MobileTab::Translate {
                        assert!(
                            content.y <= viewport.height() + 2.0,
                            "translation page overflow {content:?} / {viewport:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn desktop_settings_sections_and_model_errors_fit() {
        let mut app = TraductorApp::from_settings(AppSettings::default(), vec![]);
        let ctx = egui::Context::default();
        for theme in [crate::settings::Theme::Light, crate::settings::Theme::Dark] {
            app.state.settings.write().ui.theme = theme;
            for size in [[1200.0, 800.0], [800.0, 600.0], [640.0, 480.0]] {
                app.mobile_tab = MobileTab::Settings;
                for page in [
                    0,
                    1,
                    2,
                    #[cfg(feature = "global-hotkeys")]
                    3,
                ] {
                    app.settings_panel.set_test_desktop_page(page);
                    for _ in 0..2 {
                        test_frame(&mut app, &ctx, size, vec![]);
                    }
                    let (content, viewport) = app.desktop_bounds.unwrap();
                    assert!(
                        content.x <= viewport.width() + 2.0,
                        "Settings {page:?} width overflow: {content:?} / {viewport:?}"
                    );
                }
                app.mobile_tab = MobileTab::Models;
                app.models_panel.set_test_desktop_status(Some(0.42), None);
                for _ in 0..2 {
                    test_frame(&mut app, &ctx, size, vec![]);
                }
                let (content, viewport) = app.desktop_bounds.unwrap();
                assert!(
                    content.x <= viewport.width() + 2.0,
                    "Model progress width overflow: {content:?} / {viewport:?}"
                );
                app.models_panel.set_test_desktop_status(None, Some("No se pudo instalar: modelo no disponible. Revisa la conexión y vuelve a intentarlo.".into()));
                for _ in 0..2 {
                    test_frame(&mut app, &ctx, size, vec![]);
                }
                let (content, viewport) = app.desktop_bounds.unwrap();
                assert!(
                    content.x <= viewport.width() + 2.0,
                    "Model error width overflow: {content:?} / {viewport:?}"
                );
            }
        }
    }

    #[test]
    fn mobile_liquid_glass_panels_keep_visible_controls_in_all_themes() {
        let mut app = TraductorApp::from_settings(AppSettings::default(), vec![]);
        let ctx = egui::Context::default();
        fn visible(shape: &egui::Shape, clip: egui::Rect, phrase: &str) -> bool {
            match shape {
                egui::Shape::Text(text) => {
                    let r = shape.visual_bounding_rect();
                    text.galley.text().contains(phrase) && clip.expand(1.5).contains_rect(r)
                }
                egui::Shape::Vec(shapes) => shapes.iter().any(|s| visible(s, clip, phrase)),
                _ => false,
            }
        }
        let sizes = [
            [320.0, 560.0],
            [360.0, 640.0],
            [393.0, 780.0],
            [360.0, 420.0],
            [640.0, 360.0],
        ];
        for theme in [crate::settings::Theme::Light, crate::settings::Theme::Dark] {
            app.state.settings.write().ui.theme = theme;
            for font in [12.0, 16.0] {
                app.state.settings.write().ui.font_size = font;
                for size in sizes {
                    let screen =
                        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0], size[1]));
                    for (tab, labels) in [
                        (
                            MobileTab::Translate,
                            &["Original", "Escribir", "Traducción", "Copiar"][..],
                        ),
                        (
                            MobileTab::Ocr,
                            &["OCR de imagen", "Elegir imagen", "Procesar", "Limpiar"][..],
                        ),
                        (MobileTab::History, &["registros", "Limpiar"][..]),
                        (MobileTab::Settings, &["Interfaz", "OCR", "Traductor"][..]),
                        (
                            MobileTab::Models,
                            &["Catálogo de idiomas", "Descargar modelo"][..],
                        ),
                    ] {
                        app.mobile_tab = tab;
                        app.models_panel.set_test_desktop_status(None, None);
                        app.ocr_panel.load_image(image::RgbaImage::from_pixel(
                            120,
                            400,
                            image::Rgba([255, 255, 255, 255]),
                        ));
                        let render = |app: &mut TraductorApp| {
                            ctx.run(
                                egui::RawInput {
                                    screen_rect: Some(screen),
                                    ..Default::default()
                                },
                                |ctx| {
                                    ctx.set_theme(match theme {
                                        crate::settings::Theme::Light => {
                                            egui::ThemePreference::Light
                                        }
                                        _ => egui::ThemePreference::Dark,
                                    });
                                    ctx.style_mut(|style| {
                                        for text_style in
                                            [egui::TextStyle::Body, egui::TextStyle::Button]
                                        {
                                            if let Some(f) = style.text_styles.get_mut(&text_style)
                                            {
                                                f.size = font;
                                            }
                                        }
                                    });
                                    app.render_mobile(ctx);
                                },
                            )
                        };
                        let _ = render(&mut app);
                        let frame = render(&mut app);
                        let (used, available) = app.mobile_bounds.unwrap();
                        assert!(
                            used.max.y <= available.max.y + 2.0
                                && used.max.x <= available.max.x + 2.0,
                            "{tab:?} {size:?} {theme:?} {font}: {used:?} / {available:?}"
                        );
                        for label in ["RustyTranslate", "Traducir", "OCR", "Historial", "Ajustes"]
                            .iter()
                            .chain(labels.iter())
                        {
                            assert!(frame.shapes.iter().any(|s|visible(&s.shape,s.clip_rect,*label)),"{tab:?} {size:?} {theme:?} {font}: label {label:?} not completely painted");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn mobile_preferences_and_model_states_remain_usable() {
        let mut app = TraductorApp::from_settings(AppSettings::default(), vec![]);
        let ctx = egui::Context::default();
        for size in [[320.0, 560.0], [393.0, 780.0], [640.0, 360.0]] {
            let frame = |app: &mut TraductorApp| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(size[0], size[1]),
                        )),
                        ..Default::default()
                    },
                    |ctx| app.render_mobile(ctx),
                )
            };
            app.mobile_tab = MobileTab::Settings;
            for page in 0..3 {
                app.settings_panel.set_test_mobile_page(page);
                let _ = frame(&mut app);
                let (used, available) = app.mobile_bounds.unwrap();
                assert!(
                    available.expand(2.0).contains_rect(used),
                    "settings page {page} {size:?} overflow {used:?}"
                );
            }
            app.mobile_tab = MobileTab::Models;
            for (progress,error) in [(Some(0.42),None),(None,Some("No se pudo instalar: modelo no disponible. Revisa la conexión y vuelve a intentarlo.".into()))]{
                app.models_panel.set_test_desktop_status(progress,error);
                let _=frame(&mut app);
                let (used,available)=app.mobile_bounds.unwrap();
                assert!(available.expand(2.0).contains_rect(used),"models {size:?} overflow {used:?}");
            }
        }
    }

    #[test]
    fn mobile_portrait_keyboard_and_landscape_tabs_fit() {
        let mut app = TraductorApp::from_settings(AppSettings::default(), vec![]);
        let ctx = egui::Context::default();
        for size in [
            [360.0, 800.0],
            [320.0, 640.0],
            [360.0, 420.0],
            [800.0, 360.0],
        ] {
            // Landscape falls under the mobile route on Android; exercise that
            // route directly on a desktop test build to avoid its desktop branch.
            for tab in [
                MobileTab::Translate,
                MobileTab::Ocr,
                MobileTab::History,
                MobileTab::Settings,
                MobileTab::Models,
            ] {
                app.mobile_tab = tab;
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(size[0], size[1]),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| app.render_mobile(ctx));
                let (used, available) = app.mobile_bounds.unwrap();
                assert!(
                    used.max.y <= available.max.y + 2.0,
                    "{tab:?} at {size:?}: used {used:?}, available {available:?}"
                );
                assert!(
                    used.max.x <= available.max.x + 2.0,
                    "{tab:?} width overflow at {size:?}: {used:?} / {available:?}"
                );
            }
        }
    }

    #[cfg(latin_ocr_embedded)]
    #[test]
    fn mobile_ocr_portrait_image_process_and_visible_result() {
        let mut settings = AppSettings::default();
        // Same-language OCR requires no downloaded translation model; the
        // actual OCR pipeline is still the bundled native ONNX engine.
        settings.translation.source_lang = Language::Spanish;
        settings.translation.target_lang = Language::Spanish;
        let mut app = TraductorApp::from_settings(settings, vec![]);
        let ctx = egui::Context::default();
        app.mobile_tab = MobileTab::Ocr;
        app.ocr_panel.load_image(
            image::load_from_memory(include_bytes!("../tests/fixtures/ocr-portrait.png"))
                .unwrap()
                .to_rgba8(),
        );
        let sizes = [
            [360.0, 800.0],
            [320.0, 640.0],
            [360.0, 420.0],
            [800.0, 360.0],
        ];
        let render = |app: &mut TraductorApp, ctx: &Context, size: [f32; 2], events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(size[0], size[1]),
                )),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.render_mobile(ctx));
            let (used, available) = app.mobile_bounds.unwrap();
            let result = app.ocr_panel.test_results_rect();
            assert!(
                used.max.y <= available.max.y + 2.0 && used.max.x <= available.max.x + 2.0,
                "OCR overflow at {size:?}: {used:?} / {available:?}"
            );
            assert!(
                result.min.y < available.max.y - 20.0 && result.max.y <= available.max.y + 2.0,
                "OCR result hidden at {size:?}: {result:?} / {available:?}"
            );
        };
        for size in sizes {
            render(&mut app, &ctx, size, vec![]);
        }
        render(&mut app, &ctx, sizes[0], vec![]);
        let pos = app.ocr_panel.test_process_rect().center();
        let pointer = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        render(
            &mut app,
            &ctx,
            sizes[0],
            vec![egui::Event::PointerMoved(pos), pointer(true)],
        );
        render(&mut app, &ctx, sizes[0], vec![pointer(false)]);
        assert!(
            app.ocr_panel.test_active() || app.ocr_panel.test_result().is_some(),
            "Procesar did not initiate recognition"
        );
        let start = std::time::Instant::now();
        while app.ocr_panel.test_result().is_none()
            && app.ocr_panel.test_error().is_none()
            && start.elapsed() < std::time::Duration::from_secs(90)
        {
            std::thread::sleep(std::time::Duration::from_millis(100));
            render(&mut app, &ctx, sizes[0], vec![]);
        }
        let result = app
            .ocr_panel
            .test_result()
            .unwrap_or_else(|| panic!("OCR failed: {:?}", app.ocr_panel.test_error()));
        eprintln!("Dense portrait OCR result: {result}");
        for expected in [
            "404",
            "Página no encontrada",
            "Pingüino, año y canción 4827",
            "Hola mundo 9135",
        ] {
            assert!(
                result.contains(expected),
                "OCR missing {expected:?} in {result:?}"
            );
        }
        for size in sizes {
            render(&mut app, &ctx, size, vec![]);
        }
        // A selected image without text must expose its full error inside the
        // same bounded results area rather than an inaccessible hover tooltip.
        while app.ocr_panel.test_active() && start.elapsed() < std::time::Duration::from_secs(100) {
            std::thread::sleep(std::time::Duration::from_millis(100));
            render(&mut app, &ctx, sizes[0], vec![]);
        }
        app.ocr_panel.load_image(image::RgbaImage::from_pixel(
            440,
            900,
            image::Rgba([255, 255, 255, 255]),
        ));
        render(&mut app, &ctx, sizes[0], vec![]);
        let pos = app.ocr_panel.test_process_rect().center();
        let pointer = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        render(
            &mut app,
            &ctx,
            sizes[0],
            vec![egui::Event::PointerMoved(pos), pointer(true)],
        );
        render(&mut app, &ctx, sizes[0], vec![pointer(false)]);
        let start = std::time::Instant::now();
        while app.ocr_panel.test_error().is_none()
            && start.elapsed() < std::time::Duration::from_secs(30)
        {
            std::thread::sleep(std::time::Duration::from_millis(100));
            render(&mut app, &ctx, sizes[0], vec![]);
        }
        assert_eq!(
            app.ocr_panel.test_error(),
            Some("No se detectó texto en la imagen")
        );
        for size in sizes {
            render(&mut app, &ctx, size, vec![]);
        }
    }

    #[test]
    fn mobile_unsupported_image_error_remains_visible() {
        let mut app = TraductorApp::from_settings(AppSettings::default(), vec![]);
        let ctx = egui::Context::default();
        let error = crate::utils::image::load_image_bytes(include_bytes!(
            "../tests/fixtures/ocr-unsupported.avif"
        ))
        .unwrap_err()
        .to_string();
        app.mobile_tab = MobileTab::Ocr;
        app.ocr_panel.report_image_error(error.clone());
        fn visible_text(shape: &egui::Shape, phrase: &str) -> bool {
            match shape {
                egui::Shape::Text(text) => text.galley.text().contains(phrase),
                egui::Shape::Vec(shapes) => shapes.iter().any(|shape| visible_text(shape, phrase)),
                _ => false,
            }
        }
        for size in [[320.0, 640.0], [360.0, 420.0], [800.0, 360.0]] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(size[0], size[1]),
                )),
                ..Default::default()
            };
            let frame = ctx.run(input, |ctx| app.render_mobile(ctx));
            let result = app.ocr_panel.test_results_rect();
            assert!(
                frame
                    .shapes
                    .iter()
                    .any(|shape| shape.clip_rect.intersects(result)
                        && visible_text(&shape.shape, "Formato de imagen no compatible")),
                "persistent OCR error was not painted at {size:?}"
            );
            assert_eq!(app.ocr_panel.test_error(), Some(error.as_str()));
            let (used, available) = app.mobile_bounds.unwrap();
            assert!(used.max.y <= available.max.y + 2.0 && result.max.y <= available.max.y + 2.0);
        }
    }

    #[test]
    fn mobile_native_commit_and_egui_text_events_update_source() {
        let mut app = TraductorApp::from_settings(AppSettings::default(), vec![]);
        let ctx = egui::Context::default();
        app.accept_mobile_text("Pingüino, año y canción".into(), SourceType::Text);
        test_frame(&mut app, &ctx, [360.0, 800.0], vec![]);
        assert_eq!(
            app.translator_panel.source_text(),
            "Pingüino, año y canción"
        );
        // Clearing and ordinary egui keyboard events on the desktop/narrow
        // fallback also reach the identical source state.
        app.accept_mobile_text(String::new(), SourceType::Text);
        test_frame(&mut app, &ctx, [360.0, 420.0], vec![]);
        ctx.memory_mut(|m| m.request_focus(egui::Id::new("mobile-source")));
        test_frame(
            &mut app,
            &ctx,
            [360.0, 420.0],
            vec![egui::Event::Text("Hola mundo".into())],
        );
        assert_eq!(app.translator_panel.source_text(), "Hola mundo");
    }
    #[test]
    fn mobile_committed_text_survives_explicit_missing_model_error() {
        let mut settings = AppSettings::default();
        settings.translation.source_lang = Language::Spanish;
        settings.translation.target_lang = Language::English;
        let mut app = TraductorApp::from_settings(settings.clone(), vec![]);
        let empty =
            std::env::temp_dir().join(format!("rustytranslate-mobile-{}", uuid::Uuid::new_v4()));
        let manager = std::sync::Arc::new(ModelManager::new(
            empty.join("translation"),
            empty.join("ocr"),
        ));
        app.state.model_manager = manager.clone();
        app.state.translator = std::sync::Arc::new(Translator::new(
            settings.translation,
            manager,
            TranslationCache::new(32),
        ));
        let ctx = egui::Context::default();
        app.accept_mobile_text("Hola mundo, pingüino".into(), SourceType::Text);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            test_frame(&mut app, &ctx, [360.0, 420.0], vec![]);
            if let Some(error) = app.translator_panel.mobile_error() {
                assert!(error.to_lowercase().contains("modelo"), "{error}");
                assert_eq!(app.translator_panel.source_text(), "Hola mundo, pingüino");
                break;
            }
            assert!(
                std::time::Instant::now() < until,
                "No apareció el error de modelo faltante"
            );
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
}
