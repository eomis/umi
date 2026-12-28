use super::*;
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    uid: String,
    title: String,
    day: String,
    time: String,
}

pub(super) fn import(tx: &Connection, events: Vec<Event>) -> Result<WriteResult> {
    if events.is_empty() || events.len() > 1000 {
        return Err(Error::Invalid);
    }
    let mut count = 0;
    let mut first = None;
    for e in events {
        let uid = validate(&e.uid, 512)?;
        let title = validate(&e.title, 180)?;
        if e.day.len() != 10
            || e.time.len() != 5
            || e.time.as_str() >= "24:00"
            || !tx.query_row(
                "SELECT coalesce(date(julianday(?1))=?1 AND strftime('%H:%M',?2)=?2,0)",
                params![e.day, e.time],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(Error::Invalid);
        }
        let added = tx.execute(
            "INSERT INTO dates(title,day,time,kind,uid)
             SELECT ?1,?2,?3,'日程',?4
             WHERE NOT EXISTS(SELECT 1 FROM dates WHERE title=?1 AND day=?2 AND time=?3)
             ON CONFLICT(uid) DO NOTHING",
            params![title, e.day, e.time, uid],
        )?;
        if added == 1 {
            first.get_or_insert(e.day);
            count += 1;
        }
    }
    Ok(WriteResult::Calendar { count, first })
}
pub(super) fn validate_image(image: &str) -> Result<()> {
    let (mime, content) = image.split_once(',').ok_or(Error::Invalid)?;
    let magic = match mime {
        "data:image/png;base64" => "iVBORw0KGgo",
        "data:image/jpeg;base64" => "/9j/",
        _ => return Err(Error::Invalid),
    };
    if content.len() < 16
        || content.len() > 4 * 1024 * 1024
        || !content.starts_with(magic)
        || !content
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
    {
        return Err(Error::Invalid);
    }
    Ok(())
}
pub(super) fn attach(tx: &Connection, id: i64, image: String) -> Result<()> {
    validate_image(&image)?;
    tx.execute(
        "INSERT INTO attachments(document,image) VALUES(?,?)",
        params![id, image],
    )?;
    Ok(())
}
impl Store {
    pub fn attachment(&self, id: i64) -> Result<String> {
        Ok(self.lock()?.query_row(
            "SELECT image FROM attachments WHERE document=?",
            [id],
            |r| r.get(0),
        )?)
    }
}
#[test]
fn atomic_import_and_attachment() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let event = |uid: &str, day: &str| Event {
        uid: uid.into(),
        title: "Review".into(),
        day: day.into(),
        time: "12:00".into(),
    };
    assert!(db
        .apply(Action::ImportCalendar {
            events: vec![event("a", "2028-01-01"), event("b", "2028-02-31")]
        })
        .is_err());
    assert!(db.read().unwrap().dates.is_empty());
    for expected in [1, 0] {
        assert_eq!(
            db.apply(Action::ImportCalendar {
                events: vec![event("a", "2028-01-01"), event("a", "2028-01-02")]
            })
            .unwrap(),
            expected
        );
    }
    for (count, first) in [(2, Some("2029-03-01")), (0, None)] {
        let result = db
            .write(
                Action::ImportCalendar {
                    events: vec![
                        event("a", "2029-02-01"),
                        event("b", "2028-01-01"),
                        event("b", "2029-03-01"),
                        event("c", "2029-03-01"),
                        event("d", "2029-04-01"),
                    ],
                },
                false,
            )
            .unwrap();
        assert_eq!(
            serde_json::to_value(result).unwrap(),
            serde_json::json!({"count": count,"first":first})
        );
    }
    let stored = db.read().unwrap().dates.remove(0);
    assert_eq!(stored.uid.as_deref(), Some("a"));
    db.apply(Action::Date {
        id: Some(stored.id),
        title: "Moved".into(),
        day: "2028-02-01".into(),
        time: "09:30".into(),
        category: "日程".into(),
        task: None,
    })
    .unwrap();
    assert_eq!(
        db.apply(Action::ImportCalendar {
            events: vec![event("a", "2028-01-01")]
        })
        .unwrap(),
        0
    );
    assert_eq!(db.read().unwrap().dates[0].title, "Moved");
    let doc = |image: &str| Action::Document {
        title: "Photo".into(),
        body: "photo.png".into(),
        task: None,
        category: "文档".into(),
        image: Some(image.into()),
    };
    assert!(db.apply(doc("data:image/svg+xml;base64,AAAA")).is_err());
    assert!(db.read().unwrap().docs.is_empty());
    let data = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
    let id = db.apply(doc(data)).unwrap();
    assert_eq!(db.attachment(id).unwrap(), data);
    assert!(db.read().unwrap().docs[0].image);
}
