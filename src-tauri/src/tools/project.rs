//! Local text references and the native folder picker.
use super::{local, Grants};
use std::path::Path;

const MARKERS: &[&str] = &[
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "go.mod",
    "pom.xml",
    "pubspec.yaml",
    "Package.swift",
    "requirements.txt",
    "build.gradle",
    "CMakeLists.txt",
];
const READMES: &[&str] = &["README.md", "README.txt", "README", "README.rst"];
const SKIP: &[&str] = &[
    "node_modules",
    "vendor",
    "target",
    "dist",
    "build",
    "coverage",
    "Library",
    "AppData",
];

#[tauri::command]
pub fn choose_project(window: tauri::WebviewWindow) -> Result<Option<String>, ()> {
    crate::desktop::choose_tool_folder(window)?
        .map(|s| describe(Path::new(&s)).map(|excerpt| format!("{s}\n{excerpt}")))
        .transpose()
}

pub(super) fn readable(path: &Path) -> Result<Grants, ()> {
    Ok(Grants {
        root: path.to_str().ok_or(())?.into(),
        read: true,
        anchor: Some(local::read_anchor(path).map_err(|_| ())?),
        ..Default::default()
    })
}
pub(super) fn allowed(name: &str) -> bool {
    let s = name.to_lowercase();
    !s.starts_with('.')
        && !s.contains(['\n', '\r', '\0', ':'])
        && ![
            "id_rsa",
            "id_ed25519",
            "credentials",
            "password",
            "secret",
            "token.json",
            "keychain",
            "private_key",
        ]
        .iter()
        .any(|n| s.contains(n))
        && !["pem", "key", "p12", "pfx", "kdbx", "der", "jks", "env"]
            .contains(&s.rsplit('.').next().unwrap_or_default())
}
pub(super) fn entries(root: &Path, cap: usize) -> Result<Vec<(String, bool)>, ()> {
    let anchor = local::read_anchor(root).map_err(|_| ())?;
    let mut rows = std::fs::read_dir(root)
        .map_err(|_| ())?
        .take(cap)
        .flatten()
        .filter_map(|entry| {
            let t = entry.file_type().ok()?;
            let name = entry.file_name().into_string().ok()?;
            (allowed(&name) && !SKIP.contains(&name.as_str()) && (t.is_file() || t.is_dir()))
                .then_some((name, t.is_dir()))
        })
        .collect::<Vec<_>>();
    if local::read_anchor(root).map_err(|_| ())? != anchor {
        return Err(());
    }
    rows.sort_unstable();
    Ok(rows)
}
pub(super) fn snippet(text: &str, n: usize) -> String {
    let mut result: String = text.trim().chars().take(n).collect();
    if result.len() < text.trim().len() {
        result.push('…');
    }
    result
}
fn describe(path: &Path) -> Result<String, ()> {
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    {
        return Err(());
    }
    let name = path.file_name().and_then(|v| v.to_str()).ok_or(())?;
    if !allowed(name) {
        return Err(());
    }
    if let Ok(grants) = readable(path) {
        let rows = entries(path, 300)?;
        let mut parts = vec![name.to_string()];
        for file in READMES.iter().chain(MARKERS) {
            if let Ok(body) = local::preview(&grants, file) {
                if !body.trim().is_empty() {
                    parts.push(format!(
                        "{file}\n{}",
                        snippet(&body, if parts.len() == 1 { 1700 } else { 900 })
                    ));
                }
                if parts.len() == 3 {
                    break;
                }
            }
        }
        let listing = rows
            .into_iter()
            .take(48)
            .map(|(name, dir)| if dir { format!("{name}/") } else { name })
            .collect::<Vec<_>>()
            .join("  ");
        if !listing.is_empty() {
            parts.push(snippet(&listing, 1150))
        }
        if parts.len() == 1 {
            return Err(());
        }
        return Ok(parts.join("\n\n"));
    }
    let grants = readable(path.parent().ok_or(())?)?;
    let body = local::preview(&grants, name).map_err(|_| ())?;
    if body.trim().is_empty() {
        return Err(());
    }
    Ok(format!("{name}\n{}", snippet(&body, 3300)))
}

#[test]
fn project_preview_is_bounded_and_only_reads_selected_root_files() {
    let dir = super::tests::temp();
    let path = dir.path();
    let snapshot = || describe(path);
    std::fs::write(path.join(".env"), "private").unwrap();
    std::fs::write(path.join("other.md"), "private").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(path.join("other.md"), path.join("README.md")).unwrap();
    let listing = snapshot().unwrap();
    assert!(
        listing.contains("other.md") && !listing.contains("private") && !listing.contains(".env")
    );
    assert!(describe(&path.join(".env")).is_err());
    assert!(describe(&path.join("other.md"))
        .unwrap()
        .ends_with("private"));
    assert!(describe(&path.join("../other.md")).is_err());
    let large = path.join("large.md");
    std::fs::write(&large, "米".repeat(4000)).unwrap();
    assert!(describe(&large).unwrap().ends_with("米…"));
    std::fs::write(&large, [0xff, 0xfe, 0x01]).unwrap();
    assert!(describe(&large).is_err());
    std::fs::write(path.join("README.txt"), "A".repeat(45000)).unwrap();
    std::fs::write(path.join("Cargo.toml"), "[package]").unwrap();
    let body = snapshot().unwrap();
    assert!(body.contains("README.txt") && body.contains("[package]"));
    assert!(!body.contains("private") && !body.contains('/') && body.len() < 2000);
}
