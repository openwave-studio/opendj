//! File › Collect All and Save: the copy runs on its own thread with the
//! status line following along (see `opendj_studio_engine::collect` for
//! what is copied and how). The window's thread then saves the set as it
//! is by then, naming the copies, and opens it again.

use opendj_studio_engine::collect::{self, Copied, Plan};
use std::path::PathBuf;
use std::sync::Mutex;

/// A copy that finished, until the window's thread takes it: what was
/// copied, and how many files weren't found.
static DONE: Mutex<Option<Result<(Copied, usize), String>>> = Mutex::new(None);
static BUSY: Mutex<bool> = Mutex::new(false);

/// Whether a copy is running.
pub fn busy() -> bool {
    BUSY.lock().map(|b| *b).unwrap_or(false)
}

/// Copies `plan`'s files into `folder`'s Media on a thread, then calls
/// `done` (on that thread); [`take`] has the outcome.
pub fn start(plan: Plan, folder: PathBuf, done: impl FnOnce() + Send + 'static) {
    if let Ok(mut b) = BUSY.lock() {
        *b = true;
    }
    std::thread::spawn(move || {
        let total = plan.bytes.max(1);
        let last = std::cell::Cell::new(u64::MAX);
        let result = collect::copy(&plan, &folder, &|read| {
            let percent = read * 100 / total;
            if last.replace(percent) != percent {
                crate::export::say(format!("Collecting files: {percent}%"));
            }
        });
        crate::export::say(String::new());
        if let Ok(mut d) = DONE.lock() {
            *d = Some(result.map(|c| (c, plan.missing.len())));
        }
        if let Ok(mut b) = BUSY.lock() {
            *b = false;
        }
        done();
    });
}

/// The copy that just finished.
pub fn take() -> Option<Result<(Copied, usize), String>> {
    DONE.lock().ok().and_then(|mut d| d.take())
}
