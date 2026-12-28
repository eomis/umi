mod pi;
mod scheduler;
use scheduler::{job_command, sync_scheduler};
mod updates;
mod upgrade;
pub use pi::worker_mode;
mod browser;
mod context;
mod db;
mod desktop;
mod harness;
mod provider;
mod team;
mod tools;
use db::{backup, Action, Store, Workspace};
use std::sync::Arc;
use tauri::{Manager, State};
use tools::tool_command;
type Db = Arc<Store>;
type Progress = tauri::ipc::Channel<harness::Phase>;

#[tauri::command]
async fn workspace(db: State<'_, Db>) -> Result<Workspace, String> {
    let store = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.read().map_err(|e| e.to_string()))
        .await
        .map_err(|_| "读取记录失败。".to_string())?
}
#[tauri::command]
async fn attachment(db: State<'_, Db>, id: i64) -> Result<String, String> {
    let store = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.attachment(id).map_err(|_| "attachment".to_string())
    })
    .await
    .map_err(|_| "attachment".to_string())?
}
#[tauri::command]
fn export_calendar(app: tauri::AppHandle, calendar: String) -> Result<String, String> {
    if !calendar.starts_with("BEGIN:VCALENDAR\r\n")
        || !calendar.ends_with("END:VCALENDAR\r\n")
        || calendar.len() > 16000000
    {
        return Err("calendar".into());
    }
    let dir = app.path().download_dir().map_err(|_| "downloads")?;
    write_calendar(&dir, &calendar)
}

fn write_calendar(dir: &std::path::Path, calendar: &str) -> Result<String, String> {
    use std::io::Write;
    let mut temp = tempfile::Builder::new()
        .prefix(".umi-")
        .tempfile_in(dir)
        .map_err(|_| "downloads")?;
    temp.write_all(calendar.as_bytes())
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|_| "downloads")?;
    for n in 1..=10000 {
        let name = format!("umi-{n}.ics");
        match temp.persist_noclobber(dir.join(&name)) {
            Ok(_) => return Ok(name),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => temp = e.file,
            Err(_) => break,
        }
    }
    Err("downloads".into())
}
#[test]
fn export_keeps_existing_downloads() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("umi-1.ics"), "existing").unwrap();
    let name = write_calendar(dir.path(), "local").unwrap();
    assert_eq!(name, "umi-2.ics");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("umi-1.ics")).unwrap(),
        "existing"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join(name)).unwrap(),
        "local"
    );
}
#[tauri::command]
async fn pending(db: State<'_, Db>) -> Result<Vec<db::Pending>, String> {
    let store = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.pending().map_err(|e| e.to_string()))
        .await
        .map_err(|_| "读取进度失败。".to_string())?
}
#[tauri::command]
async fn apply(
    db: State<'_, Db>,
    action: Action,
    schedule: Option<bool>,
) -> Result<db::WriteResult, String> {
    let store = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store
            .write(action, schedule.unwrap_or(false))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "未能保存，请重新载入。".to_string())?
}
#[tauri::command]
async fn review_due(db: State<'_, Db>) -> Result<usize, String> {
    let store = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.review_due().map_err(|e| e.to_string()))
        .await
        .map_err(|_| "无法核对到期事项。".to_string())?
}
#[tauri::command]
async fn discover() -> Result<Vec<provider::Tool>, String> {
    tauri::async_runtime::spawn_blocking(provider::discover)
        .await
        .map_err(|_| "未能完成检测。".into())
}
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn respond(
    app: tauri::AppHandle,
    local_files: Option<bool>,
    db: State<'_, Db>,
    id: i64,
    provider: provider::Provider,
    workers: Option<Vec<team::Worker>>,
    nickname: Option<String>,
    progress: Progress,
) -> Result<(), String> {
    let store = db.inner().clone();
    dispatch(
        store,
        db::Input::Chat(id),
        provider,
        workers.unwrap_or_default(),
        harness::Profile {
            nickname,
            folders: local_files
                .unwrap_or(false)
                .then(|| tools::browse::Folders::from_app(&app)),
        },
        progress,
    )
    .await
}
#[tauri::command]
async fn respond_comment(
    db: State<'_, Db>,
    task: i64,
    comment: i64,
    workers: Option<Vec<team::Worker>>,
    nickname: Option<String>,
    progress: Progress,
    provider: provider::Provider,
) -> Result<(), String> {
    dispatch(
        db.inner().clone(),
        db::Input::Comment { task, id: comment },
        provider,
        workers.unwrap_or_default(),
        harness::Profile {
            nickname,
            folders: None,
        },
        progress,
    )
    .await
}
async fn dispatch(
    store: Db,
    input: db::Input,
    provider: provider::Provider,
    workers: Vec<team::Worker>,
    profile: harness::Profile,
    progress: Progress,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        harness::run_named(
            &store,
            input,
            provider,
            workers,
            profile,
            |source, request| {
                let _ = progress.send(request.phase);
                provider::answer(source, request)
            },
        )
    })
    .await
    .map_err(|_| "处理已中断，原文已保留。".to_string())?
}
#[tauri::command]
async fn probe(
    provider: provider::Provider,
    models_only: Option<bool>,
) -> Result<provider::Probe, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if models_only.unwrap_or_default() {
            provider::catalog(provider)
        } else {
            provider::probe(provider)
        }
    })
    .await
    .map_err(|_| "检测失败。".to_string())?
}
#[tauri::command]
async fn save_key(base: String, key: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || provider::save_key(&base, &key))
        .await
        .map_err(|_| "凭据未保存。".to_string())?
}
#[tauri::command]
async fn delete_key(base: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || provider::delete_key(&base))
        .await
        .map_err(|_| "凭据未删除。".to_string())?
}
pub fn builder(storage: Option<std::path::PathBuf>) -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .on_window_event(desktop::window_event)
        .setup(move |app| {
            let upgrade = storage.is_none();
            let folder = match storage {
                Some(path) => path,
                None => app.path().app_data_dir()?,
            };
            upgrade::data_directory(&folder)?;
            let owner = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(folder.join("umi.lock"))?;
            owner
                .try_lock()
                .map_err(|_| std::io::Error::other("umi 数据目录正在使用中。"))?;
            app.manage(owner);
            if upgrade {
                upgrade::prepare(app, &folder)?;
            }
            let store = Store::open(&folder.join("umi.sqlite3"))?;
            store.recover()?;
            let db = Arc::new(store);
            app.manage(scheduler::start(db.clone())?);
            app.manage(backup::Backups::new(db.clone(), folder.clone()));
            app.manage(tools::Tools::new(db.clone())?);
            app.manage(db);
            desktop::setup(app.handle(), &folder, upgrade);
            tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?.build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            backup::export_backup,
            backup::inspect_backup,
            backup::prepare_restore,
            backup::commit_restore,
            backup::pending_restore,
            backup::cancel_restore,
            backup::show_backups,
            desktop::desktop_bind,
            desktop::desktop_tray,
            desktop::desktop_shortcut,
            desktop::desktop_notifications,
            desktop::desktop_schedule,
            desktop::choose_tool_folder,
            tools::project::choose_project,
            tool_command,
            job_command,
            sync_scheduler,
            updates::check_update,
            updates::download_update,
            workspace,
            pending,
            review_due,
            attachment,
            browser::open_web,
            export_calendar,
            apply,
            discover,
            respond,
            respond_comment,
            probe,
            provider::diagnostics::model_history,
            save_key,
            delete_key
        ])
}
pub fn context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}
pub fn run() {
    builder(None)
        .build(context())
        .expect("umi 启动失败")
        .run(desktop::run_event)
}
