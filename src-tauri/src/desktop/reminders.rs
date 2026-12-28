//! Sleep until a deadline or a changed plan. Hidden WebViews can suspend JS timers.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    io,
    path::{Path, PathBuf},
    sync::{mpsc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Ord, PartialOrd)]
pub struct Date {
    pub id: i64,
    pub due: i64,
}

struct Plan {
    dates: Vec<Date>,
    chinese: bool,
}

pub struct Reminders {
    path: PathBuf,
    sender: Mutex<Option<mpsc::Sender<Plan>>>,
}

impl Reminders {
    pub fn new(folder: &Path) -> Self {
        Self {
            path: folder.join("reminders.json"),
            sender: Mutex::default(),
        }
    }

    pub fn start(&self) -> Result<(), ()> {
        let mut sender = self.sender.lock().map_err(|_| ())?;
        let path = self.path.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("umi-reminders".into())
            .spawn(move || {
                if run(&path, rx).is_err() {
                    super::umi_activate(-2, 0);
                }
            })
            .map_err(|_| ())?;
        *sender = Some(tx);
        Ok(())
    }

    pub fn stop(&self) {
        if let Ok(mut sender) = self.sender.lock() {
            *sender = None;
        }
    }

    pub fn update(&self, dates: Vec<Date>, chinese: bool) -> Result<(), ()> {
        self.sender
            .lock()
            .map_err(|_| ())?
            .as_ref()
            .ok_or(())?
            .send(Plan { dates, chinese })
            .map_err(|_| ())
    }
}

fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn run(path: &Path, rx: mpsc::Receiver<Plan>) -> io::Result<()> {
    let Ok(mut plan) = rx.recv() else {
        return Ok(());
    };
    let mut sent = read(path)?;
    loop {
        match rx.try_recv() {
            Ok(newer) => {
                plan = newer;
                continue;
            }
            Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
            Err(mpsc::TryRecvError::Empty) => {}
        }
        let next = deliver(path, &mut sent, &plan.dates, now_seconds(), |date| {
            notify(date, plan.chinese)
        })?;
        if let Some(due) = next {
            // Recheck just the clock after suspend, without rescanning the calendar.
            loop {
                let remaining = due.saturating_sub(now_seconds());
                if remaining <= 0 {
                    break;
                }
                let wait = Duration::from_secs(remaining.min(60) as u64);
                match rx.recv_timeout(wait) {
                    Ok(newer) => {
                        plan = newer;
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                }
            }
        } else if let Ok(newer) = rx.recv() {
            plan = newer;
        } else {
            break;
        }
    }
    Ok(())
}

fn notify(date: Date, chinese: bool) -> bool {
    #[cfg(any(target_os = "macos", windows))]
    // SAFETY: the native adapters take only numeric metadata and own their callbacks.
    unsafe {
        super::umi_notify(date.id, date.due, chinese)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (date, chinese);
        false
    }
}

fn read(path: &Path) -> io::Result<BTreeSet<Date>> {
    match std::fs::File::open(path) {
        Ok(file) => Ok(serde_json::from_reader(file)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(e) => Err(e),
    }
}

fn deliver(
    path: &Path,
    sent: &mut BTreeSet<Date>,
    dates: &[Date],
    now: i64,
    post: impl FnOnce(Date) -> bool,
) -> io::Result<Option<i64>> {
    let active: BTreeSet<_> = dates.iter().copied().collect();
    let mut receipts: BTreeSet<_> = sent.intersection(&active).copied().collect();
    let (due, future): (Vec<_>, Vec<_>) =
        active.difference(sent).copied().partition(|d| d.due <= now);
    if !due.is_empty() {
        // Collapse a backlog into one link to the bell, never a storm of banners.
        let target = if due.len() == 1 {
            due[0]
        } else {
            Date { id: 0, due: now }
        };
        if !post(target) {
            return Err(io::Error::other("notification unavailable"));
        }
        receipts.extend(due);
    }
    if &receipts != sent {
        let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        serde_json::to_writer(&mut file, &receipts)?;
        file.persist(path)?;
        *sent = receipts;
    }
    Ok(future.iter().map(|d| d.due).min())
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIRST: Date = Date { id: 7, due: 10 };
    const NEXT: Date = Date { id: 8, due: 12 };

    #[test]
    fn sleeps_deduplicates_across_restart_and_reschedules() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sent");
        let mut sent = read(&path).unwrap();
        let dates = [FIRST, NEXT, FIRST];
        let never = |_| panic!("unexpected delivery");
        assert_eq!(
            deliver(&path, &mut sent, &dates, 9, never).unwrap(),
            Some(10)
        );
        assert!(!path.exists());
        assert_eq!(
            deliver(&path, &mut sent, &dates, 10, |target| target == FIRST).unwrap(),
            Some(12)
        );
        let mut restored = read(&path).unwrap();
        assert_eq!(
            deliver(&path, &mut restored, &dates, 11, never).unwrap(),
            Some(12)
        );
        let moved = Date {
            id: FIRST.id,
            due: 13,
        };
        assert_eq!(
            deliver(&path, &mut restored, &[moved], 12, never).unwrap(),
            Some(13)
        );
        assert_eq!(
            deliver(&path, &mut restored, &[moved], 13, |d| d == moved).unwrap(),
            None
        );
        assert_eq!(read(&path).unwrap(), BTreeSet::from([moved]));
        deliver(&path, &mut restored, &[], 14, never).unwrap();
        assert!(read(&path).unwrap().is_empty());
    }

    #[test]
    fn denied_delivery_leaves_no_receipt_and_catch_up_is_one_banner() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sent");
        let mut sent = read(&path).unwrap();
        let dates = [FIRST, NEXT];
        assert!(deliver(&path, &mut sent, &dates, 15, |_| false).is_err());
        assert!(sent.is_empty() && !path.exists());
        deliver(&path, &mut sent, &dates, 16, |d| d.id == 0).unwrap();
        assert_eq!(read(&path).unwrap(), BTreeSet::from(dates));
    }
}
