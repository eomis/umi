//! Local review order is shared by the live picker and saved answers.
//! Never rebuild an old answer from the current tasks or the wall clock.
use super::*;

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub(in crate::db) struct Overview {
    pending: usize,
    active: usize,
    overdue: usize,
    items: Vec<Item>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::db) struct Review {
    #[serde(flatten)]
    pub(super) snapshot: Overview,
    // The picker needs every ID. The receipt stores just the rendered rows.
    order: Vec<i64>,
    // Last local minute before an event expires or a deadline becomes overdue.
    valid_through: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct Item {
    id: i64,
    revision: i64,
    title: String,
    next: String,
    reason: Reason,
    date: Option<When>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Reason {
    Overdue,
    Date,
    Pinned,
    Recent,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct When {
    id: i64,
    day: String,
    time: String,
    kind: String,
}

impl Overview {
    pub(super) fn reply(&self) -> String {
        let mut text = if self.pending == 0 {
            "目前没有等你处理的事项。".to_owned()
        } else {
            format!("有 {} 件事等你处理。", self.pending)
        };
        if self.overdue > 0 {
            text.push_str(&format!("其中 {} 件已逾期。", self.overdue));
        }
        if self.active > 0 {
            text.push_str(&format!("另有 {} 件正在进行。", self.active));
        }
        text
    }
}

pub(in crate::db) fn rank(tx: &Connection) -> Result<Review> {
    // Acknowledgement dismisses a notification, not the deadline. Pick one
    // actual date row per task so its kind and time cannot disagree.
    let mut statement = tx.prepare(
        "WITH clock(now) AS (SELECT strftime('%Y-%m-%d%H:%M','now','localtime')),
         eligible AS (
           SELECT d.id,d.task,d.day,d.time,d.kind, (d.kind='截止' AND d.day||d.time<clock.now) AS overdue
           FROM dates d JOIN tasks t ON t.id=d.task CROSS JOIN clock
           WHERE t.archived=0 AND t.status='mine' AND (d.kind!='跟进' OR t.followup_paused=0) AND
             (d.kind='截止' OR (d.acknowledged=0 AND (d.kind!='日程' OR d.day||d.time>=clock.now)))
         ), ranked AS (
           SELECT *, row_number() OVER (
             PARTITION BY task ORDER BY overdue DESC,day,time,kind='截止' DESC,id
           ) AS position FROM eligible
         )
         SELECT t.id,t.revision,t.title,t.pinned,
           d.id,d.day,d.time,d.kind,coalesce(d.overdue,0),
           (SELECT min(day||'T'||time) FROM eligible WHERE NOT overdue AND kind IN ('截止','日程'))
         FROM tasks t LEFT JOIN ranked d ON d.task=t.id AND d.position=1
         WHERE t.archived=0 AND t.status='mine'
         ORDER BY coalesce(d.overdue,0) DESC,d.id IS NULL,d.day,d.time,d.kind='截止' DESC,
           t.pinned DESC,t.updated DESC,t.id DESC",
    )?;
    // Parse properties and checklists only for the three visible rows.
    let mut next = tx.prepare(
        "SELECT coalesce(nullif(trim(json_extract(t.properties,'$.下一步')),''),
             (SELECT json_extract(value,'$.text') FROM json_each(t.checklist)
              WHERE NOT json_extract(value,'$.done') ORDER BY key LIMIT 1),'')
         FROM tasks t WHERE t.id=?",
    )?;
    let mut rows = statement.query([])?;
    let mut valid_through = None;
    let mut items = Vec::new();
    let mut order = Vec::new();
    let mut overdue = 0;
    while let Some(row) = rows.next()? {
        let id = row.get(0)?;
        if order.is_empty() {
            valid_through = row.get(9)?;
        }
        order.push(id);
        let late: bool = row.get(8)?;
        overdue += usize::from(late);
        if items.len() == 3 {
            continue;
        }
        let date = match row.get::<_, Option<i64>>(4)? {
            Some(id) => Some(When {
                id,
                day: row.get(5)?,
                time: row.get(6)?,
                kind: row.get(7)?,
            }),
            None => None,
        };
        let reason = if late {
            Reason::Overdue
        } else if date.is_some() {
            Reason::Date
        } else if row.get::<_, bool>(3)? {
            Reason::Pinned
        } else {
            Reason::Recent
        };
        items.push(Item {
            id,
            revision: row.get(1)?,
            title: row.get(2)?,
            next: next.query_row([id], |r| r.get(0))?,
            reason,
            date,
        });
    }
    let active = tx.query_row(
        "SELECT count(*) FROM tasks WHERE archived=0 AND status='active'",
        [],
        |r| r.get(0),
    )?;
    Ok(Review {
        snapshot: Overview {
            pending: order.len(),
            active,
            overdue,
            items,
        },
        order,
        valid_through,
    })
}
