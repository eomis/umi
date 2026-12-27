//! Real system WebView + bundled Vue + IPC + temporary SQLite. Never calls a model.
use std::time::{Duration, Instant};
use tauri::webview::PageLoadEvent;
fn main() {
    if umi::worker_mode() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let file = root.join("umi.sqlite3");
    let mut context = umi::context();
    context.config_mut().identifier = "app.umi.test".into();
    let app = umi::builder(Some(root))
        .on_page_load(|view, payload| {
            if payload.event() == PageLoadEvent::Finished {
                view.eval(include_str!("smoke.js")).expect("smoke script");
            }
        })
        .build(context)
        .unwrap();
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        let db = rusqlite::Connection::open(file).unwrap();
        loop {
            let count=db.query_row("SELECT count(*) FROM comments c JOIN tasks t ON t.id=c.task WHERE t.title='UMI test' AND c.body='IPC round trip' AND t.status='done' AND EXISTS(SELECT 1 FROM dates WHERE task=t.id) AND EXISTS(SELECT 1 FROM docs WHERE task=t.id) AND EXISTS(SELECT 1 FROM spaces) AND EXISTS(SELECT 1 FROM memories) AND EXISTS(SELECT 1 FROM jobs WHERE state='cancelled')",[],|r|r.get::<_,i64>(0)).unwrap_or(0);
            if count == 1 {
                println!("PASS: Vue / system WebView / IPC / SQLite");
                drop(db);
                drop(dir);
                handle.exit(0);
                return;
            }
            if start.elapsed() > Duration::from_secs(25) {
                eprintln!("FAIL: native smoke timed out");
                drop(db);
                drop(dir);
                handle.exit(1);
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    app.run(|_, _| {});
}
