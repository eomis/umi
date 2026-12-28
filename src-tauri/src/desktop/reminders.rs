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

    pub fn start(&self, db: crate::Db) -> Result<(), ()> {
        let mut sender = self.sender.lock().map_err(|_| ())?;
        let path = self.path.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("umi-reminders".into())
            .spawn(move || {
                if run(&path, rx, &db).is_err() {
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

fn run(path: &Path, rx: mpsc::Receiver<Plan>, db: &crate::Store) -> io::Result<()> {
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
        let next = deliver(path, &mut sent, &plan.dates, now_seconds(), |due, now| {
            // Permission lookup can block. Always check the live database *after* it.
            #[cfg(target_os = "macos")]
            // SAFETY: no user prompt or borrowed data.
            if !unsafe { super::umi_permission(false) } {
                return Err(io::Error::other("notification unavailable"));
            }
            submit(db, due, now, |target| notify(target, plan.chinese))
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

// This lock serializes the final check and OS submission with the commit of a
// pause, edit, restore or acknowledgement. Do not wait for OS callbacks under it.
fn submit<F: FnOnce() -> bool>(
    store: &crate::Store,
    due: &mut Vec<Date>,
    now: i64,
    post: impl FnOnce(Date) -> F,
) -> io::Result<()> {
    let result = {
        let db = store.lock().map_err(io::Error::other)?;
        let mut check = db
            .prepare_cached(
                "SELECT 1 FROM dates d LEFT JOIN tasks t ON t.id=d.task
             WHERE d.id=?1 AND d.acknowledged=0 AND d.kind IN ('提醒','截止','跟进')
             AND d.day||' '||d.time=strftime('%Y-%m-%d %H:%M',?2,'unixepoch','localtime')
             AND (d.task IS NULL OR (t.status!='done' AND t.archived=0
                 AND (d.kind!='跟进' OR t.followup_paused=0)))",
            )
            .map_err(io::Error::other)?;
        let mut eligible = Vec::new();
        for date in due.iter() {
            if check
                .exists([date.id, date.due])
                .map_err(io::Error::other)?
            {
                eligible.push(*date);
            }
        }
        *due = eligible;
        if due.is_empty() {
            return Ok(());
        }
        post(target(due, now))
    };
    if !result() {
        return Err(io::Error::other("notification unavailable"));
    }
    Ok(())
}

fn target(due: &[Date], now: i64) -> Date {
    if due.len() == 1 {
        due[0]
    } else {
        Date { id: 0, due: now }
    }
}

fn notify(date: Date, chinese: bool) -> impl FnOnce() -> bool {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: the native call returns a retained completion ticket. Consume
        // it exactly once, after submit releases the store lock.
        let ticket = unsafe { super::umi_notify(date.id, date.due, chinese) };
        move || unsafe { super::umi_notification_result(ticket) }
    }
    #[cfg(windows)]
    {
        // SAFETY: the native adapter only receives numeric metadata.
        let accepted = unsafe { super::umi_notify(date.id, date.due, chinese) };
        move || accepted
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (date, chinese);
        || false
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
    post: impl FnOnce(&mut Vec<Date>, i64) -> io::Result<()>,
) -> io::Result<Option<i64>> {
    let active: BTreeSet<_> = dates.iter().copied().collect();
    let mut receipts: BTreeSet<_> = sent.intersection(&active).copied().collect();
    let (mut due, future): (Vec<_>, Vec<_>) =
        active.difference(sent).copied().partition(|d| d.due <= now);
    if !due.is_empty() {
        post(&mut due, now)?;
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

    fn simulate(
        path: &Path,
        sent: &mut BTreeSet<Date>,
        dates: &[Date],
        now: i64,
        post: impl FnOnce(Date) -> bool,
    ) -> io::Result<Option<i64>> {
        deliver(path, sent, dates, now, |batch, time| {
            post(target(batch, time))
                .then_some(())
                .ok_or_else(|| io::Error::other("denied"))
        })
    }

    #[test]
    fn sleeps_deduplicates_across_restart_and_reschedules() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sent");
        let mut sent = read(&path).unwrap();
        let dates = [FIRST, NEXT, FIRST];
        let never = |_| panic!("unexpected delivery");
        assert_eq!(
            simulate(&path, &mut sent, &dates, 9, never).unwrap(),
            Some(10)
        );
        assert!(!path.exists());
        assert_eq!(
            simulate(&path, &mut sent, &dates, 10, |target| target == FIRST).unwrap(),
            Some(12)
        );
        let mut restored = read(&path).unwrap();
        assert_eq!(
            simulate(&path, &mut restored, &dates, 11, never).unwrap(),
            Some(12)
        );
        let moved = Date {
            id: FIRST.id,
            due: 13,
        };
        assert_eq!(
            simulate(&path, &mut restored, &[moved], 12, never).unwrap(),
            Some(13)
        );
        assert_eq!(
            simulate(&path, &mut restored, &[moved], 13, |d| d == moved).unwrap(),
            None
        );
        assert_eq!(read(&path).unwrap(), BTreeSet::from([moved]));
        simulate(&path, &mut restored, &[], 14, never).unwrap();
        assert!(read(&path).unwrap().is_empty());
    }

    #[test]
    fn denied_delivery_leaves_no_receipt_and_catch_up_is_one_banner() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sent");
        let mut sent = read(&path).unwrap();
        let dates = [FIRST, NEXT];
        assert!(simulate(&path, &mut sent, &dates, 15, |_| false).is_err());
        assert!(sent.is_empty() && !path.exists());
        simulate(&path, &mut sent, &dates, 16, |d| d.id == 0).unwrap();
        assert_eq!(read(&path).unwrap(), BTreeSet::from(dates));
    }

    #[test]
    fn pause_committed_after_plan_selection_cancels_only_the_pending_followup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sent");
        let db = crate::Store::open(&dir.path().join("test.sqlite")).unwrap();
        db.lock().unwrap().execute_batch("
            INSERT INTO tasks(title,status) VALUES('task','active');
            INSERT INTO dates(id,title,day,time,kind,task)
              SELECT 7,'check',date(10,'unixepoch','localtime'),strftime('%H:%M',10,'unixepoch','localtime'),'跟进',1
              UNION ALL SELECT 8,'other',date(12,'unixepoch','localtime'),strftime('%H:%M',12,'unixepoch','localtime'),'提醒',1;").unwrap();
        let mut sent = read(&path).unwrap();
        // Simulate an old plan already dequeued on wake, then a pause while
        // waiting for OS permissions. No refreshed WebView plan is available.
        deliver(&path, &mut sent, &[FIRST, NEXT], 15, |due, now| {
            db.apply(crate::db::Action::Followup {
                id: 1,
                revision: 1,
                paused: true,
            })
            .unwrap();
            submit(&db, due, now, |target| {
                assert_eq!(target, NEXT);
                || {
                    // Completion waits outside the database critical section.
                    assert!(db.read().unwrap().tasks[0].followup_paused);
                    true
                }
            })
        })
        .unwrap();
        assert_eq!(sent, BTreeSet::from([NEXT]));
        drop(db);
        let db = crate::Store::open(&dir.path().join("test.sqlite")).unwrap();
        deliver(&path, &mut sent, &[FIRST, NEXT], 17, |due, now| {
            submit(&db, due, now, |_| || panic!("a paused check-in escaped"))
        })
        .unwrap();
        assert_eq!(db.review_due().unwrap(), 0);
        assert_eq!(read(&path).unwrap(), BTreeSet::from([NEXT]));
        db.apply(crate::db::Action::Followup {
            id: 1,
            revision: 2,
            paused: false,
        })
        .unwrap();
        deliver(&path, &mut sent, &[FIRST, NEXT], 18, |due, now| {
            submit(&db, due, now, |target| move || target == FIRST)
        })
        .unwrap();
        assert_eq!(read(&path).unwrap(), BTreeSet::from([FIRST, NEXT]));
        assert_eq!(db.review_due().unwrap(), 1);
        let mut stale = vec![FIRST];
        submit(&db, &mut stale, 19, |_| || panic!("already acknowledged")).unwrap();
        assert!(stale.is_empty());
    }
}
