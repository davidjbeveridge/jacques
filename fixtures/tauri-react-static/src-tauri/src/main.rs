#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    Manager,
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
};
use std::sync::Mutex;

const ABOUT_MENU_ID: &str = "jacques-about";
const SET_PERSISTED_INPUT_MENU_ID: &str = "jacques-set-persisted-input";
const INPUT_RETENTION_VERIFIED_WINDOW_TITLE: &str =
    "JACQUES Tauri React Fixture — uncontrolled input retained";
const WEBVIEW_ACTION_WINDOW_TITLE: &str = "JACQUES Tauri React Fixture — webview action active";
const WEBVIEW_ACTION_ACKNOWLEDGEMENT: &str = "Native bridge acknowledged";

#[derive(Default)]
struct InputRetentionSequence {
    observed_initial_controlled_state: bool,
}

#[tauri::command]
fn record_webview_action(app: tauri::AppHandle) -> Result<&'static str, String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "JACQUES fixture main window is unavailable".to_owned())?;
    window
        .set_title(WEBVIEW_ACTION_WINDOW_TITLE)
        .map_err(|error| error.to_string())?;
    Ok(WEBVIEW_ACTION_ACKNOWLEDGEMENT)
}

/// Test-fixture-only runtime observation. macOS accessibility does not expose
/// WKWebView field values, so the WebView reads the actual DOM value after its
/// controlled rerender and this native boundary accepts only the required
/// `on/seed` then `off/persisted` sequence.
#[tauri::command]
fn record_input_retention(
    app: tauri::AppHandle,
    sequence: tauri::State<'_, Mutex<InputRetentionSequence>>,
    controlled: bool,
    input_value: String,
) -> Result<(), String> {
    let mut sequence = sequence
        .lock()
        .map_err(|_| "JACQUES input-retention sequence lock was poisoned".to_owned())?;
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "JACQUES fixture main window is unavailable".to_owned())?;

    if !sequence.observed_initial_controlled_state {
        if controlled && input_value == "seed" {
            sequence.observed_initial_controlled_state = true;
            return Ok(());
        }
        return Err("expected the initial controlled rerender to retain seed".to_owned());
    }

    if !controlled && input_value == "persisted" {
        window
            .set_title(INPUT_RETENTION_VERIFIED_WINDOW_TITLE)
            .map_err(|error| error.to_string())?;
        return Ok(());
    }

    Err(format!(
        "expected the second controlled rerender to retain persisted; observed {input_value:?}"
    ))
}

fn main() {
    tauri::Builder::default()
        .menu(|app| {
            let about = MenuItem::with_id(
                app,
                ABOUT_MENU_ID,
                "About JACQUES Fixture",
                true,
                None::<&str>,
            )?;
            let set_persisted_input = MenuItem::with_id(
                app,
                SET_PERSISTED_INPUT_MENU_ID,
                "Set persisted input",
                true,
                None::<&str>,
            )?;
            let close = PredefinedMenuItem::close_window(app, None::<&str>)?;
            let fixture_menu =
                Submenu::with_items(app, "JACQUES Fixture", true, &[&about, &set_persisted_input, &close])?;
            Menu::with_items(app, &[&fixture_menu])
        })
        .on_menu_event(|app, event| {
            if event.id() == ABOUT_MENU_ID {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.set_title("JACQUES Tauri React Fixture — native menu active");
                }
            } else if event.id() == SET_PERSISTED_INPUT_MENU_ID {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.eval(
                        "const input = document.getElementById('jacques-tauri-uncontrolled-input');\
                         if (!(input instanceof HTMLInputElement)) throw new Error('JACQUES fixture input is unavailable');\
                         input.value = 'persisted';\
                         input.dispatchEvent(new Event('input', { bubbles: true }));\
                         input.dispatchEvent(new Event('change', { bubbles: true }));",
                    );
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            record_input_retention,
            record_webview_action
        ])
        .manage(Mutex::new(InputRetentionSequence::default()))
        .run(tauri::generate_context!())
        .expect("JACQUES Tauri React fixture failed to run");
}
