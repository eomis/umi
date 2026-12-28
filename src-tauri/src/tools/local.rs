//! Validate names portably, then open by handle. Never give a path or user
//! argument to the subprocess. Created files must not exist, even as links.
use super::{Error, Grants, Result, LIMIT};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Component, Path},
    process::{Command, Stdio},
    time::Duration,
};

pub type Identity = (u64, u64);

fn safe_part(name: &str) -> bool {
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !name.is_empty()
        && name.len() <= 255
        && name.trim() == name
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " ._-()".contains(c))
}

pub fn root(value: &str) -> Result<Identity> {
    let path = Path::new(value);
    if !path.is_absolute()
        || value.len() > 1024
        || value.contains('\0')
        || path
            .components()
            .filter(|p| matches!(p, Component::Normal(_)))
            .count()
            < 2
        || path.components().any(|p| match p {
            Component::ParentDir | Component::CurDir => true,
            Component::Normal(s) => s.to_str().is_none_or(|s| !safe_part(s)),
            _ => false,
        })
    {
        return Err(Error::Folder);
    }
    platform::folder(path).map(|(_, id)| id)
}

fn text_path(path: &str) -> bool {
    matches!(
        path.rsplit_once('.').map(|(_, ext)| ext),
        Some("txt" | "md" | "csv" | "json" | "log")
    )
}

pub(crate) fn valid_draft(name: &str, body: &str) -> bool {
    name.chars().count() <= 180
        && safe_part(name)
        && text_path(name)
        && !body.trim().is_empty()
        && body.len() <= LIMIT
        && !body.contains('\0')
}

pub fn target(grants: &Grants, path: &str) -> Result<String> {
    if path.len() > 512
        || path.split('/').count() > 12
        || !path.split('/').all(safe_part)
        || !text_path(path)
    {
        return Err(Error::File);
    }
    if Some(root(&grants.root)?) != grants.anchor {
        return Err(Error::Folder);
    }
    Ok(Path::new(&grants.root).join(path).display().to_string())
}

// A chat read never creates a reusable task grant. Open the parent and leaf
// through the same no-follow platform handles as interactive task tools.
pub(super) fn read_anchor(path: &Path) -> Result<Identity> {
    if !path.is_absolute()
        || path
            .components()
            .any(|p| matches!(p, Component::ParentDir | Component::CurDir))
    {
        return Err(Error::Folder);
    }
    platform::folder(path).map(|(_, id)| id)
}
pub(super) fn preview(grants: &Grants, name: &str) -> Result<String> {
    page(grants, name, 0).map(|(body, more)| if more { format!("{body}…") } else { body })
}
pub(super) fn page(grants: &Grants, name: &str, offset: usize) -> Result<(String, bool)> {
    if !grants.read
        || name.starts_with('.')
        || name.contains(['/', '\\', ':', '\0'])
        || name.trim().is_empty()
    {
        return Err(Error::File);
    }
    let file = platform::open(grants, name, false)?;
    // Offset is measured in characters, independent of the transport encoding.
    // Keep both skipped bytes and output bounded and fail closed on binary data.
    if offset > 256 * 1024 {
        return Err(Error::Limit);
    }
    let mut bytes = Vec::new();
    let limit = (offset * 4 + 8192).max(8192);
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::File)?;
    let truncated = bytes.len() > limit;
    bytes.truncate(limit);
    let value = match std::str::from_utf8(&bytes) {
        Ok(s) => s,
        Err(e) if truncated && e.error_len().is_none() => {
            std::str::from_utf8(&bytes[..e.valid_up_to()]).map_err(|_| Error::File)?
        }
        Err(_) => return Err(Error::File),
    };
    if value.contains('\0') {
        return Err(Error::File);
    }
    let mut chars = value.chars().skip(offset);
    let part: String = chars.by_ref().take(8192).collect();
    super::text(&part)?;
    Ok((part, truncated || chars.next().is_some()))
}

pub fn read(grants: &Grants, path: &str) -> Result<String> {
    target(grants, path)?;
    let file = platform::open(grants, path, false)?;
    let mut bytes = Vec::new();
    file.take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::File)?;
    if bytes.len() > LIMIT {
        return Err(Error::Limit);
    }
    let value = String::from_utf8(bytes).map_err(|_| Error::File)?;
    super::text(&value)?;
    Ok(value)
}

pub fn create(grants: &Grants, path: &str, body: &str) -> Result<()> {
    target(grants, path)?;
    super::text(body)?;
    let mut file = platform::open(grants, path, true)?;
    file.write_all(body.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|_| Error::File)
}

#[cfg(unix)]
pub const COMMAND: &str = "/usr/bin/wc -l -w -c";
#[cfg(unix)]
mod platform {
    use super::*;
    use rustix::fs::{openat, Mode, OFlags, CWD};
    use std::os::unix::fs::MetadataExt;
    const DIRECTORY: OFlags = OFlags::RDONLY
        .union(OFlags::CLOEXEC)
        .union(OFlags::DIRECTORY)
        .union(OFlags::NOFOLLOW);

    pub fn folder(root: &Path) -> Result<(File, Identity)> {
        let mut dir = openat(CWD, "/", DIRECTORY, Mode::empty()).map_err(|_| Error::Folder)?;
        for component in root.components() {
            if let Component::Normal(name) = component {
                dir = openat(&dir, name, DIRECTORY, Mode::empty()).map_err(|_| Error::Folder)?;
            }
        }
        let file = File::from(dir);
        let meta = file.metadata().map_err(|_| Error::Folder)?;
        Ok((file, (meta.dev(), meta.ino())))
    }
    pub fn open(grants: &Grants, path: &str, create: bool) -> Result<File> {
        let (mut dir, id) = folder(Path::new(&grants.root))?;
        if Some(id) != grants.anchor {
            return Err(Error::Folder);
        }
        let mut parts = path.split('/');
        let name = parts.next_back().ok_or(Error::File)?;
        for part in parts {
            dir =
                File::from(openat(&dir, part, DIRECTORY, Mode::empty()).map_err(|_| Error::File)?);
            if dir.metadata().map_err(|_| Error::File)?.dev() != id.0 {
                return Err(Error::File);
            }
        }
        let flags = OFlags::NOFOLLOW
            | OFlags::CLOEXEC
            | OFlags::NONBLOCK
            | if create {
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL
            } else {
                OFlags::RDONLY
            };
        let file = File::from(
            openat(&dir, name, flags, Mode::from_raw_mode(0o600)).map_err(|err| {
                if err == rustix::io::Errno::EXIST {
                    Error::Exists
                } else {
                    Error::File
                }
            })?,
        );
        let meta = file.metadata().map_err(|_| Error::File)?;
        if !meta.is_file() || meta.nlink() != 1 || meta.dev() != id.0 {
            return Err(Error::File);
        }
        Ok(file)
    }
    pub fn counter() -> Result<Command> {
        let mut cmd = Command::new("/usr/bin/wc");
        cmd.args(["-l", "-w", "-c"]);
        Ok(cmd)
    }
}

#[cfg(windows)]
pub const COMMAND: &str = r#"System32\find.exe /C /V """#;
#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        fs::OpenOptions,
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle, process::CommandExt},
        path::{PathBuf, Prefix},
    };
    use windows_sys::Win32::{
        Storage::FileSystem::{
            GetDriveTypeW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
            FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
        },
        System::SystemInformation::GetSystemDirectoryW,
    };

    fn info(file: &File) -> Result<BY_HANDLE_FILE_INFORMATION> {
        // SAFETY: a live file handle and initialized output storage.
        let mut data = BY_HANDLE_FILE_INFORMATION::default();
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut data) } == 0
            || data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        {
            return Err(Error::File);
        }
        Ok(data)
    }
    // Keep every parent open without sharing delete or write rights until
    // the leaf has been opened. Reject junctions and all other reparse points.
    pub fn folder(path: &Path) -> Result<(Vec<File>, Identity)> {
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return Err(Error::Folder);
        };
        let Prefix::Disk(drive) = prefix.kind() else {
            return Err(Error::Folder);
        };
        let drive_path = [drive as u16, 58, 92, 0];
        // SAFETY: a NUL-terminated drive root. DRIVE_FIXED is 3.
        if unsafe { GetDriveTypeW(drive_path.as_ptr()) } != 3 {
            return Err(Error::Folder);
        }
        let mut held = Vec::new();
        let mut current = PathBuf::new();
        let mut id = None;
        for part in path.components() {
            current.push(part);
            if !matches!(part, Component::Normal(_)) {
                continue;
            }
            // Ancestors need identity checks, never directory enumeration.
            let dir = OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES)
                .share_mode(FILE_SHARE_READ)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&current)
                .map_err(|_error| {
                    #[cfg(test)]
                    eprintln!(
                        "directory handle at depth {}: {:?}",
                        held.len(),
                        _error.raw_os_error()
                    );
                    Error::Folder
                })?;
            let meta = info(&dir)?;
            if !dir.metadata().map_err(|_| Error::Folder)?.is_dir() {
                return Err(Error::Folder);
            }
            id = Some((
                meta.dwVolumeSerialNumber as u64,
                ((meta.nFileIndexHigh as u64) << 32) | meta.nFileIndexLow as u64,
            ));
            held.push(dir);
        }
        Ok((held, id.ok_or(Error::Folder)?))
    }
    pub fn open(grants: &Grants, path: &str, create: bool) -> Result<File> {
        let root = Path::new(&grants.root);
        let (_root, id) = folder(root)?;
        if grants.anchor != Some(id) {
            return Err(Error::Folder);
        }
        let full = root.join(path);
        let (_parent, _) = folder(full.parent().ok_or(Error::File)?)?;
        let file = OpenOptions::new()
            .read(!create)
            .write(create)
            .create_new(create)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(FILE_SHARE_READ)
            .open(full)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    Error::Exists
                } else {
                    Error::File
                }
            })?;
        if info(&file)?.nNumberOfLinks != 1 || !file.metadata().map_err(|_| Error::File)?.is_file()
        {
            return Err(Error::File);
        }
        Ok(file)
    }
    pub fn counter() -> Result<Command> {
        let mut buf = [0u16; 512];
        // SAFETY: writable buffer of the specified size.
        let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if len == 0 || len >= buf.len() {
            return Err(Error::Command);
        }
        let dir = String::from_utf16(&buf[..len]).map_err(|_| Error::Command)?;
        let mut cmd = Command::new(Path::new(&dir).join("find.exe"));
        cmd.creation_flags(0x08000000).args(["/C", "/V", ""]);
        Ok(cmd)
    }
}

pub fn count(input: String, check: impl Fn() -> Result<Duration>) -> Result<String> {
    let mut command = platform::counter()?;
    check()?;
    let mut child = command
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Error::Command)?;
    let mut stdin = child.stdin.take().ok_or(Error::Command)?;
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let result = (|| {
        loop {
            check()?;
            if let Some(status) = child.try_wait().map_err(|_| Error::Command)? {
                if !status.success() && !(cfg!(windows) && status.code() == Some(1)) {
                    return Err(Error::Command);
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        let mut output = String::new();
        child
            .stdout
            .take()
            .ok_or(Error::Command)?
            .take(128)
            .read_to_string(&mut output)
            .map_err(|_| Error::Command)?;
        if output.trim().is_empty()
            || !output
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_whitespace())
        {
            return Err(Error::Command);
        }
        Ok(output.trim().to_string())
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let written = writer.join();
    result.and_then(|value| {
        written
            .map_err(|_| Error::Command)?
            .map_err(|_| Error::Command)
            .map(|_| value)
    })
}
