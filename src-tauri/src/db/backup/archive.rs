//! Logical SQLite snapshot. Only data crosses the boundary. Neither a schema,
//! an index, a trigger, nor any SQL supplied by a file is ever executed.
use super::{preferences, Failure, Preferences, Result};
use crate::db::{memory, Store, SCHEMA};
use rusqlite::{params_from_iter, types::Value, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub(super) const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAGIC: &[u8] = b"UMI\x01";
const HEADER: usize = MAGIC.len() + 32;

// Column order is fixed by umi's numbered migrations. Ignore internal tables
// (especially restore_guard) and derived full-text search data.
fn tables(schema: i64) -> impl Iterator<Item = &'static str> {
    [
        (1, "messages"),
        (1, "tasks"),
        (1, "comments"),
        (1, "history"),
        (2, "spaces"),
        (2, "dates"),
        (2, "docs"),
        (2, "memories"),
        (2, "receipts"),
        (3, "runs"),
        (3, "retired_sources"),
        (3, "memory_clock"),
        (6, "observations"),
        (8, "jobs"),
        (9, "attachments"),
        (2, "sqlite_sequence"),
    ]
    .into_iter()
    .filter(move |(since, _)| *since <= schema)
    .map(|(_, table)| table)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
    pub schema: i64,
    pub created: i64,
    pub preferences: Preferences,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Cell {
    Null,
    Integer(i64),
    Text(String),
    Binding([u8; 32]),
}

fn row_values(row: &rusqlite::Row<'_>) -> rusqlite::Result<Vec<Value>> {
    (0..row.as_ref().column_count())
        .map(|idx| row.get(idx))
        .collect()
}

fn select(table: &str) -> String {
    if table == "sqlite_sequence" {
        // Never move unrelated counters (e.g. tool history) between devices.
        return "SELECT name,seq FROM sqlite_sequence WHERE name IN ('memories','jobs') ORDER BY rowid".into();
    }
    format!("SELECT * FROM {table} ORDER BY rowid")
}

fn insertion(db: &Connection, table: &str) -> Result<String> {
    if table == "sqlite_sequence" {
        // Explicit AUTOINCREMENT ids already advanced these counters.
        db.execute(
            "DELETE FROM sqlite_sequence WHERE name IN ('memories','jobs')",
            [],
        )?;
    }
    let n = db
        .prepare(&format!("SELECT * FROM {table}"))?
        .column_count();
    Ok(format!(
        "INSERT INTO {table} VALUES ({})",
        vec!["?"; n].join(",")
    ))
}

// Export uses ordinal values. Reject unexpected columns or triggers before
// reading anything (even a database claiming the current user_version).
fn check_schema(db: &Connection, schema: i64) -> Result<()> {
    fn definitions(db: &Connection, schema: i64) -> Result<Vec<(String, String)>> {
        let mut stmt=db.prepare(
            "SELECT name, sql, type FROM sqlite_schema WHERE type IN ('table','trigger','view') ORDER BY name"
        )?;
        let mut rows = stmt.query([])?;
        let mut result = Vec::new();
        while let Some(row) = rows.next()? {
            let name: String = row.get(0)?;
            let sql: String = row.get(1)?;
            if tables(schema).any(|t| t == name)
                || name == "restore_guard"
                || name == "memory_terms"
                || row.get::<_, String>(2)? == "trigger"
            {
                result.push((name, sql.replace("\r\n", "\n")));
            }
        }
        Ok(result)
    }
    let current: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if schema != current {
        return Err(Failure::Version);
    }
    let known = Connection::open_in_memory()?;
    Store::migrate(&known, schema)?;
    if definitions(db, schema)? != definitions(&known, schema)? {
        return Err(Failure::Invalid);
    }
    Ok(())
}

fn integrity(db: &Connection) -> Result<()> {
    let ok: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if ok != "ok" || db.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(Failure::Invalid);
    }
    Ok(())
}

// Called inside a single read or IMMEDIATE transaction, including committed WAL
// frames. Row framing bounds parsing costs and detects missing/extra tables.
pub(super) fn encode(db: &Connection, manifest: &Manifest) -> Result<Vec<u8>> {
    preferences::validate(&manifest.preferences)?;
    check_schema(db, manifest.schema)?;
    integrity(db)?;
    let mut out = vec![0; HEADER];
    out[..MAGIC.len()].copy_from_slice(MAGIC);
    serde_json::to_writer(&mut out, manifest)?;
    out.push(b'\n');
    for table in tables(manifest.schema) {
        out.extend_from_slice(table.as_bytes());
        out.push(b'\n');
        let mut stmt = db.prepare(&select(table))?;
        for row in stmt.query_map([], row_values)? {
            let fields = row?
                .into_iter()
                .map(|v| {
                    Ok(match v {
                        Value::Integer(i) => Cell::Integer(i),
                        Value::Text(t) => Cell::Text(t),
                        Value::Null => Cell::Null,
                        Value::Blob(b) if table == "jobs" => {
                            Cell::Binding(b.try_into().map_err(|_| Failure::Invalid)?)
                        }
                        _ => return Err(Failure::Invalid),
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            serde_json::to_writer(&mut out, &fields)?;
            out.push(b'\n');
            if out.len() > MAX_BYTES {
                return Err(Failure::Size);
            }
        }
    }
    if out.len() > MAX_BYTES {
        return Err(Failure::Size);
    }
    let hash = Sha256::digest(&out[HEADER..]);
    out[MAGIC.len()..HEADER].copy_from_slice(&hash);
    Ok(out)
}

pub(super) fn decode(bytes: &[u8]) -> Result<(Manifest, Connection)> {
    if bytes.len() > MAX_BYTES {
        return Err(Failure::Size);
    }
    if !bytes.starts_with(b"UMI") || bytes.len() <= HEADER {
        return Err(Failure::Invalid);
    }
    if !bytes.starts_with(MAGIC) {
        return Err(Failure::Version);
    }
    let data = &bytes[HEADER..];
    if Sha256::digest(data)[..] != bytes[MAGIC.len()..HEADER] || !data.ends_with(b"\n") {
        return Err(Failure::Invalid);
    }
    let mut lines = data[..data.len() - 1].split(|b| *b == b'\n').peekable();
    let manifest: Manifest = serde_json::from_slice(lines.next().ok_or(Failure::Invalid)?)?;
    if !(1..=SCHEMA).contains(&manifest.schema) {
        return Err(Failure::Version);
    }
    if !(1..=253402300799).contains(&manifest.created) {
        return Err(Failure::Invalid);
    }
    preferences::validate(&manifest.preferences)?;

    let mut db = Connection::open_in_memory()?;
    db.execute_batch(
        "PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY; PRAGMA max_page_count=65536;",
    )?;
    let tx = db.transaction()?;
    Store::migrate(&tx, manifest.schema)?;
    clear(&tx, manifest.schema)?;
    for table in tables(manifest.schema) {
        if lines.next() != Some(table.as_bytes()) {
            return Err(Failure::Invalid);
        }
        let mut insert = tx.prepare(&insertion(&tx, table)?)?;
        while let Some(line) = lines.next_if(|line| line.starts_with(b"[")) {
            // Allow the full 4 MiB image payload plus the data URL and row framing.
            if line.len() > 4 * 1024 * 1024 + 1024 {
                return Err(Failure::Size);
            }
            let fields: Vec<Cell> = serde_json::from_slice(line)?;
            if table == "sqlite_sequence"
                && !matches!(fields.as_slice(),[Cell::Text(name),Cell::Integer(n)] if (name=="memories" || (name=="jobs" && manifest.schema>=8)) && *n>=0)
            {
                return Err(Failure::Invalid);
            }
            if fields.len() != insert.parameter_count() {
                return Err(Failure::Invalid);
            }
            let values = fields
                .into_iter()
                .map(|field| {
                    Ok(match field {
                        Cell::Integer(n) if n.unsigned_abs() <= 9_007_199_254_740_991 => {
                            Value::Integer(n)
                        }
                        Cell::Text(t) => Value::Text(t),
                        Cell::Null => Value::Null,
                        Cell::Binding(b) if table == "jobs" => Value::Blob(b.to_vec()),
                        _ => return Err(Failure::Invalid),
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            insert.execute(params_from_iter(values))?;
        }
    }
    if lines.next().is_some() {
        return Err(Failure::Invalid);
    }
    Store::migrate(&tx, SCHEMA)?;
    // A transferred queue must never trigger a provider request or publish
    // automatically, even when the destination uses the same account.
    tx.execute_batch("UPDATE runs SET state='interrupted' WHERE state IN ('running','queued');
        UPDATE jobs SET state='paused',reason='恢复后请确认重试' WHERE state IN ('running','queued');
        UPDATE jobs SET reason='恢复后请核对结果' WHERE state='prepared' AND reason='';")?;
    memory::expire(&tx)?;
    verify(&tx)?;
    tx.commit()?;
    Ok((manifest, db))
}

fn clear(db: &Connection, schema: i64) -> Result<()> {
    db.execute_batch("PRAGMA defer_foreign_keys=ON")?;
    // Clear trigger inputs before their output (retired_sources, memory_clock).
    for table in tables(schema) {
        if table != "sqlite_sequence" {
            db.execute(&format!("DELETE FROM {table}"), [])?;
        }
    }
    Ok(())
}

fn verify(db: &Connection) -> Result<()> {
    let mut images = db.prepare("SELECT image FROM attachments")?;
    for row in images.query_map([], |r| r.get::<_, String>(0))? {
        crate::db::library::validate_image(&row?).map_err(|_| Failure::Invalid)?;
    }
    integrity(db)?;
    let invalid:bool = db.query_row("SELECT
        EXISTS(SELECT 1 FROM sqlite_sequence WHERE name IN ('memories','jobs') AND (typeof(seq)!='integer' OR seq<0))
        OR EXISTS(SELECT name FROM sqlite_sequence WHERE name IN ('memories','jobs') GROUP BY name HAVING count(*)>1)
        OR EXISTS(SELECT 1 FROM tasks WHERE id<=0 OR revision<1 OR parent=id)
        OR EXISTS(SELECT 1 FROM memories WHERE length(body)>1000)
        OR (SELECT count(*) FROM memories WHERE usage='always')>3
        OR EXISTS(SELECT 1 FROM jobs j JOIN comments c ON c.id=j.input
            WHERE c.task!=j.task OR c.role!='user' OR length(binding)!=32 OR (state='prepared' AND (result IS NULL OR NOT json_valid(result))))
        OR EXISTS(SELECT 1 FROM dates WHERE date(julianday(day)) IS NOT day OR strftime('%H:%M',time) IS NOT time OR time>='24:00')",
        [],|r|r.get(0))?;
    if invalid {
        return Err(Failure::Invalid);
    }
    let ws = Store::read_snapshot(db)?;
    // Validate that a task hierarchy has no cycles before UI traversal.
    let mut parents: std::collections::HashMap<_, _> =
        ws.tasks.iter().map(|t| (t.id, t.parent)).collect();
    for id in ws.tasks.iter().map(|t| t.id) {
        let mut current = Some(id);
        let mut chain = std::collections::HashSet::new();
        while let Some(id) = current {
            if !chain.insert(id) {
                return Err(Failure::Invalid);
            }
            current = parents.remove(&id).flatten();
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn portable_files_exclude_local_tool_authority() {
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let mut db = store.lock().unwrap();
    db.execute_batch("INSERT INTO tasks(id,title,status) VALUES(1,'item','mine');
        INSERT INTO docs(id,title,body,kind,task) VALUES(1,'test','sample','file',1);
        INSERT INTO attachments VALUES(1,'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=');
        INSERT INTO tool_runs(task,revision,policy,kind,target,state) VALUES(1,1,0,'test','device-only','preview');").unwrap();
    let info = Manifest {
        schema: SCHEMA,
        created: 1700000000,
        preferences: Preferences::default(),
    };
    let bytes = encode(&db, &info).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("device-only"));
    let (_, candidate) = decode(&bytes).unwrap();
    let tx = db.transaction().unwrap();
    replace(&tx, &candidate).unwrap();
    tx.commit().unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM tool_runs", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM attachments", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    db.execute("UPDATE attachments SET image='invalid'", [])
        .unwrap();
    assert!(decode(&encode(&db, &info).unwrap()).is_err());
}

pub(super) fn replace(target: &Connection, source: &Connection) -> Result<()> {
    target.execute("DELETE FROM tool_runs", [])?;
    clear(target, SCHEMA)?;
    for table in tables(SCHEMA) {
        let mut insert = target.prepare(&insertion(target, table)?)?;
        let mut read = source.prepare(&select(table))?;
        for row in read.query_map([], row_values)? {
            insert.execute(params_from_iter(row?))?;
        }
    }
    let mut stmt = target.prepare("SELECT id,body,usage FROM memories")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        memory::index(
            target,
            r.get(0)?,
            &r.get::<_, String>(1)?,
            &r.get::<_, String>(2)?,
        )?;
    }
    verify(target)
}

#[cfg(test)]
#[test]
fn followup_state_round_trips_and_v9_archives_upgrade_before_replace() {
    for schema in [9, 10] {
        let source = Connection::open_in_memory().unwrap();
        Store::migrate(&source, schema).unwrap();
        source.execute_batch("INSERT INTO tasks(title,status) VALUES('sample','mine');
            INSERT INTO dates(title,day,time,kind,task) VALUES('check','2020-02-03','10:00','跟进',1);").unwrap();
        if schema == 9 {
            source
                .execute("INSERT INTO comments(task,body) VALUES(1,'暂停跟进')", [])
                .unwrap();
        } else {
            source
                .execute("UPDATE tasks SET followup_paused=1", [])
                .unwrap();
        }
        let bytes = encode(
            &source,
            &Manifest {
                schema,
                created: 1,
                preferences: Preferences::default(),
            },
        )
        .unwrap();
        let (_, candidate) = decode(&bytes).unwrap();
        let dest = Store::open(std::path::Path::new(":memory:")).unwrap();
        {
            let mut db = dest.lock().unwrap();
            let tx = db.transaction().unwrap();
            replace(&tx, &candidate).unwrap();
            tx.commit().unwrap();
        }
        assert!(dest.read().unwrap().tasks[0].followup_paused);
        assert_eq!(dest.review_due().unwrap(), 0);
    }
}
