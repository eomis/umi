use super::*;
fn create(source: Option<i64>) -> Action {
    Action::Create {
        title: "  决定内测版本  ".into(),
        source,
        space: None,
        description: None,
        parent: None,
        status: None,
    }
}
fn post(id: i64, revision: i64) -> Action {
    Action::Comment {
        id,
        revision,
        body: "保留侧边栏".into(),
    }
}
fn note(db: &Store) -> i64 {
    db.apply(Action::Note {
        task: None,
        body: "下周复盘".into(),
    })
    .unwrap()
}
#[test]
fn column_creation_persists_only_known_statuses() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("board.sqlite");
    let db = Store::open(&path).unwrap();
    let in_column = |column: &str| {
        let mut action = create(None);
        if let Action::Create { status, .. } = &mut action {
            *status = Some(column.into());
        }
        db.apply(action)
    };
    assert!(in_column("other").is_err());
    in_column("active").unwrap();
    drop(db);
    let data = Store::open(&path).unwrap().read().unwrap();
    assert_eq!(data.tasks.len(), 1);
    assert_eq!(data.tasks[0].status, "active");
}
#[test]
fn reopening_preserves_task_comment_and_origin() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("数据.sqlite");
    let a = Store::open(&path).unwrap();
    let mid = note(&a);
    let id = a.apply(create(Some(mid))).unwrap();
    a.apply(post(id, 1)).unwrap();
    a.apply(Action::Edit {
        space: None,
        description: None,
        pinned: None,
        properties: None,
        checklist: None,
        archived: None,
        id,
        revision: 2,
        title: "内测".into(),
        status: "done".into(),
    })
    .unwrap();
    drop(a);
    let b = Store::open(&path).unwrap();
    let data = b.read().unwrap();
    assert_eq!(data.tasks[0].source, Some(mid));
    assert_eq!(data.tasks[0].status, "done");
    assert_eq!(data.comments[0].body, "保留侧边栏");
    assert_eq!(data.messages[0].body, "下周复盘");
    assert_eq!(
        b.lock()
            .unwrap()
            .query_row("SELECT count(*) FROM history", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        3
    )
}
#[test]
fn two_connections_cannot_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    let a = Store::open(&path).unwrap();
    let b = Store::open(&path).unwrap();
    let id = a.apply(create(None)).unwrap();
    a.apply(post(id, 1)).unwrap();
    assert!(matches!(b.apply(post(id, 1)), Err(Error::Conflict)));
    assert_eq!(b.read().unwrap().comments.len(), 1);
    assert_eq!(b.read().unwrap().tasks[0].revision, 2)
}
#[test]
fn origin_unique_and_valid() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    assert!(db.apply(create(Some(99))).is_err());
    let id = note(&db);
    db.apply(create(Some(id))).unwrap();
    assert!(matches!(db.apply(create(Some(id))), Err(Error::Duplicate)));
    assert_eq!(db.read().unwrap().tasks.len(), 1)
}
#[test]
fn stale_or_duplicate_answer_rejected() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let first = note(&db);
    let last = note(&db);
    assert!(db
        .run(Input::Chat(first), |_| Ok(agent::empty_reply()))
        .is_err());
    db.run(Input::Chat(last), |_| Ok(agent::empty_reply()))
        .unwrap();
    assert!(db
        .run(Input::Chat(last), |_| Ok(agent::empty_reply()))
        .is_err());
    assert_eq!(db.read().unwrap().messages.len(), 3)
}
#[test]
fn validation() {
    assert!(validate("　 ", 180).is_err());
    assert!(validate("A\0B", 180).is_err());
    assert!(validate("任务", 1).is_err());
    assert_eq!(validate(" 任务 ", 2).unwrap(), "任务");
}
#[test]
fn unknown_schema_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    Connection::open(&path)
        .unwrap()
        .execute_batch("PRAGMA user_version=99")
        .unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Newer)))
}
