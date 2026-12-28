//! The WebView supplies bytes selected with its file picker, never a filesystem
//! path. A confirmed restore is bound to one validated, in-memory candidate.
mod archive;
mod preferences;
use super::{Store, SCHEMA};
use crate::Db;
use archive::Manifest;
use preferences::Preferences;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{
    ipc::{InvokeBody, Request},
    State,
};

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Failure {
    Invalid,
    Version,
    Size,
    Preferences,
    Storage,
    Busy,
    Changed,
}
type Result<T> = std::result::Result<T, Failure>;
impl From<rusqlite::Error> for Failure {
    fn from(_: rusqlite::Error) -> Self {
        Self::Invalid
    }
}
impl From<super::Error> for Failure {
    fn from(_: super::Error) -> Self {
        Self::Invalid
    }
}
impl From<serde_json::Error> for Failure {
    fn from(_: serde_json::Error) -> Self {
        Self::Invalid
    }
}
impl From<std::io::Error> for Failure {
    fn from(_: std::io::Error) -> Self {
        Self::Storage
    }
}

#[derive(Serialize)]
pub struct Preview {
    token: String,
    created: i64,
    schema: i64,
    messages: i64,
    tasks: i64,
    docs: i64,
    dates: i64,
    drafts: usize,
}
#[derive(Serialize)]
pub struct Previous {
    token: String,
    preferences: Preferences,
}
#[derive(Serialize)]
pub struct Prepared {
    preferences: Preferences,
    backup: String,
}

struct Candidate {
    token: String,
    db: Connection,
    prefs: Preferences,
    version: (u64, i64),
    prepared: bool,
}

pub struct Backups {
    store: Db,
    folder: PathBuf,
    stage: Mutex<Option<Candidate>>,
}
type Service = Arc<Backups>;

fn revision(db: &Connection) -> Result<(u64, i64)> {
    Ok((
        db.total_changes(),
        db.query_row("PRAGMA data_version", [], |r| r.get(0))?,
    ))
}

fn previous(db: &Connection) -> Result<Option<Previous>> {
    let row: Option<(String, String)> = db
        .query_row(
            "SELECT token,preferences FROM restore_guard WHERE id=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    row.map(|(token, json)| {
        let preferences = serde_json::from_str(&json)?;
        preferences::validate(&preferences)?;
        Ok(Previous { token, preferences })
    })
    .transpose()
}

fn idle(store: &Store, db: &Connection) -> Result<()> {
    let active:bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM jobs WHERE state='running') OR EXISTS(SELECT 1 FROM runs WHERE state IN ('running','queued'))",
        [],|r|r.get(0))?;
    if active || !store.1.lock().map_err(|_| Failure::Busy)?.is_empty() {
        return Err(Failure::Busy);
    }
    Ok(())
}

impl Backups {
    pub fn new(store: Db, folder: PathBuf) -> Service {
        Arc::new(Self {
            store,
            folder,
            stage: Mutex::default(),
        })
    }
    fn directory(&self) -> Result<PathBuf> {
        if !self.folder.symlink_metadata()?.is_dir() {
            return Err(Failure::Storage);
        }
        let dir = self.folder.join("Backups");
        #[cfg(unix)]
        let created = {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new().mode(0o700).create(&dir)
        };
        #[cfg(not(unix))]
        let created = fs::create_dir(&dir);
        if let Err(e) = created {
            if e.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(Failure::Storage);
            }
        }
        let metadata = dir.symlink_metadata()?;
        if !metadata.is_dir() {
            return Err(Failure::Storage);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(Failure::Storage);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err(Failure::Storage);
            }
        }
        Ok(dir)
    }
    fn save(&self, db: &Connection, preferences: Preferences, automatic: bool) -> Result<String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Failure::Storage)?;
        let manifest = Manifest {
            schema: SCHEMA,
            created: now.as_secs() as i64,
            preferences,
        };
        let bytes = archive::encode(db, &manifest)?;
        // Never replace working data with an archive that we cannot restore.
        archive::decode(&bytes)?;
        let dir = self.directory()?;
        let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
        temp.write_all(&bytes)?;
        temp.as_file().sync_all()?;
        let kind = if automatic {
            "before-restore"
        } else {
            "backup"
        };
        let name = format!("umi-{kind}-{}.umi", now.as_millis());
        let path = dir.join(&name);
        temp.persist_noclobber(&path)
            .map_err(|_| Failure::Storage)?;
        #[cfg(unix)]
        fs::File::open(&dir)?.sync_all()?;
        Ok(name)
    }
    fn export(&self, prefs: Preferences) -> Result<String> {
        let mut db = self.store.lock().map_err(|_| Failure::Busy)?;
        let tx = db.transaction()?;
        if previous(&tx)?.is_some() {
            return Err(Failure::Busy);
        }
        self.save(&tx, prefs, false)
    }
    fn inspect(&self, bytes: &[u8]) -> Result<Preview> {
        let mut stage = self.stage.try_lock().map_err(|_| Failure::Busy)?;
        if stage.as_ref().is_some_and(|s| s.prepared) {
            return Err(Failure::Busy);
        }
        *stage = None;
        let (manifest, db) = archive::decode(bytes)?;
        let token: String = db.query_row("SELECT hex(randomblob(16))", [], |r| r.get(0))?;
        let preview = Preview {
            token: token.clone(),
            created: manifest.created,
            schema: manifest.schema,
            messages: db.query_row("SELECT count(*) FROM messages", [], |r| r.get(0))?,
            tasks: db.query_row("SELECT count(*) FROM tasks", [], |r| r.get(0))?,
            // Count library records once, including those with an attached image.
            docs: db.query_row("SELECT count(*) FROM docs", [], |r| r.get(0))?,
            dates: db.query_row("SELECT count(*) FROM dates", [], |r| r.get(0))?,
            drafts: manifest
                .preferences
                .iter()
                .filter(|(key, value)| {
                    (key.as_str() == "chat" || key.starts_with("draft.")) && !value.is_empty()
                })
                .count(),
        };
        *stage = Some(Candidate {
            token,
            db,
            prefs: manifest.preferences,
            version: revision(&*self.store.lock().map_err(|_| Failure::Busy)?)?,
            prepared: false,
        });
        Ok(preview)
    }
    fn prepare(&self, token: &str, prefs: Preferences, confirmed: bool) -> Result<Prepared> {
        let mut stage = self.stage.lock().map_err(|_| Failure::Busy)?;
        let candidate = stage
            .as_mut()
            .filter(|s| confirmed && s.token == token && !s.prepared)
            .ok_or(Failure::Changed)?;
        let mut db = self.store.lock().map_err(|_| Failure::Busy)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        idle(&self.store, &tx)?;
        if previous(&tx)?.is_some() {
            return Err(Failure::Busy);
        }
        if candidate.version != revision(&tx)? {
            return Err(Failure::Changed);
        }
        let json = serde_json::to_string(&prefs)?;
        let backup = self.save(&tx, prefs, true)?;
        // Durable undo for WebView storage. SQL replacement and clearing this
        // row share a commit. A lost IPC response is resolved on next launch.
        tx.execute(
            "INSERT INTO restore_guard VALUES(1,?,?)",
            params![token, json],
        )?;
        let stamp = revision(&tx)?;
        tx.commit()?;
        candidate.version = stamp;
        candidate.prepared = true;
        Ok(Prepared {
            preferences: candidate.prefs.clone(),
            backup,
        })
    }
    fn finish(&self, token: &str, preferences: Preferences) -> Result<()> {
        let mut stage = self.stage.lock().map_err(|_| Failure::Busy)?;
        let candidate = stage
            .as_ref()
            .filter(|s| s.prepared && s.token == token && s.prefs == preferences)
            .ok_or(Failure::Changed)?;
        let mut db = self.store.lock().map_err(|_| Failure::Busy)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        idle(&self.store, &tx)?;
        if candidate.version != revision(&tx)?
            || tx.execute("DELETE FROM restore_guard WHERE token=?", [token])? != 1
        {
            return Err(Failure::Changed);
        }
        archive::replace(&tx, &candidate.db)?;
        tx.commit().map_err(|_| Failure::Storage)?;
        *stage = None;
        Ok(())
    }
    fn cancel(&self, token: &str, prefs: Preferences) -> Result<()> {
        let mut stage = self.stage.lock().map_err(|_| Failure::Busy)?;
        let db = self.store.lock().map_err(|_| Failure::Busy)?;
        if let Some(undo) = previous(&db)? {
            if undo.token != token || undo.preferences != prefs {
                return Err(Failure::Changed);
            }
            db.execute("DELETE FROM restore_guard WHERE token=?", [token])?;
        }
        if stage.as_ref().is_some_and(|s| s.token == token) {
            *stage = None;
        }
        Ok(())
    }
}

async fn run<T: Send + 'static>(
    service: State<'_, Service>,
    f: impl FnOnce(&Backups) -> Result<T> + Send + 'static,
) -> Result<T> {
    let backups = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || f(&backups))
        .await
        .map_err(|_| Failure::Storage)?
}

#[tauri::command]
pub async fn export_backup(
    service: State<'_, Service>,
    preferences: Preferences,
) -> Result<String> {
    run(service, move |s| s.export(preferences)).await
}
#[tauri::command]
pub async fn inspect_backup(service: State<'_, Service>, request: Request<'_>) -> Result<Preview> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(Failure::Invalid);
    };
    if bytes.len() > archive::MAX_BYTES {
        return Err(Failure::Size);
    }
    let bytes = bytes.clone();
    run(service, move |s| s.inspect(&bytes)).await
}
#[tauri::command]
pub async fn prepare_restore(
    service: State<'_, Service>,
    token: String,
    preferences: Preferences,
    confirmed: bool,
) -> Result<Prepared> {
    run(service, move |s| s.prepare(&token, preferences, confirmed)).await
}
#[tauri::command]
pub async fn commit_restore(
    tools: State<'_, crate::tools::Tools>,
    service: State<'_, Service>,
    token: String,
    preferences: Preferences,
) -> Result<()> {
    let tools = tools.inner().clone();
    run(service, move |s| {
        tools.restoring(|| s.finish(&token, preferences))
    })
    .await
}
#[tauri::command]
pub async fn pending_restore(service: State<'_, Service>) -> Result<Option<Previous>> {
    run(service, |s| {
        previous(&*s.store.lock().map_err(|_| Failure::Busy)?)
    })
    .await
}
#[tauri::command]
pub async fn cancel_restore(
    service: State<'_, Service>,
    token: String,
    preferences: Preferences,
) -> Result<()> {
    run(service, move |s| s.cancel(&token, preferences)).await
}
#[tauri::command]
pub async fn show_backups(service: State<'_, Service>) -> Result<()> {
    run(service, |s| {
        let dir = s.directory()?;
        #[cfg(target_os = "macos")]
        let opener = std::process::Command::new("/usr/bin/open");
        #[cfg(target_os = "windows")]
        let opener = std::process::Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").ok_or(Failure::Storage)?)
                .join("explorer.exe"),
        );
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let opener = std::process::Command::new("/usr/bin/xdg-open");
        let mut opener = opener;
        let mut child = opener.arg(dir).spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests;
