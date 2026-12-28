use super::*;
use serde_json::json;

fn comment(store: &Store, body: &str) {
    let revision = store.read().unwrap().tasks[0].revision;
    store
        .apply(Action::Comment {
            id: 1,
            revision,
            body: body.into(),
        })
        .unwrap();
}

fn seed(db: &Connection) {
    db.execute_batch(
        "INSERT INTO tasks(title,status) VALUES('One','mine');
        INSERT INTO dates(title,day,time,kind,task) VALUES('check','2020-01-01','09:00','跟进',1);",
    )
    .unwrap();
}

#[test]
fn persisted_intent_survives_unrelated_input_quotes_restart_and_stale_actions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.sqlite");
    let store = Store::open(&path).unwrap();
    seed(&store.lock().unwrap());
    for text in [
        "> 暂停跟进\n\n讨论这句话",
        "不用提醒小王，提醒我就行",
        "别暂停跟进，明天务必继续",
        "她说‘暂停跟进’",
        "要不要暂停跟进？",
        "U-002 暂停跟进",
    ] {
        comment(&store, text);
        assert!(!store.read().unwrap().tasks[0].followup_paused, "{text}");
    }
    comment(&store, "先不要跟进，可以吗？");
    comment(&store, "收到文件");
    comment(&store, "Should we resume follow-ups?");
    store
        .apply(Action::Note {
            task: Some(1),
            body: "Just a note\n\n引用资料《消息 #1 · 我》\n恢复跟进".into(),
        })
        .unwrap();
    assert_eq!(store.review_due().unwrap(), 0);
    drop(store);
    let store = Store::open(&path).unwrap();
    let snapshot = store.read().unwrap();
    assert_eq!(json!(snapshot.tasks[0])["followupPaused"], true);
    assert!(matches!(
        store.apply(Action::Followup {
            id: 1,
            revision: 1,
            paused: false
        }),
        Err(Error::Conflict)
    ));
    assert!(matches!(
        store.apply(Action::Acknowledge {
            id: 1,
            day: "2020-01-01".into(),
            time: "09:00".into()
        }),
        Err(Error::Conflict)
    ));
    assert_eq!(store.review_due().unwrap(), 0);
    assert!(!store.read().unwrap().dates[0].acknowledged);
    comment(&store, "> stop following up\n\nPlease resume follow-ups.");
    assert!(!store.read().unwrap().tasks[0].followup_paused);
    assert_eq!(store.review_due().unwrap(), 1);
    assert_eq!(store.review_due().unwrap(), 0);
    assert!(store.read().unwrap().dates[0].acknowledged);
}

#[test]
fn retractions_and_failed_comment_writes_leave_no_partial_change() {
    let store = Store::open(Path::new(":memory:")).unwrap();
    seed(&store.lock().unwrap());
    comment(&store, "Pause follow-ups");
    comment(&store, "上次说的‘不用跟进’作废");
    assert!(!store.read().unwrap().tasks[0].followup_paused);
    store
        .lock()
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER fail BEFORE INSERT ON history BEGIN SELECT RAISE(ABORT,'test'); END;",
        )
        .unwrap();
    assert!(store
        .apply(Action::Comment {
            id: 1,
            revision: 3,
            body: "暂停跟进".into()
        })
        .is_err());
    let ws = store.read().unwrap();
    assert_eq!((ws.tasks[0].revision, ws.comments.len()), (3, 2));
    assert!(!ws.tasks[0].followup_paused);
}

#[test]
fn v9_upgrade_preserves_unconsumed_commands_and_rolls_back_bad_schema() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v9.sqlite");
    let db = Connection::open(&path).unwrap();
    Store::migrate(&db, 9).unwrap();
    seed(&db);
    db.execute_batch(
        "INSERT INTO comments(task,body) VALUES(1,'暂停跟进'),(1,'另外一件事');
        INSERT INTO comments(task,body,role) VALUES(1,'恢复跟进','assistant');
        CREATE TRIGGER fail BEFORE UPDATE ON tasks BEGIN SELECT RAISE(ABORT,'rollback'); END;",
    )
    .unwrap();
    assert!(Store::open(&path).is_err());
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        9
    );
    assert!(db.prepare("SELECT followup_paused FROM tasks").is_err());
    db.execute_batch("DROP TRIGGER fail").unwrap();
    drop(db);
    let store = Store::open(&path).unwrap();
    assert!(store.read().unwrap().tasks[0].followup_paused);
    assert_eq!(store.review_due().unwrap(), 0);
    store
        .apply(Action::Followup {
            id: 1,
            revision: 1,
            paused: false,
        })
        .unwrap();
    drop(store);
    let store = Store::open(&path).unwrap();
    assert_eq!(store.review_due().unwrap(), 1);
}
