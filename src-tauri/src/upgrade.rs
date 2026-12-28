//! One-time compatibility boundary. No model calls or access to key material.
use rusqlite::{Connection, OpenFlags};
use std::{fs, io, path::Path, sync::OnceLock};
use tauri::Manager;

const PRIOR_ID: &str = "app.molly.desktop";
const PRIOR_DB: &str = "molly.sqlite3";
const PRIOR_LOCK: &str = "molly.lock";
const IMPORT_MARK: &str = ".imported-v6";
static CREDENTIAL_NAMESPACE: OnceLock<String> = OnceLock::new();
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn data_directory(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(folder)?;
    // Reject redirection of the database, its recovery files or the process lock.
    for name in [
        "",
        "umi.lock",
        "umi.sqlite3",
        "umi.sqlite3-wal",
        "umi.sqlite3-shm",
        "umi.sqlite3-journal",
    ] {
        let path = if name.is_empty() {
            folder.to_path_buf()
        } else {
            folder.join(name)
        };
        let metadata = match path.symlink_metadata() {
            Ok(info) => info,
            Err(error) if error.kind() == io::ErrorKind::NotFound && !name.is_empty() => continue,
            Err(error) => return Err(error),
        };
        if !(if name.is_empty() {
            metadata.is_dir()
        } else {
            metadata.is_file()
        }) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
    }
    Ok(())
}

pub fn credentials() -> &'static str {
    CREDENTIAL_NAMESPACE
        .get()
        .map(String::as_str)
        .unwrap_or("app.umi.desktop")
}

fn snapshot(from: &Path, to: &Path) -> Result<()> {
    let db = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.backup(rusqlite::MAIN_DB, to, None)?;
    Ok(())
}

fn import(folder: &Path, web: impl FnOnce() -> Result<()>) -> Result<()> {
    let target = folder.join("umi.sqlite3");
    let old = folder.with_file_name(PRIOR_ID);
    let db = old.join(PRIOR_DB);
    if target.try_exists()? || !db.try_exists()? {
        return Ok(());
    }
    let owner = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(old.join(PRIOR_LOCK))?;
    owner
        .try_lock()
        .map_err(|_| io::Error::other("请退出旧版应用后再启动 umi。"))?;
    let staged = tempfile::tempdir_in(folder)?;
    let copy = staged.path().join("umi.sqlite3");
    snapshot(&db, &copy)?;
    web()?;
    fs::write(folder.join(IMPORT_MARK), b"6")?;
    fs::rename(copy, target)?;
    Ok(())
}

fn backup_before_upgrade(folder: &Path) -> Result<()> {
    let db = folder.join("umi.sqlite3");
    if !db.try_exists()? {
        return Ok(());
    }
    let conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let dst = folder.join(if version < 8 {
        "umi-before-v8.sqlite3"
    } else if version == 8 {
        "umi-before-v9.sqlite3"
    } else {
        "umi-before-v10.sqlite3"
    });
    if (1..crate::db::SCHEMA).contains(&version) && !dst.try_exists()? {
        let tmp = tempfile::NamedTempFile::new_in(folder)?.into_temp_path();
        conn.backup(rusqlite::MAIN_DB, &tmp, None)?;
        tmp.persist_noclobber(dst)?;
    }
    Ok(())
}

pub fn prepare(app: &tauri::App, folder: &Path) -> Result<()> {
    let id = &app.config().identifier;
    import(folder, || {
        #[cfg(target_os = "macos")]
        {
            let root = app.path().home_dir()?.join("Library/WebKit");
            webkit(
                &root.join(PRIOR_ID).join("WebsiteData/Default"),
                &root.join(id).join("WebsiteData/Default"),
            )?;
        }
        #[cfg(target_os = "windows")]
        {
            let root = app.path().local_data_dir()?;
            for suffix in [
                "EBWebView/Default/Local Storage/leveldb",
                "Default/Local Storage/leveldb",
            ] {
                leveldb(
                    &root.join(PRIOR_ID).join(suffix),
                    &root.join(id).join(suffix),
                )?;
            }
        }
        Ok(())
    })?;
    backup_before_upgrade(folder)?;
    // Existing installations retain their OS credential namespace. Never
    // duplicate API keys or restore a removed key by falling back on lookup.
    let service = if folder.join(IMPORT_MARK).try_exists()? {
        PRIOR_ID
    } else {
        id
    };
    let _ = CREDENTIAL_NAMESPACE.set(service.to_owned());
    Ok(())
}

#[cfg(any(target_os = "macos", test))]
fn webkit(old: &Path, new: &Path) -> Result<()> {
    if !old.join("salt").try_exists()? || new.try_exists()? {
        return Ok(());
    }
    let parent = new
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)
        .map_err(io::Error::from)?;
    fs::create_dir_all(parent)?;
    let temp = tempfile::tempdir_in(parent)?;
    let out = temp.path().join("Default");
    fs::create_dir(&out)?;
    fs::copy(old.join("salt"), out.join("salt"))?;
    for dir in fs::read_dir(old)? {
        let dir = dir?;
        if !dir.file_type()?.is_dir() {
            continue;
        }
        for origin in fs::read_dir(dir.path())? {
            let origin = origin?;
            let local = "LocalStorage/localstorage.sqlite3";
            if !origin.file_type()?.is_dir() || !origin.path().join(local).try_exists()? {
                continue;
            }
            let dest = out.join(dir.file_name()).join(origin.file_name());
            fs::create_dir_all(dest.join("LocalStorage"))?;
            fs::copy(origin.path().join("origin"), dest.join("origin"))?;
            snapshot(&origin.path().join(local), &dest.join(local))?;
        }
    }
    fs::rename(out, new)?;
    Ok(())
}

#[cfg(any(target_os = "windows", test))]
fn leveldb(old: &Path, new: &Path) -> Result<()> {
    if !old.join("CURRENT").try_exists()? || new.try_exists()? {
        return Ok(());
    }
    let parent = new
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)
        .map_err(io::Error::from)?;
    fs::create_dir_all(parent)?;
    let temp = tempfile::tempdir_in(parent)?;
    let out = temp.path().join("leveldb");
    fs::create_dir(&out)?;
    for file in fs::read_dir(old)? {
        let file = file?;
        if file.file_type()?.is_file() && file.file_name() != "LOCK" {
            fs::copy(file.path(), out.join(file.file_name()))?;
        }
    }
    fs::rename(out, new)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    #[test]
    fn private_new_data_directory_refuses_redirected_database() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("profile");
        data_directory(&dir).unwrap();
        assert_eq!(dir.metadata().unwrap().permissions().mode() & 0o777, 0o700);
        symlink(root.path().join("external"), dir.join("umi.sqlite3")).unwrap();
        assert!(data_directory(&dir).is_err());
    }
    #[test]
    fn v9_upgrade_does_not_overwrite_the_previous_snapshot() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Connection::open(tmp.path().join("umi.sqlite3")).unwrap();
        store
            .execute_batch("PRAGMA user_version=9; CREATE TABLE fixture(x INTEGER);")
            .unwrap();
        std::fs::write(tmp.path().join("umi-before-v9.sqlite3"), b"previous").unwrap();
        backup_before_upgrade(tmp.path()).unwrap();
        let copy = Connection::open(tmp.path().join("umi-before-v10.sqlite3")).unwrap();
        assert_eq!(
            copy.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            9
        );
        assert_eq!(
            std::fs::read(tmp.path().join("umi-before-v9.sqlite3")).unwrap(),
            b"previous"
        );
    }
    #[test]
    fn v8_upgrade_keeps_a_separate_original_snapshot() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("umi.sqlite3");
        let store = Connection::open(path).unwrap();
        store
            .execute_batch("PRAGMA user_version=8; CREATE TABLE fixture(x INTEGER);")
            .unwrap();
        backup_before_upgrade(tmp.path()).unwrap();
        let copy = Connection::open(tmp.path().join("umi-before-v9.sqlite3")).unwrap();
        assert_eq!(
            copy.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            8
        );
    }
    #[test]
    fn upgrade_backup_preserves_previous_db() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("umi.sqlite3");
        let db = Connection::open(path).unwrap();
        db.execute_batch(
            "PRAGMA user_version=6; CREATE TABLE test(x INTEGER);INSERT INTO test VALUES(1);",
        )
        .unwrap();
        backup_before_upgrade(tmp.path()).unwrap();
        db.execute_batch("INSERT INTO test VALUES(2)").unwrap();
        backup_before_upgrade(tmp.path()).unwrap();
        let copy = Connection::open(tmp.path().join("umi-before-v8.sqlite3")).unwrap();
        assert_eq!(
            copy.query_row("SELECT count(*) FROM test", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
    #[test]
    fn wal_snapshot_is_retryable_and_never_overwrites() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join(PRIOR_ID);
        let new = root.path().join("app.umi.desktop");
        fs::create_dir(&old).unwrap();
        fs::create_dir(&new).unwrap();
        let db = Connection::open(old.join(PRIOR_DB)).unwrap();
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE fixture(id INTEGER); INSERT INTO fixture VALUES(17);").unwrap();
        let owner = fs::File::create(old.join(PRIOR_LOCK)).unwrap();
        owner.try_lock().unwrap();
        assert!(import(&new, || Ok(())).is_err());
        drop(owner);
        assert!(import(&new, || Err("interrupted".into())).is_err());
        let path = new.join("umi.sqlite3");
        assert!(!path.exists());
        import(&new, || Ok(())).unwrap();
        db.execute("DELETE FROM fixture", []).unwrap();
        import(&new, || panic!("duplicated import")).unwrap();
        let v = Connection::open(path)
            .unwrap()
            .query_row("SELECT id FROM fixture", [], |r| r.get::<_, i64>(0))
            .unwrap();
        assert_eq!(v, 17);
    }
    #[test]
    fn only_local_storage_crosses_profiles() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("old");
        let origin = old.join("a/b");
        let new = root.path().join("new");
        fs::create_dir_all(origin.join("LocalStorage")).unwrap();
        fs::write(old.join("salt"), "s").unwrap();
        fs::write(origin.join("origin"), "o").unwrap();
        fs::write(origin.join("Cookies"), "x").unwrap();
        let db = Connection::open(origin.join("LocalStorage/localstorage.sqlite3")).unwrap();
        db.execute_batch("CREATE TABLE fixture(id INTEGER);")
            .unwrap();
        webkit(&old, &new).unwrap();
        assert!(!new.join("a/b/Cookies").exists());
        assert!(new.join("a/b/LocalStorage/localstorage.sqlite3").exists());
        fs::write(old.join("CURRENT"), "manifest").unwrap();
        fs::write(old.join("LOCK"), "x").unwrap();
        let target = new.join("leveldb");
        leveldb(&old, &target).unwrap();
        assert!(target.join("CURRENT").exists());
        assert!(!target.join("LOCK").exists());
    }
}
