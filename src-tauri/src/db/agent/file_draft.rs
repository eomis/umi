//! An assistant can draft a task document, never grant access or create a file.
use super::*;

pub(super) fn requested(raw: &str) -> bool {
    let words = raw.split(|c: char| !c.is_alphabetic()).collect::<Vec<_>>();
    let any = |terms: &[&str]| terms.iter().any(|term| words.contains(term));
    !matches_any(raw, &["别保存", "别写", "别导出", "无需", "不必", "don’t"])
        && !any(&["never", "not", "without"])
        && (matches_any(
            raw,
            &[
                "保存",
                "导出",
                "新建",
                "创建",
                "生成",
                "写入",
                "写成",
                "存为",
                "另存",
                "整理成",
            ],
        ) || any(&["save", "export", "write", "create", "generate"]))
        && (matches_any(raw, &["文件", "文档", "目录", "磁盘"])
            || any(&["file", "markdown", "md", "txt", "csv", "json", "log"]))
}

pub(super) fn prepare(tx: &rusqlite::Transaction<'_>, s: &Snapshot, p: &Decision) -> Result<i64> {
    let id = s.scope.ok_or(Error::Invalid)?;
    let task = actions::target(s, id)?;
    if (p.task != 0 && p.task != id) || !crate::tools::valid_draft(&p.title, &p.description) {
        return Err(Error::Invalid);
    }
    changed(tx.execute("UPDATE tasks SET revision=revision+1,updated=unixepoch() WHERE id=? AND revision=? AND archived=0 AND status!='done'",params![id,task.revision])?)?;
    history(tx, id)?;
    tx.execute(
        "INSERT INTO docs(title,body,kind,task) VALUES(?,?,'文档',?)",
        params![p.title, p.description, id],
    )?;
    Ok(tx.last_insert_rowid())
}

#[test]
fn only_explicit_text_file_requests() {
    assert!(requested("请把这次讨论整理成一份 markdown 文档"));
    assert!(requested("please save notes.md"));
    assert!(!requested("exported files"));
    assert!(!requested("do not create a file"));
    assert!(!requested("别保存到文件"));
    assert!(!requested("保存设置"));
}
