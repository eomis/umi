//! An inference is a proposal about a snapshot. No DB lock is held while the provider runs.
use super::*;
use rusqlite::OptionalExtension;
use schemars::JsonSchema;
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Clone, Copy)]
pub enum Input {
    Chat(i64),
    Comment { task: i64, id: i64 },
}
impl Input {
    fn comment_id(self) -> Option<i64> {
        match self {
            Self::Comment { id, .. } => Some(id),
            Self::Chat(_) => None,
        }
    }
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Decision {
    #[serde(default)]
    status: String,
    #[serde(default)]
    next: String,
    #[serde(default)]
    day: String,
    #[serde(default)]
    time: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    agent: String,
    #[serde(default)]
    steps: Vec<String>,
    #[serde(default)]
    complete: String,
    #[serde(default)]
    parent: i64,
    #[serde(default)]
    space: i64,
    action: String,
    task: i64,
    title: String,
    description: String,
    reply: String,
    #[serde(default)]
    report: String,
    memory: String,
    #[serde(default, rename = "memoryBasis")]
    memory_basis: String,
    #[serde(default, rename = "memoryCategory")]
    memory_category: String,
    #[serde(default, rename = "memoryTarget")]
    memory_target: i64,
}
pub fn inspect_target(body: &str) -> Option<i64> {
    serde_json::from_str::<Decision>(body)
        .ok()
        .filter(|d| d.action == "inspect")
        .map(|d| d.task)
}
pub fn hesitant(raw: &str) -> bool {
    let request = instruction(raw).to_lowercase();
    matches_any(
        &request,
        &[
            "先别",
            "不需要",
            "不要",
            "不用",
            "不想",
            "别建",
            "取消",
            "也许",
            "可能",
            "随口",
            "假如",
            "比如",
            "假设",
            "考虑一下",
            "maybe",
            "don't",
            "do not",
            "仅记录",
            "只记录",
            "先不",
            "暂不",
            "别再",
            "不打扰",
            "别打扰",
            "先停",
            "no need",
            "do nothing",
            "just discussing",
            "leave it",
            "stop reminding",
            "not now",
            "don’t",
            "无需",
            "不必",
            "别让",
            "只讨论",
            "暂时不",
        ],
    ) || (matches_any(&request, &["?", "？"])
        && !matches_any(
            &request,
            &[
                "帮我",
                "请安排",
                "请把",
                "请你",
                "请创建",
                "麻烦",
                "能否",
                "可以帮",
                "could you",
                "please ",
            ],
        ))
}
pub fn valid_delegation(body: &str) -> bool {
    serde_json::from_str::<Decision>(body)
        .is_ok_and(|d| d.action == "delegate" && d.agent.chars().count() <= 32 && d.task >= 0)
}
pub fn schema() -> Value {
    let mut s = json!(schemars::schema_for!(Decision));
    let object = s.as_object_mut().unwrap();
    object.remove("$schema");
    object.remove("title");
    // Strict providers require every property. Legacy local replies may omit new fields.
    let properties = object["properties"].as_object_mut().unwrap();
    for field in properties.values_mut().filter_map(Value::as_object_mut) {
        field.remove("default");
    }
    let required = json!(properties.keys().collect::<Vec<_>>());
    object.insert("required".into(), required);
    s
}
#[cfg(test)]
pub fn empty_reply() -> String {
    json!({"action":"none","task":0,"title":"","description":"","reply":"收到","memory":""})
        .to_string()
}
struct Permit<'a>(&'a Mutex<HashSet<i64>>, i64);
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        if let Ok(mut set) = self.0.lock() {
            set.remove(&self.1);
        }
    }
}
pub struct Draft {
    pub summary: Option<String>,
    pub title: String,
    pub body: String,
    pub source: String,
}
mod actions;
mod file_draft;
pub(super) mod history;
pub(super) mod overview;
mod selection;
use crate::context::{instruction, Budget};
struct Snapshot<'a> {
    recalled: Vec<&'a Memory>,
    learning: bool,
    memory_version: i64,
    input: Input,
    text: &'a str,
    scope: Option<i64>,
    tasks: Vec<&'a Task>,
    context: Value,
    clarify: Option<String>,
}
fn short(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn matches_any(s: &str, words: &[&str]) -> bool {
    words.iter().any(|word| s.contains(word))
}
fn capture<'a>(w: &'a Workspace, input: Input) -> Result<Snapshot<'a>> {
    let (text, scope, mode) = match input {
        Input::Chat(id) => {
            let m = w
                .messages
                .last()
                .filter(|m| m.id == id && m.role == "user")
                .ok_or(Error::Conflict)?;
            (m.body.as_str(), m.task, "chat")
        }
        Input::Comment { task, id } => {
            let c = w
                .comments
                .iter()
                .rev()
                .find(|c| c.task == task)
                .filter(|c| c.role == "user" && c.id == id)
                .ok_or(Error::Conflict)?;
            (c.body.as_str(), Some(task), "comment")
        }
    };
    let request = instruction(text);
    let selected = selection::resolve(w, &request, scope);
    let scope = selected.scope;
    let query = norm(&request);
    let grams: HashSet<_> = query.chars().zip(query.chars().skip(1)).collect();
    let last = if mode == "chat" {
        history::latest_task(w)
    } else {
        scope
    };
    // Keep the raw history local. Only matching summaries enter the candidate window.
    let mut evidence = std::collections::HashMap::<i64, usize>::new();
    let mut rank = |id: i64, body: &str| {
        let text = norm(&instruction(body));
        let score = text
            .chars()
            .zip(text.chars().skip(1))
            .filter(|x| grams.contains(x))
            .collect::<HashSet<_>>()
            .len();
        let best = evidence.entry(id).or_default();
        *best = (*best).max(score);
    };
    if scope.is_none() {
        let queued = w.jobs.iter().map(|j| j.input).collect::<HashSet<_>>();
        for c in w
            .comments
            .iter()
            .filter(|c| c.role == "user" && !c.undone && !queued.contains(&c.id))
        {
            rank(c.task, &c.body)
        }
        for m in w
            .messages
            .iter()
            .filter(|m| m.role == "user" && !m.undone && !w.retired.contains(&m.id))
        {
            if let Some(id) = m.task {
                rank(id, &m.body)
            }
        }
        for d in &w.docs {
            if let Some(id) = d.task {
                rank(id, &d.title)
            }
        }
        for t in &w.tasks {
            rank(t.id, &t.description)
        }
    }
    let mut tasks = w
        .tasks
        .iter()
        .filter(|t| !t.archived && scope.is_none_or(|id| id == t.id))
        .collect::<Vec<_>>();
    if scope.is_some() && tasks.is_empty() {
        return Err(Error::Conflict);
    }
    tasks.sort_by_cached_key(|t| {
        let name = norm(&t.title);
        let score = name
            .chars()
            .zip(name.chars().skip(1))
            .filter(|pair| grams.contains(pair))
            .count();
        std::cmp::Reverse((
            !name.is_empty() && query.contains(&name),
            score * 3 + evidence.get(&t.id).copied().unwrap_or_default(),
            last == Some(t.id),
            t.status != "done",
            t.pinned,
        ))
    });
    tasks.truncate(12);
    // Candidate cards are identifiers, not permission to read a different
    // task's comments. Scoped reads below use a fresh, revision-checked view.
    let items = tasks
        .iter()
        .map(|t| {
            json!({
                "space":t.space,"parent":t.parent,"id":t.id,"revision":t.revision,"title":t.title,
                "status":t.status,"archived":t.archived
            })
        })
        .collect::<Vec<_>>();
    let current = selection::input(w, text, scope);
    let context = json!({
        "mode":mode, "scope":scope, "input":current, "tasks":items,
        "chat":[]
    });
    let mut context = context;
    if let Some(previous) = selected.previous {
        context["clarifiedRequest"] = json!(previous);
    }
    if current != text {
        context["contextTrimmed"] = json!(true);
    }
    if mode == "chat" && scope.is_none() {
        context["spaces"] = json!(w.spaces.iter().take(24).collect::<Vec<_>>());
    }
    Ok(Snapshot {
        recalled: vec![],
        learning: w.learning,
        memory_version: w.memory_version,
        input,
        text,
        scope,
        tasks,
        context,
        clarify: selected.clarify,
    })
}

impl Store {
    #[cfg(test)]
    pub fn run(
        &self,
        input: Input,
        infer: impl FnOnce(&Value) -> std::result::Result<String, String>,
    ) -> std::result::Result<(), String> {
        self.process(input, "fixture", |ctx| infer(ctx).map(|s| (s, None)))
    }
    #[cfg(test)]
    pub fn process(
        &self,
        input: Input,
        source: &str,
        infer: impl FnOnce(&Value) -> std::result::Result<(String, Option<Draft>), String>,
    ) -> std::result::Result<(), String> {
        self.execute(input, source, Budget::window(None), |ctx, _| infer(ctx))
    }
    pub(crate) fn task_detail(
        &self,
        id: i64,
        revision: i64,
        input: Input,
        query: &str,
        room: Budget,
    ) -> Result<Value> {
        jobs::detail(
            &*self.lock()?,
            id,
            Some(revision),
            input.comment_id(),
            query,
            room,
        )
    }
    pub(crate) fn worker_context(
        &self,
        ctx: &mut Value,
        id: i64,
        revision: i64,
        input: Input,
        budget: Budget,
    ) -> Result<()> {
        jobs::hydrate(
            &*self.lock()?,
            ctx,
            id,
            Some(revision),
            input.comment_id(),
            budget,
        )
    }
    pub fn execute(
        &self,
        input: Input,
        source: &str,
        budget: Budget,
        infer: impl FnOnce(&Value, Lease) -> std::result::Result<(String, Option<Draft>), String>,
    ) -> std::result::Result<(), String> {
        let lane = match input {
            Input::Chat(_) => 0,
            Input::Comment { task, .. } => task,
        };
        if !self.1.lock().map_err(|_| "暂时无法处理")?.insert(lane) {
            return Err("上一条还在处理，已保存这次输入，请稍后重试。".into());
        }
        let _permit = Permit(&self.1, lane);
        let lease = self.claim(input, source).map_err(|e| e.to_string())?;
        let result = (|| {
            let w = self.read().map_err(|e| e.to_string())?;
            let mut snapshot = capture(&w, input).map_err(|e| e.to_string())?;
            {
                let db = self.lock().map_err(|e| e.to_string())?;
                snapshot.recalled =
                    memory::recall(&db, &w, &instruction(snapshot.text), snapshot.scope)
                        .map_err(|e| e.to_string())?;
                memory::attach(
                    &mut snapshot.context,
                    &snapshot.recalled,
                    w.learning && matches!(input, Input::Chat(_)),
                );
            }
            snapshot.context["learning"] = json!(w.learning && matches!(input, Input::Chat(_)));
            // Relative dates belong to the message, including after a midnight retry.
            let (table, id) = match input {
                Input::Chat(id) => ("messages", id),
                Input::Comment { id, .. } => ("comments", id),
            };
            snapshot.context["localTime"] = json!(self
                .lock()
                .map_err(|e| e.to_string())?
                .query_row(
                    &format!(
                        "SELECT datetime(created,'unixepoch','localtime') FROM {table} WHERE id=?"
                    ),
                    [id],
                    |r| r.get::<_, String>(0)
                )
                .map_err(|_| "本机时间不可用")?);
            {
                let today = &snapshot.context["localTime"].as_str().unwrap_or_default()[..10];
                let agenda = w
                    .dates
                    .iter()
                    .filter(|d| {
                        !d.acknowledged
                            && d.day.as_str() >= today
                            && snapshot.scope.is_none_or(|task| d.task == Some(task))
                    })
                    .take(12)
                    .collect::<Vec<_>>();
                snapshot.context["upcoming"] = json!(agenda);
                if snapshot.scope.is_none() {
                    snapshot.context["counts"] = json!({"mine":w.tasks.iter().filter(|t|!t.archived&&t.status=="mine").count(),"active":w.tasks.iter().filter(|t|!t.archived&&t.status=="active").count()});
                }
            }
            let mut room = crate::harness::Request::history_room(&snapshot.context, budget);
            if let Some(id) = snapshot.scope {
                let task_room = if matches!(input, Input::Chat(_)) {
                    room.portion(1, 2)
                } else {
                    room
                };
                let record = self
                    .task_detail(
                        id,
                        snapshot.tasks[0].revision,
                        input,
                        snapshot.text,
                        task_room,
                    )
                    .map_err(|e| e.to_string())?;
                if record["contextTrimmed"] == true {
                    snapshot.context["contextTrimmed"] = json!(true);
                }
                room = room.minus(&record.to_string());
                snapshot.context["tasks"] = json!([record]);
            }
            if matches!(input, Input::Chat(_)) {
                history::attach(&mut snapshot.context, &w, room);
            }
            let start = std::time::Instant::now();
            let (output, draft, source) = if let Some(reply) = &snapshot.clarify {
                (json!({"action":"clarify","task":0,"reply":reply,"title":"","description":"","memory":""}).to_string(),None,selection::SOURCE)
            } else if let Some(summary) = crate::harness::overview(&snapshot.context) {
                (summary, None, "本机事项统计")
            } else {
                self.checkpoint(lease, "判断输入")
                    .map_err(|e| e.to_string())?;
                let (text, draft) = infer(&snapshot.context, lease)?;
                (text, draft, source)
            };
            let plan: Decision = serde_json::from_str(&output)
                .map_err(|_| "模型未按约定返回，已保留原文，未执行任何修改。")?;
            self.commit_plan(
                lease,
                snapshot,
                plan,
                source,
                draft,
                start.elapsed().as_millis() as i64,
            )
            .map_err(|e| e.to_string())
        })();
        if let Err(reason) = &result {
            let _ = self.fail_run(lease, reason);
        }
        result
    }

    fn commit_plan(
        &self,
        lease: Lease,
        s: Snapshot<'_>,
        mut p: Decision,
        source: &str,
        draft: Option<Draft>,
        elapsed: i64,
    ) -> Result<()> {
        let mut db = self.lock()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        runs::finish(&tx, lease)?;
        if tx.query_row("SELECT version FROM memory_clock WHERE id=1", [], |r| {
            r.get::<_, i64>(0)
        })? != s.memory_version
        {
            return Err(Error::Conflict);
        }
        let (message, comment) = match s.input {
            Input::Chat(id) => {
                if !tx.query_row("SELECT max(id)=? FROM messages", [id], |r| {
                    r.get::<_, bool>(0)
                })? {
                    return Err(Error::Conflict);
                }
                (Some(id), None)
            }
            Input::Comment { task, id } => {
                if !tx.query_row("SELECT max(id)=?1 AND NOT EXISTS(SELECT 1 FROM receipts WHERE comment=?1) FROM comments WHERE task=?2",
                    params![id,task],|r|r.get::<_,bool>(0))?{return Err(Error::Conflict)}
                (None, Some(id))
            }
        };
        if let Some(task) = s.scope {
            let version = s.tasks[0].revision;
            if !tx.query_row(
                "SELECT revision=? FROM tasks WHERE id=?",
                params![version, task],
                |r| r.get::<_, bool>(0),
            )? {
                return Err(Error::Conflict);
            }
        }
        let request = instruction(s.text);
        let quoted = request != s.text;
        let raw = request.to_lowercase();
        let quote_only_action = quoted
            && matches!(p.action.as_str(), "create" | "update" | "schedule")
            && !matches_any(
                &raw,
                &[
                    "建",
                    "安排",
                    "提醒",
                    "跟进",
                    "日程",
                    "更新",
                    "补充",
                    "加入",
                    "添加",
                    "记录到",
                    "改为",
                    "改到",
                    "完成",
                    "勾选",
                    "create ",
                    "add ",
                    "update ",
                    "schedule ",
                    "remind ",
                    "follow up",
                    "mark ",
                ],
            );
        let tentative = quote_only_action
            || raw.trim().is_empty()
            || hesitant(&raw)
            || s.context["clarifiedRequest"].as_str().is_some_and(hesitant);
        let mut linked = s.scope;
        let mut reply = p.reply.trim().to_owned();
        let mut change = None;
        let mut trace = source.to_string();
        let mut document = None;
        let overview = p.action == "overview" && message.is_some() && s.scope.is_none();
        let mut summary = None;
        match p.action.as_str() {
            "overview" if overview => {
                let snapshot = overview::rank(&tx)?.snapshot;
                reply = snapshot.reply();
                // This read-only receipt has no undo payload. Keep its snapshot
                // separate from message text and out of future model prompts.
                summary = Some(json!({"overview":snapshot}).to_string());
            }

            "prepare_file" if !tentative && s.scope.is_some() && file_draft::requested(&raw) => {
                document = Some(file_draft::prepare(&tx, &s, &p)?);
                reply = "已存为事项资料。还没有写入文件夹。".into();
            }
            "prepare_file" => {
                reply = "请在对应事项中说明要保存的文件和内容。".into();
            }
            "delegate" if !tentative => {
                // A writing request alone does not authorize changes to the work plan.
                if !matches_any(
                    &raw,
                    &[
                        "下一步",
                        "清单",
                        "规划",
                        "计划",
                        "拆解",
                        "步骤",
                        "plan",
                        "next step",
                        "checklist",
                    ],
                ) {
                    p.next.clear();
                    p.steps.clear();
                }
                if p.task > 0 {
                    linked = Some(actions::target(&s, p.task)?.id)
                }
                if linked.is_none() {
                    let title = validate(&p.title, 180)?;
                    if !actions::duplicates(&tx, title)?.is_empty() {
                        return Err(Error::Duplicate);
                    }
                    if !p.description.is_empty() {
                        validate(&p.description, 8000)?;
                    }
                    linked = Some(actions::create(&tx, &s, &p, title, message)?);
                }
                let draft = draft.ok_or(Error::Invalid)?;
                let title = validate(&draft.title, 180)?;
                let body = validate(&draft.body, 64000)?;
                tx.execute(
                    "INSERT INTO docs(title,body,kind,task) VALUES(?,?,'文档',?)",
                    params![title, body, linked],
                )?;
                document = Some(tx.last_insert_rowid());
                let task = linked.ok_or(Error::Invalid)?;
                if !p.complete.is_empty() || p.status == "done" {
                    return Err(Error::Invalid);
                }
                let existing = s.tasks.iter().find(|t| t.id == task).copied();
                let (props, steps) = actions::fields(existing, &p)?;
                let rev = existing.map_or(1, |t| t.revision);
                changed(tx.execute("UPDATE tasks SET properties=?,checklist=?,revision=revision+1,updated=unixepoch() WHERE id=? AND revision=? AND archived=0 AND status!='done'",params![encode(Some(props))?,encode(Some(steps))?,task,rev])?)?;
                history(&tx, task)?;
                trace.push_str(&format!(" → {}", draft.source));

                reply = draft
                    .summary
                    .filter(|text| {
                        !actions::unverified(text) && text != body && text.chars().count() <= 400
                    })
                    .unwrap_or_else(|| format!("已将《{title}》存入事项资料。"));
            }

            "none" | "clarify" => {
                if source != selection::SOURCE && actions::unverified(&reply) {
                    reply = "没有可核对的执行记录，本次仅保存了原文。".into();
                } else if p.action == "none" && !p.report.trim().is_empty() {
                    // Only the input's own scope may receive an attachment. The
                    // model cannot pick a task, filename or destination here.
                    let title = validate(&p.title, 180).unwrap_or("Markdown");
                    let body = validate(&p.report, 64000)?;
                    tx.execute(
                        "INSERT INTO docs(title,body,kind,task) VALUES(?,?,'文档',?)",
                        params![title, body, linked],
                    )?;
                    document = Some(tx.last_insert_rowid());
                    if reply.is_empty() || reply == body {
                        reply = format!("《{title}》");
                    }
                }
            }
            "schedule" if !tentative => {
                if let Some(id) = s.scope {
                    actions::target(&s, id)?;
                }
                if p.task != 0 {
                    let t = actions::target(&s, p.task)?;
                    if !actions::current(&tx, t)? {
                        return Err(Error::Conflict);
                    }
                    linked = Some(t.id);
                }
                reply = String::new();
            }
            "create" | "update" | "schedule" | "delegate" if tentative => {
                reply = "这次先保留原文，未修改事项。".into()
            }
            "create" if s.scope.is_some() && (s.scope != Some(p.parent) || comment.is_some()) => {
                reply = "已保留输入。本次没有另建事项。".into()
            }
            "create" => {
                let title = validate(&p.title, 180)?;
                if !p.description.is_empty() {
                    validate(&p.description, 8000)?;
                }
                let duplicates = actions::duplicates(&tx, title)?;
                if duplicates.is_empty() {
                    let task = actions::create(&tx, &s, &p, title, message)?;
                    history(&tx, task)?;
                    linked = Some(task);
                    change = Some((task, 1, None));
                    reply = format!("已新建「{title}」。");
                } else {
                    if duplicates.len() == 1 {
                        linked = Some(duplicates[0]);
                    }
                    reply = "已有相似事项，未重复创建。要补充到哪一项？".into();
                }
            }
            "update" => {
                if let Some(t) = s
                    .tasks
                    .iter()
                    .find(|t| t.id == p.task && !t.archived && t.status != "done")
                {
                    linked = Some(t.id);
                    if actions::update(&tx, t, &p, &raw)? {
                        history(&tx, t.id)?;
                        change = Some((t.id, t.revision + 1, Some(&t.description)));
                        reply = format!("已更新「{}」", t.title);
                        if !p.description.is_empty() && p.description.chars().count() <= 120 {
                            reply.push_str(&format!("\n{}", p.description))
                        }
                    } else {
                        reply = "事项内容没有变化。".into()
                    }
                } else {
                    reply = "没有找到可更新的对应事项，请确认具体是哪一项。".into()
                }
            }
            _ => return Err(Error::Invalid),
        }
        let mut date_id = None;
        // A dated task may carry its own calendar time without a separate reminder verb.
        let timed_task = if p.action == "create" && change.is_some() {
            actions::task_time(&tx, &raw, &s.context["localTime"])?
        } else {
            None
        };
        if let Some((day, time)) = &timed_task {
            if (!p.day.is_empty() && p.day != *day) || (!p.time.is_empty() && p.time != *time) {
                return Err(Error::Schedule);
            }
            p.day.clone_from(day);
            p.time.clone_from(time);
            if p.kind.is_empty() {
                p.kind = "日程".into();
            }
        }
        if (p.action == "schedule" && !tentative
            || change.is_some()
            || (p.action == "delegate" && document.is_some()))
            && (!p.day.is_empty() || !p.time.is_empty() || p.action == "schedule")
        {
            if p.status == "done"
                || (timed_task.is_none()
                    && !matches_any(
                        &raw,
                        &[
                            "安排",
                            "提醒",
                            "跟进",
                            "日程",
                            "截止",
                            "到期",
                            "定时",
                            "排期",
                            "remind",
                            "schedule",
                            "follow up",
                            "follow-up",
                            "deadline",
                            "due ",
                            "calendar",
                        ],
                    ))
            {
                return Err(Error::Schedule);
            }
            let (date, notice) = actions::schedule(&tx, &p, linked)?;
            date_id = date;
            if !reply.is_empty() {
                reply.push('\n')
            }
            reply.push_str(&notice);
        }
        if change.is_some() {
            if !p.next.is_empty() {
                reply.push_str(&format!("\n下一步 · {}", p.next))
            }
            if !p.status.is_empty() {
                reply.push_str(&format!("\n状态 · {}", actions::status_name(&p.status)?))
            }
        }
        let learn =
            s.learning && !overview && !matches!(p.action.as_str(), "clarify" | "prepare_file");
        if message.is_some() && learn {
            memory::reject_pending(&tx, &raw)?;
        }
        if let Some(id) = message.filter(|_| learn && !tentative) {
            if quoted && memory::terms(&raw).is_disjoint(&memory::terms(&p.memory)) {
                p.memory.clear();
            }
            let suggestion = memory::Suggestion {
                basis: &p.memory_basis,
                body: &p.memory,
                category: &p.memory_category,
                target: p.memory_target,
            };
            if let Some(notice) = suggestion.apply(&tx, id, &raw, &s.recalled)? {
                reply.push_str(&notice);
            }
        }
        let (version, before, outcome) = match change {
            Some((_, v, Some(old))) => (v, Some(old), "更新事项"),
            Some((_, v, None)) => (v, None, "新建事项"),
            None if date_id.is_some() && document.is_none() => (0, None, "安排日程"),
            None if overview => (0, None, "待办概览"),
            None if document.is_some() && linked.is_none() => (0, None, "生成对话资料"),
            None if document.is_some() => (0, None, "生成事项资料"),
            None if reply.is_empty() => (0, None, "仅记录"),
            None => (0, None, "回复，未修改事项"),
        };
        tx.execute("INSERT INTO receipts(message,comment,task,revision,previous,source,elapsed,outcome,document,prior_fields) VALUES(?,?,?,?,?,?,?,?,?,?)",
         params![message,comment,linked,version,before,trace,elapsed,outcome,document,summary])?;
        let receipt = tx.last_insert_rowid();
        if date_id.is_some() || before.is_some() {
            let prior = linked
                .and_then(|id| s.tasks.iter().find(|t| t.id == id))
                .filter(|_| before.is_some())
                .map(|t| {
                    json!({"status":t.status,"properties":t.properties,"checklist":t.checklist})
                        .to_string()
                });
            tx.execute(
                "UPDATE receipts SET date_id=?,prior_fields=? WHERE id=?",
                params![date_id, prior, receipt],
            )?;
        }
        if message.is_some() {
            tx.execute(
                "INSERT INTO messages(role,body,task,receipt) VALUES('assistant',?,?,?)",
                params![validate(&reply, 64000)?, linked, receipt],
            )?;
        } else if !reply.is_empty() {
            tx.execute(
                "INSERT INTO comments(role,task,body,receipt) VALUES('assistant',?,?,?)",
                params![linked, validate(&reply, 8000)?, receipt],
            )?;
        }
        if document.is_some() && message.is_some() && linked.is_some() {
            tx.execute(
                "INSERT INTO comments(role,task,body,receipt) VALUES('assistant',?,?,?)",
                params![linked, short(&reply, 8000), receipt],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

pub(super) fn undo(tx: &Connection, id: i64) -> Result<i64> {
    let (date,stale,prior,version):(Option<i64>,bool,Option<String>,i64)=tx.query_row("SELECT date_id,date_stale,prior_fields,revision FROM receipts WHERE id=? AND undone=0 AND document IS NULL",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional()?.ok_or(Error::Conflict)?;
    if stale {
        return Err(Error::Conflict);
    }
    if let Some(date) = date {
        changed(tx.execute("DELETE FROM dates WHERE id=? AND acknowledged=0", [date])?)?;
        if version == 0 {
            tx.execute("UPDATE receipts SET undone=1 WHERE id=?", [id])?;
            return Ok(date);
        }
    }
    let (task, revision, previous) = tx
        .query_row(
            "SELECT task,revision,previous FROM receipts WHERE id=? AND undone=0 AND revision>0",
            [id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()?
        .ok_or(Error::Conflict)?;
    if let Some(ref fields) = prior {
        changed(tx.execute("UPDATE tasks SET status=json_extract(?1,'$.status'),properties=json_extract(?1,'$.properties'),checklist=json_extract(?1,'$.checklist') WHERE id=?2 AND revision=?3",params![fields,task,revision])?)?;
    }
    if let Some(old) = previous {
        changed(tx.execute("UPDATE tasks SET description=?,revision=revision+1,updated=unixepoch() WHERE id=? AND revision=?",params![old,task,revision])?)?;
    } else {
        // Keep a tombstone so a stale id can never refer to a different task.
        changed(tx.execute("UPDATE tasks SET archived=1,source=NULL,revision=revision+1,updated=unixepoch() WHERE id=?1 AND revision=?2 AND NOT EXISTS(SELECT 1 FROM tasks WHERE parent=?1) AND NOT EXISTS(SELECT 1 FROM dates WHERE task=?1) AND NOT EXISTS(SELECT 1 FROM docs WHERE task=?1) AND NOT EXISTS(SELECT 1 FROM messages WHERE task=?1 AND role='user')",params![task,revision])?)?;
    }
    history(tx, task)?;
    tx.execute("UPDATE receipts SET undone=1 WHERE id=?", [id])?;
    Ok(task)
}

#[cfg(test)]
mod scenarios;
