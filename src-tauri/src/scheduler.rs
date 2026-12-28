//! One native dispatcher per locked database. Credentials never enter this channel.
use crate::{
    db::jobs::{Command, Config},
    provider, Db,
};
use std::{
    sync::mpsc::{channel, RecvTimeoutError, Sender},
    time::Duration,
};
use tauri::{ipc::Channel, State};
type Update = (Config, Channel<()>);
pub struct Scheduler(Sender<Update>);
pub fn start(db: Db) -> std::io::Result<Scheduler> {
    let (tx, rx) = channel::<Update>();
    std::thread::Builder::new()
        .name("umi-jobs".into())
        .spawn(move || {
            let Ok(mut active) = rx.recv() else { return };
            loop {
                for newer in rx.try_iter() {
                    active = newer
                }
                let (config, events) = &active;
                match db.pump(
                    config,
                    || {
                        let _ = events.send(());
                    },
                    provider::answer,
                ) {
                    Ok(true) => continue,
                    Err(_) => {
                        let _ = events.send(());
                    }
                    Ok(false) => {}
                }
                match rx.recv_timeout(Duration::from_secs(10)) {
                    Ok(newer) => active = newer,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        })?;
    Ok(Scheduler(tx))
}
#[tauri::command]
pub fn sync_scheduler(
    scheduler: State<'_, Scheduler>,
    config: Config,
    events: Channel<()>,
) -> Result<(), String> {
    scheduler
        .0
        .send((config, events))
        .map_err(|_| "执行队列不可用，请重启 umi。".into())
}
#[tauri::command]
pub async fn job_command(
    db: State<'_, Db>,
    command: Command,
    config: Config,
) -> Result<(), String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.job_command(command, &config).map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "执行队列写入失败。".to_string())?
}
