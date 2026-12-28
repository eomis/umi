//! Ephemeral, read-only Pi tools for interactive chat. No reusable grant and
//! no shell. Only the host resolves paths, reads handles and bounds results.
use super::{
    local,
    project::{allowed, entries, readable, snippet},
};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};
use tauri::Manager;

pub(crate) const MAX_STEPS: usize = 8;
pub(crate) const NAMES: [&str; 4] = ["list_directory", "search_files", "search_text", "read_file"];

#[derive(Default)]
pub(crate) struct Folders {
    pub home: Option<PathBuf>,
    desktop: Option<PathBuf>,
    downloads: Option<PathBuf>,
    documents: Option<PathBuf>,
}

impl Folders {
    pub fn from_app(app: &tauri::AppHandle) -> Self {
        let p = app.path();
        Self {
            home: p.home_dir().ok(),
            desktop: p.desktop_dir().ok(),
            downloads: p.download_dir().ok(),
            documents: p.document_dir().ok(),
        }
    }
    #[cfg(test)]
    pub fn fixture() -> (Self, tempfile::TempDir) {
        let dir = super::tests::temp();
        (
            Self {
                home: Some(dir.path().into()),
                ..Default::default()
            },
            dir,
        )
    }
    fn resolve(&self, path: &str) -> Option<PathBuf> {
        if path.len() > 2048 || path.starts_with("//") || path.starts_with("\\\\") {
            return None;
        }
        let (key, rest) = path.split_once(['/', '\\']).unwrap_or((path, ""));
        let root = match key {
            "~" | "" if !path.starts_with('/') => self.home.as_ref(),
            "desktop" => self.desktop.as_ref(),
            "downloads" => self.downloads.as_ref(),
            "documents" => self.documents.as_ref(),
            _ => None,
        };
        let target = if let Some(root) = root {
            if Path::new(rest).is_absolute() || rest.starts_with(['/', '\\']) {
                return None;
            }
            root.join(rest)
        } else {
            PathBuf::from(path)
        };
        if !target.is_absolute() || target.file_name().is_none() {
            return None;
        }
        #[cfg(unix)]
        if [
            "/dev",
            "/proc",
            "/sys",
            "/etc",
            "/private/etc",
            "/System",
            "/var/run",
            "/private/var/run",
        ]
        .iter()
        .any(|p| target.starts_with(p))
        {
            return None;
        }
        // A test model can only see its temporary home, even via absolute paths.
        #[cfg(test)]
        let checked = target.strip_prefix(self.home.as_ref()?).ok()?;
        #[cfg(not(test))]
        let checked = &target;
        for part in checked.components() {
            match part {
                Component::ParentDir | Component::CurDir => return None,
                Component::Normal(n) if !visible(n.to_str()?) => return None,
                _ => (),
            }
        }
        Some(target)
    }

    fn perform(&self, op: &str, base: &str, query: &str, offset: usize) -> Option<Value> {
        let root = self.resolve(base)?;
        match op {
            "read_file" => {
                let name = root.file_name()?.to_str()?;
                let grants = readable(root.parent()?).ok()?;
                let (body, more) = local::page(&grants, name, offset).ok()?;
                let text: String = body.chars().take(3000).collect();
                let next = (more || text.len() < body.len()).then(|| offset + text.chars().count());
                Some(json!({"text":text,"nextOffset":next}))
            }
            "list_directory" => {
                let rows = entries(&root, 4096).ok()?;
                let mut page = vec![];
                let mut size = 0;
                let mut more = false;
                for (name, dir) in rows.into_iter().filter(|(n, _)| visible(n)).skip(offset) {
                    if page.len() >= 60 || size > 3000 {
                        more = true;
                        break;
                    }
                    size += name.len();
                    page.push(if dir { format!("{name}/") } else { name })
                }
                Some(json!({"entries":page,"nextOffset":more.then_some(offset+page.len())}))
            }
            "search_files" | "search_text" if !query.trim().is_empty() && query.len() <= 200 => {
                search(&root, query, op == "search_text")
            }
            _ => None,
        }
    }

    pub fn execute(&self, plan: &Value) -> Value {
        let op = plan["action"].as_str().unwrap_or_default();
        let base = plan["path"].as_str().unwrap_or("~");
        let query = plan["query"].as_str().unwrap_or_default();
        let offset = plan["offset"].as_u64().unwrap_or_default() as usize;
        let value = self.perform(op, base, query, offset).unwrap_or_else(|| {
            json!({"error":"Unavailable, restricted or not UTF-8. Try another path or explain the limitation."})
        });
        let mut out = json!({
            "tool":op, "path":snippet(base,400), "query":snippet(query,150),
            "offset":offset, "result":value
        });
        if out.to_string().len() > 12000 {
            out["result"] = json!({"excerpt":snippet(&value.to_string(),1800),"partial":true});
        }
        out
    }
}

fn visible(name: &str) -> bool {
    let s = name.to_ascii_lowercase();
    allowed(name)
        && !matches!(
            s.as_str(),
            "library"
                | "appdata"
                | "keychains"
                | "windows"
                | "programdata"
                | "cookies"
                | "login data"
                | "auth.json"
                | "keyrings"
                | "wallet.dat"
                | "shadow"
                | "passwd"
        )
        && !s.ends_with(".sqlite")
        && !s.ends_with(".sqlite3")
        && !s.ends_with(".db")
        && !s.contains("api_key")
}

// Bounded breadth-first search. Never follow links or load arbitrary files into memory.
fn search(root: &Path, query: &str, content: bool) -> Option<Value> {
    let mut queue = VecDeque::from([(root.to_owned(), 0)]);
    let mut found = vec![];
    let mut checked = 0;
    let start = Instant::now();
    let needle = query.to_lowercase();
    let mut partial = false;
    let mut bytes = 0;
    'directories: while let Some((dir, depth)) = queue.pop_front() {
        let Ok(rows) = entries(&dir, 512) else {
            if depth == 0 {
                return None;
            }
            partial = true;
            continue;
        };
        let grants = readable(&dir).ok()?;
        for (name, folder) in rows {
            if start.elapsed() > Duration::from_millis(1500)
                || checked >= if content { 350 } else { 4000 }
                || found.len() >= 32
                || bytes >= 3000
            {
                partial = true;
                break 'directories;
            }
            checked += 1;
            if !visible(&name) {
                continue;
            }
            let path = dir.join(&name);
            if folder {
                if depth < 5 && queue.len() < 300 {
                    queue.push_back((path.clone(), depth + 1))
                } else {
                    partial = true
                }
            }
            let rel = path.strip_prefix(root).ok()?.to_str()?;
            let hit = if content {
                if folder {
                    continue;
                }
                let Ok((text, more)) = local::page(&grants, &name, 0) else {
                    continue;
                };
                partial |= more;
                let Some((i, line)) = text
                    .lines()
                    .enumerate()
                    .find(|(_, s)| s.to_lowercase().contains(&needle))
                else {
                    continue;
                };
                format!("{}:{} {}", rel, i + 1, snippet(line, 156))
            } else {
                if !name.to_lowercase().contains(&needle) {
                    continue;
                }
                if folder {
                    format!("{rel}/")
                } else {
                    rel.to_owned()
                }
            };
            bytes += hit.len();
            found.push(hit)
        }
    }
    Some(json!({"matches":found,"partial":partial}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_search_read_and_denials() {
        let dir = crate::tools::tests::temp();
        let root = dir.path();
        let folders = Folders {
            home: Some(root.into()),
            ..Default::default()
        };
        std::fs::create_dir(root.join("notes")).unwrap();
        std::fs::write(root.join("notes/day.txt"), "needle 正文").unwrap();
        std::fs::write(root.join(".env"), "needle").unwrap();
        std::fs::write(root.join("private.key"), "needle").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("notes"), root.join("alias")).unwrap();
        for op in ["search_files", "search_text"] {
            let result = folders
                .perform(
                    op,
                    "~",
                    if op == "search_text" { "needle" } else { "day" },
                    0,
                )
                .unwrap();
            assert_eq!(result["matches"].as_array().unwrap().len(), 1);
            assert!(result.to_string().contains("day.txt"))
        }
        for name in [
            "~/.env",
            "~/alias/day.txt",
            "~/private.key",
            "~/../day.txt",
            "//server/items",
        ] {
            assert!(folders.perform("read_file", name, "", 0).is_none())
        }
        assert_eq!(
            folders
                .perform("read_file", "~/notes/day.txt", "", 7)
                .unwrap()["text"],
            "正文"
        );
    }
}
