#[cfg(not(target_os = "macos"))]
use enigo::{Direction, Key, Keyboard};
use enigo::{Enigo, Settings};
use std::sync::Mutex;
use tauri::AppHandle;
#[cfg(not(target_os = "macos"))]
use tauri::Manager;

pub struct EnigoState(pub Mutex<Enigo>);

fn forced_paste_failure() -> Result<(), String> {
    match std::env::var("VOICE_KEYBOARD_FORCE_PASTE_FAILURE") {
        Ok(value) if value == "1" || value.eq_ignore_ascii_case("true") => {
            Err("Авто-вставка принудительно отключена для проверки fallback".into())
        }
        _ => Ok(()),
    }
}

impl EnigoState {
    pub fn new() -> Result<Self, String> {
        let enigo = Enigo::new(&Settings::default())
            .map_err(|e| format!("Не удалось инициализировать Enigo: {}", e))?;
        Ok(Self(Mutex::new(enigo)))
    }
}

#[cfg(not(target_os = "macos"))]
fn paste_shortcut_keys() -> (Key, Key) {
    #[cfg(target_os = "windows")]
    {
        (Key::Control, Key::Other(0x56))
    }

    #[cfg(target_os = "linux")]
    {
        (Key::Control, Key::Unicode('v'))
    }
}

/// Check if accessibility permission is granted (macOS)
pub fn is_accessibility_trusted() -> bool {
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn AXIsProcessTrusted() -> bool;
        }
        unsafe { AXIsProcessTrusted() }
    }
    #[cfg(not(target_os = "macos"))]
    true
}

/// Request accessibility permission using AXIsProcessTrustedWithOptions.
/// This adds the app to the Accessibility list and shows a system prompt.
pub fn request_accessibility_with_prompt() -> bool {
    #[cfg(target_os = "macos")]
    {
        if is_accessibility_trusted() {
            return true;
        }

        use core_foundation::base::TCFType;
        use core_foundation::boolean::CFBoolean;
        use core_foundation::dictionary::CFDictionary;
        use core_foundation::string::CFString;

        extern "C" {
            fn AXIsProcessTrustedWithOptions(options: core_foundation::base::CFTypeRef) -> bool;
        }

        let key = CFString::new("AXTrustedCheckOptionPrompt");
        let value = CFBoolean::true_value();
        let options = CFDictionary::from_CFType_pairs(&[(key, value)]);

        unsafe { AXIsProcessTrustedWithOptions(options.as_CFTypeRef()) }
    }
    #[cfg(not(target_os = "macos"))]
    true
}

/// Simulate Cmd+V (macOS) or Ctrl+V (Windows/Linux) to paste clipboard content.
/// Must be called from a dedicated OS thread, NOT from tokio async context.
pub fn simulate_paste(app_handle: &AppHandle) -> Result<(), String> {
    forced_paste_failure()?;

    #[cfg(target_os = "macos")]
    {
        let _ = app_handle;
        if !is_accessibility_trusted() {
            return Err("Разрешение универсального доступа не выдано".into());
        }
        macos_simulate_paste_native()?;
        log::info!("Paste simulated");
        return Ok(());
    }

    #[cfg(not(target_os = "macos"))]
    {
        // Auto-initialize if not yet done but accessibility is granted
        if app_handle.try_state::<EnigoState>().is_none() {
            if !is_accessibility_trusted() {
                return Err("Разрешение универсального доступа не выдано".into());
            }
            let state = EnigoState::new()?;
            app_handle.manage(state);
            log::info!("EnigoState auto-initialized");
        }

        let enigo_state = app_handle
            .try_state::<EnigoState>()
            .ok_or("Enigo не инициализирован")?;
        let mut enigo = enigo_state
            .0
            .lock()
            .map_err(|e| format!("Не удалось заблокировать Enigo: {}", e))?;

        let (modifier, v_key) = paste_shortcut_keys();

        enigo
            .key(modifier, Direction::Press)
            .map_err(|e| format!("Не удалось нажать модификатор: {}", e))?;
        std::thread::sleep(std::time::Duration::from_millis(20));
        enigo
            .key(v_key, Direction::Click)
            .map_err(|e| format!("Не удалось нажать V: {}", e))?;
        std::thread::sleep(std::time::Duration::from_millis(20));
        enigo
            .key(modifier, Direction::Release)
            .map_err(|e| format!("Не удалось отпустить модификатор: {}", e))?;

        log::info!("Paste simulated");
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn macos_paste_keycode() -> u16 {
    9
}

#[cfg(target_os = "macos")]
fn macos_simulate_paste_native() -> Result<(), String> {
    use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};

    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .map_err(|_| "Failed to create CGEventSource".to_string())?;
    let keycode = macos_paste_keycode();
    let down = CGEvent::new_keyboard_event(source.clone(), keycode, true)
        .map_err(|_| "Failed to create paste keydown event".to_string())?;
    let up = CGEvent::new_keyboard_event(source, keycode, false)
        .map_err(|_| "Failed to create paste keyup event".to_string())?;
    down.set_flags(CGEventFlags::CGEventFlagCommand);
    up.set_flags(CGEventFlags::CGEventFlagCommand);
    down.post(CGEventTapLocation::HID);
    std::thread::sleep(std::time::Duration::from_millis(20));
    up.post(CGEventTapLocation::HID);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_force_paste_failure_for_manual_fallback_testing() {
        let previous = std::env::var("VOICE_KEYBOARD_FORCE_PASTE_FAILURE").ok();
        std::env::set_var("VOICE_KEYBOARD_FORCE_PASTE_FAILURE", "1");

        let result = forced_paste_failure();

        match previous {
            Some(value) => std::env::set_var("VOICE_KEYBOARD_FORCE_PASTE_FAILURE", value),
            None => std::env::remove_var("VOICE_KEYBOARD_FORCE_PASTE_FAILURE"),
        }

        assert!(result.is_err());
        assert!(result.unwrap_err().contains("принудительно отключена"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_native_paste_uses_v_keycode() {
        assert_eq!(macos_paste_keycode(), 9);
    }
}
