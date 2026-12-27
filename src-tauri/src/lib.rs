mod pi;
mod scheduler;
use scheduler::{job_command, sync_scheduler};
mod upgrade;
pub use pi::worker_mode;
mod context;
mod db;
mod harness;
mod provider;
mod team;
use db::{Action, Store, Workspace};
use std::sync::Arc;
use tauri::{Manager, State};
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
async fn pending(db: State<'_, Db>) -> Result<Vec<db::Pending>, String> {
    let store = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.pending().map_err(|e| e.to_string()))
        .await
        .map_err(|_| "读取进度失败。".to_string())?
}
#[tauri::command]
async fn apply(db: State<'_, Db>, action: Action, schedule: Option<bool>) -> Result<i64, String> {
    let store = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store
            .record(action, schedule.unwrap_or(false))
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
async fn respond(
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
        nickname,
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
        nickname,
        progress,
    )
    .await
}
async fn dispatch(
    store: Db,
    input: db::Input,
    provider: provider::Provider,
    workers: Vec<team::Worker>,
    nickname: Option<String>,
    progress: Progress,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        harness::run_named(
            &store,
            input,
            provider,
            workers,
            nickname.as_deref(),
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
        .setup(move |app| {
            let upgrade = storage.is_none();
            let folder = match storage {
                Some(path) => path,
                None => app.path().app_data_dir()?,
            };
            std::fs::create_dir_all(&folder)?;
            let owner = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(folder.join("umi.lock"))?;
            owner
                .try_lock()
                .map_err(|_| std::io::Error::other("UMI 数据目录正在使用中。"))?;
            app.manage(owner);
            if upgrade {
                upgrade::prepare(app, &folder)?;
            }
            let store = Store::open(&folder.join("umi.sqlite3"))?;
            store.recover()?;
            let db = Arc::new(store);
            app.manage(scheduler::start(db.clone())?);
            app.manage(db);
            tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?.build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            job_command,
            sync_scheduler,
            workspace,
            pending,
            review_due,
            apply,
            discover,
            respond,
            respond_comment,
            probe,
            save_key,
            delete_key
        ])
}
pub fn context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}
pub fn run() {
    builder(None).run(context()).expect("UMI 启动失败")
}
