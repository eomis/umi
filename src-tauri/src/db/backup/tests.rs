use super::*;
use crate::db::Action;
use sha2::{Digest, Sha256};

fn service() -> (tempfile::TempDir, Service) {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::open(&dir.path().join("umi.sqlite3")).unwrap();
    let backups = Backups::new(Arc::new(db), dir.path().to_owned());
    (dir, backups)
}

fn prefs() -> Preferences {
    [
        ("name", r#""River""#),
        ("language", "en"),
        ("layout", r#""list""#),
        ("chat", "未发出的草稿\nline two"),
        ("draft.1", "a draft"),
        ("quote.1", r#""quoted text""#),
        ("read", r#"{"1":2}"#),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

fn note(s: &Backups, text: &str) {
    s.store
        .apply(Action::Note {
            body: text.into(),
            task: None,
        })
        .unwrap();
}

fn file(s: &Backups) -> Vec<u8> {
    let name = s.export(prefs()).unwrap();
    fs::read(s.directory().unwrap().join(name)).unwrap()
}

fn rehash(payload: &[u8]) -> Vec<u8> {
    [b"UMI\x01".as_slice(), &Sha256::digest(payload), payload].concat()
}

#[test]
fn wal_cross_device_roundtrip_includes_drafts_rebuilds_search_and_pauses_jobs() {
    let (_dir, source) = service();
    let (_other, dest) = service();
    note(&source, "source");
    note(&dest, "destination");
    source
        .store
        .lock()
        .unwrap()
        .execute_batch(
            "
        INSERT INTO tasks(title,status,source) VALUES('project','mine',1);
        INSERT INTO history(task,revision,title,status) VALUES(1,1,'project','mine');
        INSERT INTO comments(task,body) VALUES(1,'comment');
        INSERT INTO jobs(task,input,due,agent,binding,state) VALUES(1,1,0,'',zeroblob(32),'queued');
        INSERT INTO runs(lane,input,state) VALUES(0,1,'running');
        INSERT INTO memories(body) VALUES('synthetic test');
        INSERT INTO memories(body) VALUES('retired text');
        DELETE FROM memories WHERE id=2;
        INSERT INTO docs(title,body,kind,task) VALUES('test','draft','文档',1);
        INSERT INTO dates(title,day,time,kind,task) VALUES('date','2030-09-15','08:30','提醒',1);
        CREATE TABLE test_tool_policy(id INTEGER PRIMARY KEY,grants TEXT);
        INSERT INTO test_tool_policy VALUES(1,'private-test-value');
        CREATE TABLE tool_events(id INTEGER PRIMARY KEY AUTOINCREMENT);
        INSERT INTO tool_events DEFAULT VALUES;
    ",
        )
        .unwrap();
    let bytes = file(&source);
    let text = String::from_utf8_lossy(&bytes);
    for unexpected in [
        "private-test-value",
        "tool_events",
        "retired text",
        "restore_guard",
    ] {
        assert!(!text.contains(unexpected));
    }
    let preview = dest.inspect(&bytes).unwrap();
    assert_eq!((preview.messages, preview.tasks, preview.drafts), (1, 1, 2));
    let token = preview.token;
    assert!(matches!(
        dest.prepare(&token, Preferences::new(), false),
        Err(Failure::Changed)
    ));
    assert!(matches!(
        dest.prepare("other", Preferences::new(), true),
        Err(Failure::Changed)
    ));
    let pre = dest.prepare(&token, Preferences::new(), true).unwrap();
    assert_eq!(pre.preferences, prefs());
    let old = fs::read(dest.directory().unwrap().join(pre.backup)).unwrap();
    let (meta, copy) = archive::decode(&old).unwrap();
    assert!(meta.preferences.is_empty());
    assert_eq!(
        Store::read_snapshot(&copy).unwrap().messages[0].body,
        "destination"
    );
    dest.finish(&token, prefs()).unwrap();
    assert_eq!(dest.finish(&token, prefs()), Err(Failure::Changed));
    let ws = dest.store.read().unwrap();
    assert_eq!(ws.messages[0].body, "source");
    assert_eq!(ws.tasks[0].source, Some(1));
    assert_eq!(ws.pending[0].state, "interrupted");
    assert_eq!(ws.jobs[0].state, "paused");
    assert_eq!(
        (ws.dates.len(), ws.docs.len(), ws.comments.len()),
        (1, 1, 1)
    );
    let db = dest.store.lock().unwrap();
    assert!(previous(&db).unwrap().is_none());
    assert_eq!(
        db.query_row(
            "SELECT rowid FROM memory_terms WHERE memory_terms MATCH 'synthetic'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    db.execute("INSERT INTO memories(body) VALUES('new')", [])
        .unwrap();
    assert_eq!(db.last_insert_rowid(), 3);
}

#[test]
fn migration_upgrades_old_data_and_rejects_newer_or_malformed_packages() {
    let (_dir, s) = service();
    let v1 = Connection::open_in_memory().unwrap();
    Store::migrate(&v1, 1).unwrap();
    v1.execute(
        "INSERT INTO messages(role,body) VALUES('user','legacy')",
        [],
    )
    .unwrap();
    let bytes = archive::encode(
        &v1,
        &Manifest {
            schema: 1,
            created: 1,
            preferences: prefs(),
        },
    )
    .unwrap();
    let preview = s.inspect(&bytes).unwrap();
    assert_eq!(preview.schema, 1);
    assert_eq!((preview.docs, preview.dates), (0, 0));
    let ready = s.prepare(&preview.token, Preferences::new(), true).unwrap();
    s.finish(&preview.token, ready.preferences).unwrap();
    assert_eq!(s.store.read().unwrap().messages[0].body, "legacy");
    let payload = std::str::from_utf8(&bytes[36..]).unwrap();
    let newer = rehash(payload.replace("\"schema\":1", "\"schema\":99").as_bytes());
    assert!(matches!(s.inspect(&newer), Err(Failure::Version)));
    for invalid in [
        bytes[..bytes.len() - 1].to_vec(),
        b"SQLite format 3\0".to_vec(),
        rehash(
            payload
                .replace("messages\n", "DROP TABLE messages;\n")
                .as_bytes(),
        ),
        rehash(payload.replace("legacy", "").as_bytes()),
        rehash(format!("{payload}CREATE TRIGGER unauthorized\n").as_bytes()),
        rehash(
            payload
                .replace("tasks\n", "tasks\n[1,\"dangling\",\"mine\",1,999,1]\n")
                .as_bytes(),
        ),
    ] {
        assert!(matches!(s.inspect(&invalid), Err(Failure::Invalid)));
    }
    assert_eq!(s.store.read().unwrap().messages[0].body, "legacy");
}

#[test]
fn sensitive_and_malformed_settings_rejected_even_with_a_valid_checksum() {
    let (_dir, s) = service();
    let bytes = file(&s);
    let body = std::str::from_utf8(&bytes[36..]).unwrap();
    for key in [
        "provider",
        "agents",
        "sources",
        "apiKey",
        "tokens",
        "draft.1.secret",
        "draft.-2",
        "__proto__",
        "tool_policy",
    ] {
        assert!(matches!(
            s.inspect(&rehash(
                body.replace("\"chat\":", &format!("\"{key}\":")).as_bytes()
            )),
            Err(Failure::Preferences)
        ));
        let mut p = prefs();
        p.insert(key.to_owned(), "synthetic".into());
        assert_eq!(s.export(p), Err(Failure::Preferences));
    }
    let mut p = prefs();
    p.insert("avatar".into(), r#""https://invalid.example/image""#.into());
    assert_eq!(s.export(p), Err(Failure::Preferences));
}

#[test]
fn concurrency_and_interruption_cannot_overwrite_newer_data() {
    let (dir, s) = service();
    let bytes = file(&s);
    let stale = s.inspect(&bytes).unwrap();
    note(&s, "later");
    assert!(matches!(
        s.prepare(&stale.token, prefs(), true),
        Err(Failure::Changed)
    ));
    let token = s.inspect(&bytes).unwrap().token;
    s.prepare(&token, prefs(), true).unwrap();
    assert!(matches!(s.inspect(&bytes), Err(Failure::Busy)));
    assert!(matches!(s.export(prefs()), Err(Failure::Busy)));
    let path = dir.path().join("umi.sqlite3");
    let writer = Connection::open(&path).unwrap();
    writer
        .execute(
            "INSERT INTO messages(role,body) VALUES('user','external')",
            [],
        )
        .unwrap();
    assert_eq!(s.finish(&token, prefs()), Err(Failure::Changed));
    assert_eq!(s.cancel(&token, Preferences::new()), Err(Failure::Changed));
    drop(s);
    let reopened = Backups::new(Arc::new(Store::open(&path).unwrap()), dir.path().to_owned());
    let undo = previous(&reopened.store.lock().unwrap()).unwrap().unwrap();
    assert_eq!(undo.preferences, prefs());
    reopened.cancel(&undo.token, undo.preferences).unwrap();
    assert_eq!(reopened.store.read().unwrap().messages[1].body, "external");
}

#[test]
fn failed_replace_rolls_back_deleted_rows_and_keeps_recovery_guard() {
    let (_dir, s) = service();
    note(&s, "old");
    let bytes = file(&s);
    note(&s, "keep");
    s.store.lock().unwrap().execute_batch("CREATE TEMP TRIGGER abort_insert BEFORE INSERT ON messages BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
    let token = s.inspect(&bytes).unwrap().token;
    s.prepare(&token, prefs(), true).unwrap();
    assert!(s.finish(&token, prefs()).is_err());
    assert_eq!(s.store.read().unwrap().messages.len(), 2);
    assert!(previous(&s.store.lock().unwrap()).unwrap().is_some());
    s.cancel(&token, prefs()).unwrap();
}

#[test]
fn refuses_active_requests_and_missing_safety_backup() {
    let (dir, s) = service();
    let (_other, source) = service();
    let bytes = file(&source);
    note(&s, "keep");
    s.store
        .lock()
        .unwrap()
        .execute_batch("INSERT INTO runs(lane,input,state) VALUES(0,1,'running')")
        .unwrap();
    let token = s.inspect(&bytes).unwrap().token;
    assert!(matches!(
        s.prepare(&token, prefs(), true),
        Err(Failure::Busy)
    ));
    s.store.recover().unwrap();
    fs::write(dir.path().join("Backups"), b"blocked").unwrap();
    let token = s.inspect(&bytes).unwrap().token;
    assert!(matches!(
        s.prepare(&token, prefs(), true),
        Err(Failure::Storage)
    ));
    assert_eq!(s.store.read().unwrap().messages[0].body, "keep");
}

#[cfg(unix)]
#[test]
fn private_files_and_no_symlink_escape() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let (dir, s) = service();
    let name = s.export(prefs()).unwrap();
    let folder = dir.path().join("Backups");
    assert_eq!(
        folder.metadata().unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        folder.join(name).metadata().unwrap().permissions().mode() & 0o777,
        0o600
    );
    let (other, second) = service();
    symlink(&folder, other.path().join("Backups")).unwrap();
    assert_eq!(second.export(prefs()), Err(Failure::Storage));
}

#[test]
fn claimed_current_version_cannot_smuggle_a_column_or_trigger_into_the_snapshot() {
    for ddl in [
        "ALTER TABLE messages ADD COLUMN secret TEXT",
        "CREATE TRIGGER extra AFTER INSERT ON messages BEGIN DELETE FROM docs; END",
        "DROP TRIGGER memory_deleted",
    ] {
        let (_dir, s) = service();
        s.store.lock().unwrap().execute_batch(ddl).unwrap();
        assert_eq!(s.export(prefs()), Err(Failure::Invalid));
        assert!(!s.folder.join("Backups").exists());
    }
}

#[test]
fn every_numbered_schema_migrates_from_clean_snapshot() {
    for schema in 1..=SCHEMA {
        let source = Connection::open_in_memory().unwrap();
        Store::migrate(&source, schema).unwrap();
        let bytes = archive::encode(
            &source,
            &Manifest {
                schema,
                created: 1,
                preferences: Preferences::new(),
            },
        )
        .unwrap();
        let (_, copy) = archive::decode(&bytes).unwrap();
        assert_eq!(
            copy.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            SCHEMA
        );
    }
}

#[test]
fn concurrent_wal_commit_never_splits_a_snapshot() {
    let (dir, service) = service();
    note(&service, "first");
    let mut reader = service.store.lock().unwrap();
    let tx = reader.transaction().unwrap();
    // Pin the same read snapshot used by export() before a different
    // connection commits a message and its linked task.
    assert!(previous(&tx).unwrap().is_none());
    let writer = Connection::open(dir.path().join("umi.sqlite3")).unwrap();
    writer
        .execute_batch(
            "BEGIN IMMEDIATE;
        INSERT INTO messages(role,body) VALUES('user','second');
        INSERT INTO tasks(title,status,source) VALUES('second','mine',2);
        COMMIT;",
        )
        .unwrap();
    let bytes = archive::encode(
        &tx,
        &Manifest {
            schema: SCHEMA,
            created: 1,
            preferences: prefs(),
        },
    )
    .unwrap();
    tx.commit().unwrap();
    let (_, copy) = archive::decode(&bytes).unwrap();
    let original = Store::read_snapshot(&copy).unwrap();
    let live = Store::read_snapshot(&reader).unwrap();
    assert_eq!((original.messages.len(), original.tasks.len()), (1, 0));
    assert_eq!((live.messages.len(), live.tasks.len()), (2, 1));
}

#[test]
fn replacing_linked_data_rebuilds_references_without_stale_search_hits() {
    let (_dir, s) = service();
    note(&s, "source");
    s.store.lock().unwrap().execute_batch("
        INSERT INTO tasks(title,status,source) VALUES('task','mine',1);
        INSERT INTO receipts(message,task,source,elapsed,outcome,revision) VALUES(1,1,'test',2,'ok',1);
        INSERT INTO messages(role,body,task,receipt) VALUES('assistant','saved',1,1);
        INSERT INTO memories(body,message,evidence) VALUES('preserved',1,'[1]');
    ").unwrap();
    let bytes = file(&s);
    s.store
        .apply(Action::Memory {
            id: None,
            category: None,
            usage: None,
            body: "obsolete".into(),
        })
        .unwrap();
    let preview = s.inspect(&bytes).unwrap();
    let ready = s.prepare(&preview.token, prefs(), true).unwrap();
    s.finish(&preview.token, ready.preferences).unwrap();
    let current = s.store.read().unwrap();
    assert_eq!(current.messages[1].receipt, Some(1));
    assert_eq!(current.memories[0].evidence, vec![1]);
    let db = s.store.lock().unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM memory_terms WHERE memory_terms MATCH 'obsolete'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn manual_two_device_move_and_return_preserve_links_and_roll_back_failed_import() {
    use crate::tools::Tools;
    const IMAGE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";

    // Transfer only the user-selected file between two independent data directories.
    fn transfer(from: &Backups, to: &Backups, settings: &Preferences) -> Vec<u8> {
        let name = from.export(settings.clone()).unwrap();
        let copy = to.folder.join(&name);
        fs::copy(from.directory().unwrap().join(name), &copy).unwrap();
        let bytes = fs::read(copy).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("device-only"));
        assert!(!text.contains("tool_runs"));
        bytes
    }

    fn check_links(device: &Backups, docs: usize, dates: usize) {
        let ws = device.store.read().unwrap();
        assert_eq!(ws.tasks[0].source, Some(ws.messages[0].id));
        assert_eq!(ws.comments[0].task, ws.tasks[0].id);
        assert_eq!((ws.docs.len(), ws.dates.len()), (docs, dates));
        assert!(ws.docs.iter().all(|d| d.task == Some(ws.tasks[0].id)));
        assert!(ws.dates.iter().all(|d| d.task == Some(ws.tasks[0].id)));
        assert_eq!(ws.dates[0].uid.as_deref(), Some("calendar-a"));
        let photo = ws.docs.iter().find(|d| d.image).unwrap();
        assert_eq!(photo.title, "Photo");
        assert_eq!(device.store.attachment(photo.id).unwrap(), IMAGE);
    }

    let (dir_a, a) = service();
    let (_dir_b, b) = service();
    let tools_a = Tools::new(a.store.clone()).unwrap();
    let tools_b = Tools::new(b.store.clone()).unwrap();
    note(&a, "From A");
    note(&b, "Before import on B");
    a.store.lock().unwrap().execute_batch("
        INSERT INTO tasks(title,status,source) VALUES('Trip','mine',1);
        INSERT INTO comments(task,body) VALUES(1,'On A');
        INSERT INTO docs(title,body,kind,task) VALUES('Photo','caption','image',1),('Plan','details','note',1);
        INSERT INTO dates(title,day,time,kind,task,uid) VALUES('Meet','2030-04-10','09:00','日程',1,'calendar-a');
        INSERT INTO tool_runs(task,revision,policy,kind,target,state) VALUES(1,1,1,'read','device-only-a','preview');
    ").unwrap();
    a.store
        .lock()
        .unwrap()
        .execute(
            "INSERT INTO attachments(document,image) VALUES(1,?)",
            [IMAGE],
        )
        .unwrap();
    let mut local_b = Preferences::from([("chat".into(), "B original".into())]);
    let outgoing = transfer(&a, &b, &prefs());
    let first = b.inspect(&outgoing).unwrap();
    assert_eq!((first.docs, first.dates, first.drafts), (2, 1, 2));
    let ready = b.prepare(&first.token, local_b.clone(), true).unwrap();
    let before_b = fs::read(b.directory().unwrap().join(ready.backup)).unwrap();
    let (meta, old_b) = archive::decode(&before_b).unwrap();
    assert_eq!(meta.preferences, local_b);
    assert_eq!(
        Store::read_snapshot(&old_b).unwrap().messages[0].body,
        "Before import on B"
    );
    local_b = ready.preferences;
    tools_b
        .restoring(|| b.finish(&first.token, local_b.clone()))
        .unwrap();
    assert_eq!(local_b, prefs());
    check_links(&b, 2, 1);
    assert!(!b
        .store
        .lock()
        .unwrap()
        .prepare("SELECT 1 FROM tool_runs")
        .unwrap()
        .exists([])
        .unwrap());

    // B makes independent changes. A keeps its local copy until it explicitly imports again.
    b.store.lock().unwrap().execute_batch("
        INSERT INTO comments(task,body) VALUES(1,'On B');
        INSERT INTO docs(title,body,kind,task) VALUES('Return','update','note',1);
        INSERT INTO dates(title,day,time,kind,task,uid) VALUES('Return','2030-04-12','10:00','日程',1,'calendar-b');
        INSERT INTO tool_runs(task,revision,policy,kind,target,state) VALUES(1,1,2,'read','device-only-b','preview');
    ").unwrap();
    local_b.insert("language".into(), "zh-CN".into());
    local_b.insert("draft.1".into(), "来自 B 的草稿".into());
    let returning = transfer(&b, &a, &local_b);
    check_links(&a, 2, 1);
    let mut local_a = prefs();
    local_a.insert("chat".into(), "A local edit".into());

    // Abort late in the replacement, after deleting the destination records and tool history.
    a.store
        .lock()
        .unwrap()
        .execute_batch(
            "CREATE TEMP TRIGGER fail_photo BEFORE INSERT ON attachments
        BEGIN SELECT RAISE(ABORT, 'simulated attachment write failure'); END;",
        )
        .unwrap();
    let failed = a.inspect(&returning).unwrap();
    let pending = a.prepare(&failed.token, local_a.clone(), true).unwrap();
    assert!(tools_a
        .restoring(|| a.finish(&failed.token, pending.preferences))
        .is_err());
    check_links(&a, 2, 1);
    let undo = previous(&a.store.lock().unwrap()).unwrap().unwrap();
    assert_eq!(undo.preferences, local_a);
    a.cancel(&undo.token, undo.preferences).unwrap();
    assert_eq!(
        a.store
            .lock()
            .unwrap()
            .query_row("SELECT target FROM tool_runs", [], |r| r
                .get::<_, String>(0))
            .unwrap(),
        "device-only-a"
    );

    a.store
        .lock()
        .unwrap()
        .execute_batch("DROP TRIGGER temp.fail_photo")
        .unwrap();
    let second = a.inspect(&returning).unwrap();
    assert_eq!((second.docs, second.dates, second.drafts), (3, 2, 2));
    let prepared = a.prepare(&second.token, local_a, true).unwrap();
    tools_a
        .restoring(|| a.finish(&second.token, prepared.preferences.clone()))
        .unwrap();
    assert_eq!(prepared.preferences, local_b);
    drop(tools_a);
    drop(a);
    let reopened = Backups::new(
        Arc::new(Store::open(&dir_a.path().join("umi.sqlite3")).unwrap()),
        dir_a.path().to_owned(),
    );
    check_links(&reopened, 3, 2);
    assert_eq!(reopened.store.read().unwrap().comments[1].body, "On B");
    assert!(!reopened
        .store
        .lock()
        .unwrap()
        .prepare("SELECT 1 FROM tool_runs")
        .unwrap()
        .exists([])
        .unwrap());
    assert!(previous(&reopened.store.lock().unwrap()).unwrap().is_none());
}
