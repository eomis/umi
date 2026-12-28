//! Real system WebView + bundled Vue + IPC + temporary SQLite. Never calls a model.
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tauri::Manager;

const COMMITTED: &str = "
    SELECT EXISTS (
        SELECT 1 FROM comments c JOIN tasks t ON t.id = c.task
        WHERE t.title = 'UMI test' AND c.body = 'IPC round trip' AND t.status = 'done'
            AND EXISTS (SELECT 1 FROM dates WHERE task = t.id)
            AND EXISTS (SELECT 1 FROM docs WHERE task = t.id)
            AND EXISTS (SELECT 1 FROM spaces)
            AND EXISTS (SELECT 1 FROM memories)
            AND EXISTS (SELECT 1 FROM jobs WHERE task = t.id AND state = 'cancelled')
    )";

fn verify(window: tauri::WebviewWindow, db: &rusqlite::Connection) -> Result<(), String> {
    let start = Instant::now();
    let mut last = String::from("waiting for WebView");
    while start.elapsed() < Duration::from_secs(45) {
        let (tx, rx) = mpsc::channel();
        window
            .eval_with_callback(include_str!("smoke.js"), move |value| {
                let _ = tx.send(value);
            })
            .map_err(|e| e.to_string())?;
        if let Ok(value) = rx.recv_timeout(Duration::from_secs(1)) {
            let step = serde_json::from_str::<String>(&value).unwrap_or(value);
            if step.starts_with("FAIL:") {
                return Err(step);
            }
            if step != last {
                eprintln!("WebView: {step}");
                last = step;
            }
        }
        if db
            .query_row(COMMITTED, [], |row| row.get::<_, bool>(0))
            .map_err(|e| e.to_string())?
        {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(format!("native smoke timed out at {last}"))
}

fn main() {
    if umi::worker_mode() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let file = root.join("umi.sqlite3");
    let mut context = umi::context();
    context.config_mut().identifier = "app.umi.test".into();
    let app = umi::builder(Some(root)).build(context).unwrap();
    app.run(move |handle, event| {
        if !matches!(event, tauri::RunEvent::Ready) {
            return;
        }
        let handle = handle.clone();
        let file = file.clone();
        std::thread::spawn(move || {
            let result = handle
                .get_webview_window("main")
                .ok_or_else(|| "missing main window".to_string())
                .and_then(|window| {
                    let db = rusqlite::Connection::open(file).map_err(|e| e.to_string())?;
                    verify(window, &db)
                });
            match result {
                Ok(()) => {
                    println!("PASS: Vue / system WebView / IPC / SQLite");
                    handle.exit(0);
                }
                Err(reason) => {
                    eprintln!("::error title=Native WebView smoke test::{reason}");
                    handle.exit(1);
                }
            }
        });
    });
}
