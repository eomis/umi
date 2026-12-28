//! Main-window controls. The smoke harness has no access to the user's desktop.
mod reminders;

use serde::Serialize;
use std::{
    path::Path,
    sync::{mpsc, Mutex, OnceLock},
};
use tauri::{
    ipc::Channel,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, RunEvent, State, WindowEvent,
};

#[cfg(any(target_os = "macos", windows))]
extern "C" {
    fn umi_shortcut(window: *mut std::ffi::c_void, enabled: bool) -> bool;
    fn umi_permission(request: bool) -> bool;
    #[cfg(windows)]
    fn umi_notify(id: i64, due: i64, chinese: bool) -> bool;
    #[cfg(target_os = "macos")]
    fn umi_notify(id: i64, due: i64, chinese: bool) -> *mut std::ffi::c_void;
    #[cfg(target_os = "macos")]
    fn umi_notification_result(ticket: *mut std::ffi::c_void) -> bool;
}

const TRAY: &str = "umi-resident";
// The OS callbacks are process-wide, independent of WebView reloads.
static APP: OnceLock<AppHandle> = OnceLock::new();

pub struct Desktop {
    events: Mutex<Option<Channel<Signal>>>,
    reminders: reminders::Reminders,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Signal {
    Compose,
    Reminder { id: i64, due: i64 },
    Failed,
}

pub fn setup(app: &AppHandle, folder: &Path, live: bool) {
    if live {
        let _ = APP.set(app.clone());
    }
    app.manage(Desktop {
        events: Mutex::default(),
        reminders: reminders::Reminders::new(folder),
    });
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        #[cfg(target_os = "macos")]
        let _ = app.show();
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn window_event(window: &tauri::Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        // A missing tray or failed hide must never strand an invisible process.
        if window.label() == "main"
            && window.app_handle().tray_by_id(TRAY).is_some()
            && window.hide().is_ok()
        {
            api.prevent_close();
        }
    }
}

pub fn run_event(app: &AppHandle, event: RunEvent) {
    match event {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show(app),
        RunEvent::MenuEvent(event) => match event.id().as_ref() {
            "umi.show" => show(app),
            "umi.quit" => app.exit(0),
            _ => {}
        },
        RunEvent::Exit => {
            app.state::<Desktop>().reminders.stop();
            let _ = shortcut(app, false);
        }
        _ => {}
    }
}

#[no_mangle]
extern "C" fn umi_activate(id: i64, due: i64) {
    let Some(app) = APP.get() else { return };
    let signal = match id {
        -2 => Signal::Failed,
        -1 => Signal::Compose,
        _ => Signal::Reminder { id, due },
    };
    let _ = app.run_on_main_thread(move || {
        let desktop = app.state::<Desktop>();
        if matches!(signal, Signal::Failed) {
            desktop.reminders.stop();
        } else {
            show(app);
        }
        if let Ok(guard) = desktop.events.lock() {
            if let Some(events) = guard.as_ref() {
                let _ = events.send(signal);
            }
        };
    });
}

#[tauri::command]
pub fn desktop_bind(state: State<'_, Desktop>, events: Channel<Signal>) -> Result<(), ()> {
    APP.get().ok_or(())?;
    state.reminders.stop();
    *state.events.lock().map_err(|_| ())? = Some(events);
    Ok(())
}

#[tauri::command]
pub fn desktop_tray(app: AppHandle, enabled: bool, chinese: bool) -> Result<(), ()> {
    APP.get().ok_or(())?;
    if !enabled {
        // A reload can switch to demo mode while the main window is hidden.
        if app.tray_by_id(TRAY).is_some()
            && app
                .get_webview_window("main")
                .is_some_and(|w| !w.is_visible().unwrap_or(false))
        {
            show(&app);
        }
        app.remove_tray_by_id(TRAY);
        return Ok(());
    }
    let item = |id, text| MenuItem::with_id(&app, id, text, true, None::<&str>).map_err(|_| ());
    let open = item("umi.show", if chinese { "显示 umi" } else { "Show umi" })?;
    let quit = item("umi.quit", if chinese { "退出 umi" } else { "Quit umi" })?;
    let menu = Menu::with_items(&app, &[&open, &quit]).map_err(|_| ())?;
    if let Some(tray) = app.tray_by_id(TRAY) {
        return tray.set_menu(Some(menu)).map_err(|_| ());
    }
    TrayIconBuilder::with_id(TRAY)
        .icon(app.default_window_icon().ok_or(())?.clone())
        .tooltip("umi")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .build(&app)
        .map(|_| ())
        .map_err(|_| ())
}

fn shortcut(app: &AppHandle, enabled: bool) -> Result<(), ()> {
    #[cfg(windows)]
    let handle = app
        .get_webview_window("main")
        .ok_or(())?
        .hwnd()
        .map_err(|_| ())?
        .0;
    #[cfg(not(windows))]
    let _ = app;
    #[cfg(target_os = "macos")]
    let handle = std::ptr::null_mut();
    #[cfg(any(target_os = "macos", windows))]
    // SAFETY: only called on the event loop, with the live main HWND (unused on Mac).
    let success = unsafe { umi_shortcut(handle, enabled) };
    #[cfg(not(any(target_os = "macos", windows)))]
    let success = !enabled;
    success.then_some(()).ok_or(())
}

#[tauri::command]
pub async fn desktop_shortcut(app: AppHandle, enabled: bool) -> Result<(), ()> {
    APP.get().ok_or(())?;
    tauri::async_runtime::spawn_blocking(move || {
        let (tx, rx) = mpsc::channel();
        let main = app.clone();
        app.run_on_main_thread(move || {
            let _ = tx.send(shortcut(&main, enabled));
        })
        .map_err(|_| ())?;
        rx.recv().map_err(|_| ())?
    })
    .await
    .map_err(|_| ())?
}

#[tauri::command]
pub async fn desktop_notifications(
    db: State<'_, crate::Db>,
    state: State<'_, Desktop>,
    enabled: bool,
    request: bool,
) -> Result<(), ()> {
    APP.get().ok_or(())?;
    state.reminders.stop();
    if !enabled {
        return Ok(());
    }
    #[cfg(any(target_os = "macos", windows))]
    {
        // SAFETY: blocking OS permission check off the event loop, no borrowed data.
        let granted =
            tauri::async_runtime::spawn_blocking(move || unsafe { umi_permission(request) })
                .await
                .map_err(|_| ())?;
        if granted {
            return state.reminders.start(db.inner().clone());
        }
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = (db, request);
    Err(())
}

#[tauri::command]
pub fn desktop_schedule(
    state: State<'_, Desktop>,
    dates: Vec<reminders::Date>,
    chinese: bool,
) -> Result<(), ()> {
    state.reminders.update(dates, chinese)
}

// Keep this command synchronous on the UI thread. Choosing a directory only
// fills the form. The user must still grant access and approve each write.
#[tauri::command]
pub fn choose_tool_folder(window: tauri::WebviewWindow) -> Result<Option<String>, ()> {
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|_| ())?.0;
    #[cfg(not(windows))]
    let _ = window;
    #[cfg(target_os = "macos")]
    let owner = std::ptr::null_mut();
    #[cfg(any(windows, target_os = "macos"))]
    {
        unsafe extern "C" {
            fn umi_choose_folder(
                owner: *mut std::ffi::c_void,
                out: *mut u16,
                capacity: usize,
            ) -> i32;
        }
        let mut path = [0u16; 1024];
        // Both implementations copy at most capacity UTF-16 units before returning.
        let len = unsafe { umi_choose_folder(owner, path.as_mut_ptr(), path.len()) };
        match len {
            0 => Ok(None),
            1..=1024 => String::from_utf16(&path[..len as usize])
                .map(Some)
                .map_err(|_| ()),
            _ => Err(()),
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    Err(())
}
