//! Android GameActivity bridge. Keep activity references valid only while android_main runs.
use android_activity::AndroidApp;
use anyhow::{anyhow, Result};
use jni::{
    jni_sig, jni_str,
    objects::{JObject, JString},
    refs::Global,
    JavaVM,
};
use parking_lot::Mutex;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

static APP: Mutex<Option<AndroidApp>> = Mutex::new(None);
static EVENTS: Mutex<VecDeque<BridgeEvent>> = Mutex::new(VecDeque::new());
static PICKING: AtomicBool = AtomicBool::new(false);
static CLIPBOARD: AtomicBool = AtomicBool::new(false);
static EDITING: AtomicBool = AtomicBool::new(false);
static FILTERING: AtomicBool = AtomicBool::new(false);

pub enum BridgeEvent {
    Clipboard(String),
    TypedText(String),
    HistoryFilter(String),
    Image(image::RgbaImage),
    ImageError(String),
    Error(String),
}

pub fn setup(app: AndroidApp) {
    *APP.lock() = Some(app);
    EVENTS.lock().clear();
    PICKING.store(false, Ordering::Release);
    CLIPBOARD.store(false, Ordering::Release);
    EDITING.store(false, Ordering::Release);
    remove_picker_files();
}
pub fn clear() {
    *APP.lock() = None;
}
fn files() -> Option<PathBuf> {
    APP.lock().as_ref()?.internal_data_path()
}
fn remove_picker_files() {
    if let Some(dir) = files() {
        for name in [
            "rustytranslate-image.input",
            "rustytranslate-image.part",
            "rustytranslate-picker-status",
            "rustytranslate-picker-status.part",
        ] {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
}

enum Action {
    PickImage,
    ReadClipboard,
    CopyClipboard(String),
    EditText(String, bool),
    TakeText,
}

fn dispatch(action: Action, ctx: &egui::Context) -> Result<()> {
    let app = APP
        .lock()
        .clone()
        .ok_or_else(|| anyhow!("La actividad Android no está disponible"))?;
    let ctx = ctx.clone();
    let callback_app = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        let result = invoke(&callback_app, &action);
        match action {
            Action::ReadClipboard => {
                CLIPBOARD.store(false, Ordering::Release);
                match result {
                    Ok(Some(value)) => EVENTS.lock().push_back(BridgeEvent::Clipboard(value)),
                    Ok(None) => {}
                    Err(e) => EVENTS
                        .lock()
                        .push_back(BridgeEvent::Error(format!("Portapapeles: {e}"))),
                }
            }
            Action::PickImage => {
                if let Err(e) = result {
                    PICKING.store(false, Ordering::Release);
                    EVENTS.lock().push_back(BridgeEvent::ImageError(format!(
                        "Selector de imágenes: {e}"
                    )));
                }
            }
            Action::EditText(_, _) => {
                if let Err(e) = result {
                    EDITING.store(false, Ordering::Release);
                    EVENTS
                        .lock()
                        .push_back(BridgeEvent::Error(format!("Editor de texto: {e}")));
                }
            }
            Action::TakeText => {}
            Action::CopyClipboard(_) => {
                if let Err(e) = result {
                    EVENTS
                        .lock()
                        .push_back(BridgeEvent::Error(format!("Portapapeles: {e}")));
                }
            }
        }
        ctx.request_repaint();
    }));
    Ok(())
}

fn invoke(app: &AndroidApp, action: &Action) -> jni::errors::Result<Option<String>> {
    // AndroidApp owns the Java global reference; borrow it while app is alive.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr() as jni::sys::jobject;
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        match action {
            Action::PickImage => {
                env.call_method(
                    activity.as_ref(),
                    jni_str!("openImagePicker"),
                    jni_sig!("()V"),
                    &[],
                )?;
                Ok(None)
            }
            Action::ReadClipboard => {
                let value = env
                    .call_method(
                        activity.as_ref(),
                        jni_str!("readClipboardText"),
                        jni_sig!("()Ljava/lang/String;"),
                        &[],
                    )?
                    .l()?;
                let value = env.cast_local::<JString>(value)?;
                let text = value.mutf8_chars(env)?.to_str().into_owned();
                Ok(Some(text))
            }
            Action::EditText(initial, filter) => {
                let text = JString::from_str(env, initial)?;
                let title = JString::from_str(
                    env,
                    if *filter {
                        "Buscar en historial"
                    } else {
                        "Texto original"
                    },
                )?;
                let action = JString::from_str(env, if *filter { "Buscar" } else { "Traducir" })?;
                env.call_method(
                    activity.as_ref(),
                    jni_str!("editTranslationText"),
                    jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"),
                    &[(&text).into(), (&title).into(), (&action).into()],
                )?;
                Ok(None)
            }
            Action::TakeText => {
                let result = env
                    .call_method(
                        activity.as_ref(),
                        jni_str!("takeTranslationText"),
                        jni_sig!("()Ljava/lang/String;"),
                        &[],
                    )?
                    .l()?;
                if result.is_null() {
                    return Ok(None);
                }
                let value = env.cast_local::<JString>(result)?;
                let text = value.mutf8_chars(env)?.to_str().into_owned();
                Ok(Some(text))
            }
            Action::CopyClipboard(text) => {
                let text = JString::from_str(env, text)?;
                env.call_method(
                    activity.as_ref(),
                    jni_str!("copyClipboardText"),
                    jni_sig!("(Ljava/lang/String;)V"),
                    &[(&text).into()],
                )?;
                Ok(None)
            }
        }
    })
}

pub fn pick_image(ctx: &egui::Context) -> Result<()> {
    if PICKING.swap(true, Ordering::AcqRel) {
        return Err(anyhow!("Ya hay una selección de imagen en curso"));
    }
    remove_picker_files();
    if let Err(e) = dispatch(Action::PickImage, ctx) {
        PICKING.store(false, Ordering::Release);
        return Err(e);
    }
    Ok(())
}
pub fn read_clipboard(ctx: &egui::Context) -> Result<()> {
    if CLIPBOARD.swap(true, Ordering::AcqRel) {
        return Err(anyhow!("Ya hay una lectura del portapapeles en curso"));
    }
    if let Err(e) = dispatch(Action::ReadClipboard, ctx) {
        CLIPBOARD.store(false, Ordering::Release);
        return Err(e);
    }
    Ok(())
}
pub fn copy_clipboard(ctx: &egui::Context, text: String) -> Result<()> {
    dispatch(Action::CopyClipboard(text), ctx)
}

/// Open a genuine platform editor instead of relying on unsupported winit IME commits.
pub fn edit_text(ctx: &egui::Context, initial: String) -> Result<()> {
    open_editor(ctx, initial, false)
}
pub fn edit_history_filter(ctx: &egui::Context, initial: String) -> Result<()> {
    open_editor(ctx, initial, true)
}
fn open_editor(ctx: &egui::Context, initial: String, filter: bool) -> Result<()> {
    if EDITING.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    FILTERING.store(filter, Ordering::Release);
    if let Err(e) = dispatch(Action::EditText(initial, filter), ctx) {
        EDITING.store(false, Ordering::Release);
        return Err(e);
    }
    Ok(())
}

pub fn editor_active() -> bool {
    EDITING.load(Ordering::Acquire)
}

fn poll_editor(ctx: &egui::Context) {
    if !EDITING.load(Ordering::Acquire) {
        return;
    }
    // Only the mailbox is read from the render thread; all actual Android UI
    // work is scheduled on the Java main thread. This is a short atomic read.
    let app = APP.lock().clone();
    if let Some(app) = app {
        match invoke(&app, &Action::TakeText) {
            Ok(Some(value)) => {
                EDITING.store(false, Ordering::Release);
                use crate::ui::mobile_input::{decode_editor_reply, EditorReply};
                match decode_editor_reply(&value) {
                    EditorReply::Text(text) => {
                        EVENTS
                            .lock()
                            .push_back(if FILTERING.load(Ordering::Acquire) {
                                BridgeEvent::HistoryFilter(text)
                            } else {
                                BridgeEvent::TypedText(text)
                            })
                    }
                    EditorReply::Cancelled => {}
                    EditorReply::Invalid => EVENTS
                        .lock()
                        .push_back(BridgeEvent::Error("Respuesta del editor no válida".into())),
                }
                ctx.request_repaint();
            }
            Ok(None) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            Err(e) => {
                EDITING.store(false, Ordering::Release);
                EVENTS
                    .lock()
                    .push_back(BridgeEvent::Error(format!("Lectura del editor: {e}")));
            }
        }
    }
}

pub fn poll(ctx: &egui::Context) -> Vec<BridgeEvent> {
    poll_editor(ctx);
    if PICKING.load(Ordering::Acquire) {
        if let Some(dir) = files() {
            let status = dir.join("rustytranslate-picker-status");
            if let Ok(value) = std::fs::read_to_string(&status) {
                let _ = std::fs::remove_file(&status);
                if value == "ok" {
                    let path = dir.join("rustytranslate-image.input");
                    let ctx = ctx.clone();
                    std::thread::spawn(move || {
                        match crate::utils::image::load_image(&path) {
                            Ok(img) => EVENTS.lock().push_back(BridgeEvent::Image(img)),
                            Err(e) => EVENTS.lock().push_back(BridgeEvent::ImageError(format!(
                                "No se pudo abrir la imagen: {e}"
                            ))),
                        }
                        let _ = std::fs::remove_file(path);
                        PICKING.store(false, Ordering::Release);
                        ctx.request_repaint();
                    });
                } else {
                    PICKING.store(false, Ordering::Release);
                    if value != "cancel" {
                        EVENTS.lock().push_back(BridgeEvent::ImageError(if value == "too-large" {
                            "La imagen seleccionada supera 32 MB. Reduce su tamaño y vuelve a intentarlo.".into()
                        } else { "No se pudo leer la imagen seleccionada. Elige otro archivo local y vuelve a intentarlo.".into() }));
                    }
                    remove_picker_files();
                }
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    EVENTS.lock().drain(..).collect()
}
