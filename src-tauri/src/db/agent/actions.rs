// All mutations occur within the same transaction as the input lease and receipt.
use super::*;
pub(super) fn target<'a>(s: &'a Snapshot, id: i64) -> Result<&'a Task> {
    s.tasks
        .iter()
        .copied()
        .find(|t| t.id == id && !t.archived && t.status != "done")
        .ok_or(Error::Conflict)
}
pub(super) fn unverified(reply: &str) -> bool {
    let x = reply.to_lowercase();
    matches_any(
        &x,
        &[
            "我已",
            "已经为",
            "已经帮",
            "已经设置",
            "已经创建",
            "已经安排",
            "已为",
            "已帮",
            "已设",
            "已安排",
            "已建",
            "已新建",
            "已创建",
            "已发",
            "已记录",
            "已记",
            "已通知",
            "已委派",
            "已交",
            "已完成",
            "已排",
            "我会在",
            "已处理",
            "已更新",
            "已执行",
            "已添加",
            "已保存",
            "已提交",
            "我会提醒",
            "我会跟进",
            "设置好了",
            "安排好了",
            "我让",
            "i've",
            "i have ",
            "i’ll remind",
            "i'll remind",
            "scheduled",
            "reminder set",
            "created the",
            "sent the",
            "done!",
        ],
    )
}
pub(super) fn status_name(x: &str) -> Result<&'static str> {
    match x {
        "active" => Ok("进行中"),
        "mine" => Ok("等我处理"),
        "waiting" => Ok("等待中"),
        "done" => Ok("已完成"),
        _ => Err(Error::Invalid),
    }
}
pub(super) fn duplicates(db: &Connection, title: &str) -> Result<Vec<i64>> {
    let key = norm(title);
    if key.is_empty() {
        return Err(Error::Invalid);
    }
    let mut q = db.prepare("SELECT id,title FROM tasks WHERE archived=0")?;
    let mut ids = vec![];
    for row in q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, name) = row?;
        let name = norm(&name);
        if name == key
            || (key.chars().count() >= 5 && strsim::normalized_levenshtein(&name, &key) >= 0.85)
        {
            ids.push(id)
        }
    }
    Ok(ids)
}
pub(super) fn current(tx: &Connection, t: &Task) -> Result<bool> {
    tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM tasks WHERE id=? AND revision=? AND archived=0)",
        params![t.id, t.revision],
        |r| r.get(0),
    )
    .map_err(Into::into)
}
pub(super) fn fields(t: Option<&Task>, p: &Decision) -> Result<(Properties, Vec<Check>)> {
    let mut props = t.map(|t| t.properties.clone()).unwrap_or_default();
    if !p.next.is_empty() {
        props.insert("下一步".into(), validate(&p.next, 500)?.into());
    }
    if p.status == "done" {
        props.remove("下一步");
    }
    let mut steps = t.map(|t| t.checklist.clone()).unwrap_or_default();
    if p.steps.len() > 20 {
        return Err(Error::Invalid);
    }
    let signature = |s: &str| {
        s.trim_end_matches(['。', '!', '！', '.'])
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    for raw in &p.steps {
        let text = validate(raw, 500)?;
        if !steps.iter().any(|c| signature(&c.text) == signature(text)) {
            steps.push(Check {
                text: text.into(),
                done: false,
            })
        }
    }
    if !p.complete.is_empty() {
        let existing = t.ok_or(Error::Invalid)?;
        if !existing.checklist.iter().any(|c| c.text == p.complete) {
            return Err(Error::Invalid);
        }
        let step = steps
            .iter_mut()
            .find(|c| c.text == p.complete)
            .ok_or(Error::Invalid)?;
        step.done = true;
    }
    if steps.len() > 200 || props.len() > 40 {
        return Err(Error::Invalid);
    }
    Ok((props, steps))
}
pub(super) fn create(
    tx: &Connection,
    s: &Snapshot,
    p: &Decision,
    title: &str,
    msg: Option<i64>,
) -> Result<i64> {
    let status = if p.status.is_empty() {
        if p.action == "delegate"
            || matches_any(
                &instruction(s.text),
                &["帮我", "交给", "跟进", "负责", "委派"],
            )
        {
            "active"
        } else {
            "mine"
        }
    } else {
        &p.status
    };
    status_name(status)?;
    if status == "done" {
        return Err(Error::Invalid);
    }
    let parent = if p.parent == 0 {
        None
    } else {
        Some(target(s, p.parent)?)
    };
    if let Some(t) = parent {
        if !current(tx, t)? {
            return Err(Error::Conflict);
        }
    }
    let space = if p.space == 0 {
        parent.and_then(|t| t.space)
    } else {
        if !s.context["spaces"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|v| v["id"] == p.space))
        {
            return Err(Error::Invalid);
        }
        Some(p.space)
    };
    let (properties, steps) = fields(None, p)?;
    tx.execute("INSERT INTO tasks(title,status,description,source,properties,checklist,parent,space) VALUES(?,?,?,?,?,?,?,?)",params![title,status,p.description,msg,encode(Some(properties))?,encode(Some(steps))?,parent.map(|t|t.id),space])?;
    Ok(tx.last_insert_rowid())
}
pub(super) fn update(tx: &Connection, t: &Task, p: &Decision, raw: &str) -> Result<bool> {
    let status = if p.status.is_empty() {
        &t.status
    } else {
        &p.status
    };
    status_name(status)?;
    if !p.complete.is_empty() && matches_any(raw, &["没", "未", "不", "?", "？", "not "]) {
        return Err(Error::Invalid);
    }
    if !p.complete.is_empty()
        && !matches_any(
            raw,
            &[
                "已完成",
                "已排",
                "我会在",
                "已处理",
                "已通过",
                "勾选",
                "做完",
                "完成了",
                "通过了",
                "确认完成",
                "done",
                "finished",
            ],
        )
    {
        return Err(Error::Invalid);
    }
    let (props, steps) = fields(Some(t), p)?;
    if status == "done" {
        let confirmed = matches_any(
            raw,
            &[
                "标记完成",
                "标记为完成",
                "确认完成",
                "已完成",
                "完成了",
                "做完了",
                "mark complete",
                "mark as done",
            ],
        ) && !matches_any(raw, &["没", "未", "不", "?", "？", "not "]);
        let unfinished: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM tasks WHERE parent=? AND archived=0 AND status!='done')",
            [t.id],
            |r| r.get(0),
        )?;
        if !confirmed || steps.iter().any(|s| !s.done) || unfinished {
            return Err(Error::Invalid);
        }
    }
    let mut description = t.description.clone();
    if !p.description.is_empty() {
        let addition = validate(&p.description, 2000)?;
        if !description.lines().any(|l| l.trim() == addition) {
            if !description.is_empty() {
                description.push('\n')
            }
            description.push_str(addition);
            validate(&description, 8000)?;
        }
    }
    if description == t.description
        && status == &t.status
        && props == t.properties
        && steps == t.checklist
    {
        return Ok(false);
    }
    changed(tx.execute("UPDATE tasks SET description=?,status=?,properties=?,checklist=?,revision=revision+1,updated=unixepoch() WHERE id=? AND revision=? AND archived=0",params![description,status,encode(Some(props))?,encode(Some(steps))?,t.id,t.revision])?)?;
    Ok(true)
}
// For an implicit calendar entry require both a task instruction and one
// unambiguous day + clock in the user's own words. Never parse quoted material.
pub(super) fn task_time(
    tx: &Connection,
    raw: &str,
    clock: &Value,
) -> Result<Option<(String, String)>> {
    use std::sync::LazyLock;
    static WHEN: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
        r"(?x)(今天|明天|后天|today|tomorrow|\d{4}-\d{2}-\d{2})\s*(?:at\s+)?(早上|上午|中午|下午|晚上|晚)?\s*([0-9]{1,2})(?:[:：]([0-9]{2})|点(?:([0-9]{1,2})分|半|整)?|\s*(am|pm)\b)"
    ).unwrap()
    });
    if !matches_any(
        raw,
        &[
            "新建",
            "建个",
            "建一",
            "建任务",
            "建事项",
            "建待办",
            "添加",
            "新增",
            "创建",
            "create ",
            "add ",
        ],
    ) || !matches_any(raw, &["任务", "事项", "待办", "task", "to-do", "todo"])
    {
        return Ok(None);
    }
    let mut hits = WHEN.captures_iter(raw);
    let Some(c) = hits.next() else {
        return Ok(None);
    };
    let tail = &raw[c.get(0).unwrap().end()..];
    if hits.next().is_some()
        || matches_any(
            raw,
            &[
                "不要排",
                "不用排",
                "无需排",
                "无需提醒",
                "不设提醒",
                "仅记录",
                "只记录",
                "without scheduling",
                "no reminder",
            ],
        )
        || tail.starts_with(|v: char| v.is_ascii_digit())
        || matches_any(
            &tail.chars().take(3).collect::<String>(),
            &[
                "左右", "之前", "以后", "之后", "或是", "点", "至", "一刻", "三刻",
            ],
        )
        || tail.trim_start().starts_with("pm")
        || tail.trim_start().starts_with("am")
    {
        return Ok(None);
    }
    let delta = match &c[1] {
        "今天" | "today" => Some(0),
        "明天" | "tomorrow" => Some(1),
        "后天" => Some(2),
        _ => None,
    };
    let day = if let Some(n) = delta {
        tx.query_row(
            "SELECT date(?,? || ' days')",
            params![clock.as_str(), n],
            |r| r.get(0),
        )?
    } else {
        c[1].to_string()
    };
    let period = c.get(2).or_else(|| c.get(6)).map_or("", |m| m.as_str());
    let mut hour: u8 = c[3].parse().map_err(|_| Error::Schedule)?;
    if !period.is_empty() && !(1..=12).contains(&hour)
        || (hour == 12 && matches!(period, "早上" | "上午" | "晚上" | "晚"))
    {
        return Ok(None);
    }
    match period {
        "下午" | "晚上" | "晚" | "pm" => hour = hour % 12 + 12,
        "中午" if (1..=2).contains(&hour) => hour += 12,
        "中午" if hour < 11 => return Ok(None),
        "早上" | "上午" | "am" => hour %= 12,
        "" if c[0].contains('点') && hour <= 12 => return Ok(None),
        _ => (),
    }
    let minute = c
        .get(4)
        .or_else(|| c.get(5))
        .map_or(if c[0].ends_with('半') { 30 } else { 0 }, |m| {
            m.as_str().parse::<u8>().unwrap()
        });
    Ok(Some((day, format!("{hour:02}:{minute:02}"))))
}

pub(super) fn schedule(
    tx: &Connection,
    p: &Decision,
    task: Option<i64>,
) -> Result<(Option<i64>, String)> {
    let kind = match p.kind.as_str() {
        "" => "提醒",
        "跟进" | "提醒" | "截止" | "日程" => p.kind.as_str(),
        _ => return Err(Error::Invalid),
    };
    let title = if p.title.is_empty() {
        tx.query_row("SELECT title FROM tasks WHERE id=?", [task], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
        .ok_or(Error::Invalid)?
    } else {
        validate(&p.title, 180)?.to_string()
    };
    if p.day.len()!=10||p.time.len()!=5||p.time.as_str()>="24:00"||!tx.query_row("SELECT coalesce(date(julianday(?1))=?1 AND strftime('%H:%M',?2)=?2 AND ?1||' '||?2>strftime('%Y-%m-%d %H:%M','now','localtime'),0)",params![p.day,p.time],|r|r.get::<_,bool>(0))?{return Err(Error::Schedule)}
    let exists=tx.query_row("SELECT EXISTS(SELECT 1 FROM dates WHERE task IS ? AND title=? AND day=? AND time=? AND kind=?)",params![task,title,p.day,p.time,kind],|r|r.get::<_,bool>(0))?;
    let line = format!("{} {} · {} · {}", p.day, p.time, kind, title);
    if exists {
        return Ok((None, format!("已有安排，未重复添加。{line}")));
    }
    tx.execute(
        "INSERT INTO dates(title,day,time,kind,task) VALUES(?,?,?,?,?)",
        params![title, p.day, p.time, kind, task],
    )?;
    Ok((Some(tx.last_insert_rowid()), format!("已安排 {line}")))
}
