//! Shared by the test programs in this folder.

use std::sync::Mutex;

/// Runs `check` on every item, on all the machine's cores: for a test that
/// goes through every mapping, each one independent of the others. A check
/// that fails, fails the test with its own message.
pub fn each<T: Send>(items: impl IntoIterator<Item = T>, check: impl Fn(T) + Sync) {
    let items = Mutex::new(items.into_iter().collect::<Vec<T>>().into_iter());
    let next = || items.lock().unwrap_or_else(|e| e.into_inner()).next();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        let running: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    while let Some(item) = next() {
                        check(item);
                    }
                })
            })
            .collect();
        for worker in running {
            if let Err(panic) = worker.join() {
                std::panic::resume_unwind(panic);
            }
        }
    });
}
