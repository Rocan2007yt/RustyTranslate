//! Gestión de atajos globales

use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use parking_lot::Mutex;
use std::collections::HashMap;
use tracing::{debug, info};

/// Acciones disponibles para atajos
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeyAction {
    TranslateClipboard,
    OcrClipboard,
    CaptureScreen,
    ToggleWindow,
    SwapLanguages,
}

/// Gestor de atajos globales
pub struct HotkeyManager {
    manager: GlobalHotKeyManager,
    hotkeys: Mutex<HashMap<HotkeyAction, HotKey>>,
    callbacks: Mutex<HashMap<HotkeyAction, Box<dyn Fn() + Send + Sync>>>,
}

impl HotkeyManager {
    pub fn new() -> anyhow::Result<Self> {
        let manager = GlobalHotKeyManager::new()?;
        Ok(Self {
            manager,
            hotkeys: Mutex::new(HashMap::new()),
            callbacks: Mutex::new(HashMap::new()),
        })
    }

    pub fn register(
        &self,
        action: HotkeyAction,
        modifiers: Modifiers,
        key: Code,
        callback: impl Fn() + Send + Sync + 'static,
    ) -> anyhow::Result<()> {
        let hotkey = HotKey::new(Some(modifiers), key);
        self.manager.register(hotkey)?;

        self.hotkeys.lock().insert(action, hotkey);
        self.callbacks.lock().insert(action, Box::new(callback));

        info!("Atajo registrado: {:?} = {:?}+{:?}", action, modifiers, key);
        Ok(())
    }

    pub fn unregister(&self, action: HotkeyAction) -> anyhow::Result<()> {
        if let Some(hotkey) = self.hotkeys.lock().remove(&action) {
            self.manager.unregister(hotkey)?;
            self.callbacks.lock().remove(&action);
            info!("Atajo desregistrado: {:?}", action);
        }
        Ok(())
    }

    pub fn process_events(&self) {
        let receiver = GlobalHotKeyEvent::receiver();
        while let Ok(event) = receiver.try_recv() {
            if event.state == HotKeyState::Pressed {
                for (action, hotkey) in self.hotkeys.lock().iter() {
                    if event.id == hotkey.id() {
                        debug!("Atajo activado: {:?}", action);
                        if let Some(callback) = self.callbacks.lock().get(action) {
                            callback();
                        }
                        break;
                    }
                }
            }
        }
    }

    pub fn unregister_all(&self) {
        let hotkeys = self.hotkeys.lock().clone();
        for (_action, hotkey) in hotkeys {
            self.manager.unregister(hotkey).ok();
        }
        self.hotkeys.lock().clear();
        self.callbacks.lock().clear();
        info!("Todos los atajos desregistrados");
    }
}

impl Drop for HotkeyManager {
    fn drop(&mut self) {
        self.unregister_all();
    }
}

/// Parsear string de atajo (ej: "Ctrl+Shift+T")
pub fn parse_hotkey(s: &str) -> Option<(Modifiers, Code)> {
    let parts: Vec<&str> = s.split('+').collect();
    let mut modifiers = Modifiers::empty();
    let mut key = None;

    for part in parts {
        let part = part.trim().to_lowercase();
        match part.as_str() {
            "ctrl" | "control" => modifiers |= Modifiers::CONTROL,
            "alt" => modifiers |= Modifiers::ALT,
            "shift" => modifiers |= Modifiers::SHIFT,
            "meta" | "super" | "cmd" | "command" => modifiers |= Modifiers::META,
            _ => {
                if key.is_some() {
                    return None;
                }
                key = Some(parse_key_code(&part)?);
            }
        }
    }

    if modifiers.is_empty() {
        return None;
    }
    key.map(|k| (modifiers, k))
}

fn parse_key_code(s: &str) -> Option<Code> {
    Some(match s {
        "a" => Code::KeyA,
        "b" => Code::KeyB,
        "c" => Code::KeyC,
        "d" => Code::KeyD,
        "e" => Code::KeyE,
        "f" => Code::KeyF,
        "g" => Code::KeyG,
        "h" => Code::KeyH,
        "i" => Code::KeyI,
        "j" => Code::KeyJ,
        "k" => Code::KeyK,
        "l" => Code::KeyL,
        "m" => Code::KeyM,
        "n" => Code::KeyN,
        "o" => Code::KeyO,
        "p" => Code::KeyP,
        "q" => Code::KeyQ,
        "r" => Code::KeyR,
        "s" => Code::KeyS,
        "t" => Code::KeyT,
        "u" => Code::KeyU,
        "v" => Code::KeyV,
        "w" => Code::KeyW,
        "x" => Code::KeyX,
        "y" => Code::KeyY,
        "z" => Code::KeyZ,
        "0" => Code::Digit0,
        "1" => Code::Digit1,
        "2" => Code::Digit2,
        "3" => Code::Digit3,
        "4" => Code::Digit4,
        "5" => Code::Digit5,
        "6" => Code::Digit6,
        "7" => Code::Digit7,
        "8" => Code::Digit8,
        "9" => Code::Digit9,
        "f1" => Code::F1,
        "f2" => Code::F2,
        "f3" => Code::F3,
        "f4" => Code::F4,
        "f5" => Code::F5,
        "f6" => Code::F6,
        "f7" => Code::F7,
        "f8" => Code::F8,
        "f9" => Code::F9,
        "f10" => Code::F10,
        "f11" => Code::F11,
        "f12" => Code::F12,
        "space" => Code::Space,
        "enter" => Code::Enter,
        "escape" | "esc" => Code::Escape,
        "tab" => Code::Tab,
        "backspace" => Code::Backspace,
        "delete" => Code::Delete,
        "home" => Code::Home,
        "end" => Code::End,
        "pageup" => Code::PageUp,
        "pagedown" => Code::PageDown,
        "up" => Code::ArrowUp,
        "down" => Code::ArrowDown,
        "left" => Code::ArrowLeft,
        "right" => Code::ArrowRight,
        _ => return None,
    })
}

/// Formatear atajo para mostrar
pub fn format_hotkey(modifiers: Modifiers, key: Code) -> String {
    let mut parts = Vec::new();

    if modifiers.contains(Modifiers::CONTROL) {
        parts.push("Ctrl");
    }
    if modifiers.contains(Modifiers::ALT) {
        parts.push("Alt");
    }
    if modifiers.contains(Modifiers::SHIFT) {
        parts.push("Shift");
    }
    if modifiers.contains(Modifiers::META) {
        parts.push("Meta");
    }

    parts.push(format_key_code(key));
    parts.join("+")
}

fn format_key_code(key: Code) -> &'static str {
    match key {
        Code::KeyA => "A",
        Code::KeyB => "B",
        Code::KeyC => "C",
        Code::KeyD => "D",
        Code::KeyE => "E",
        Code::KeyF => "F",
        Code::KeyG => "G",
        Code::KeyH => "H",
        Code::KeyI => "I",
        Code::KeyJ => "J",
        Code::KeyK => "K",
        Code::KeyL => "L",
        Code::KeyM => "M",
        Code::KeyN => "N",
        Code::KeyO => "O",
        Code::KeyP => "P",
        Code::KeyQ => "Q",
        Code::KeyR => "R",
        Code::KeyS => "S",
        Code::KeyT => "T",
        Code::KeyU => "U",
        Code::KeyV => "V",
        Code::KeyW => "W",
        Code::KeyX => "X",
        Code::KeyY => "Y",
        Code::KeyZ => "Z",
        Code::Digit0 => "0",
        Code::Digit1 => "1",
        Code::Digit2 => "2",
        Code::Digit3 => "3",
        Code::Digit4 => "4",
        Code::Digit5 => "5",
        Code::Digit6 => "6",
        Code::Digit7 => "7",
        Code::Digit8 => "8",
        Code::Digit9 => "9",
        Code::F1 => "F1",
        Code::F2 => "F2",
        Code::F3 => "F3",
        Code::F4 => "F4",
        Code::F5 => "F5",
        Code::F6 => "F6",
        Code::F7 => "F7",
        Code::F8 => "F8",
        Code::F9 => "F9",
        Code::F10 => "F10",
        Code::F11 => "F11",
        Code::F12 => "F12",
        Code::Space => "Space",
        Code::Enter => "Enter",
        Code::Escape => "Esc",
        Code::Tab => "Tab",
        Code::Backspace => "Backspace",
        Code::Delete => "Delete",
        Code::Home => "Home",
        Code::End => "End",
        Code::PageUp => "PageUp",
        Code::PageDown => "PageDown",
        Code::ArrowUp => "Up",
        Code::ArrowDown => "Down",
        Code::ArrowLeft => "Left",
        Code::ArrowRight => "Right",
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn invalid_global_hotkeys_rejected() {
        assert!(super::parse_hotkey("Ctrl+Shift+T").is_some());
        assert!(super::parse_hotkey("T").is_none());
        assert!(super::parse_hotkey("Ctrl+T+O").is_none());
        assert!(super::parse_hotkey("Ctrl+invalid").is_none());
    }
}
