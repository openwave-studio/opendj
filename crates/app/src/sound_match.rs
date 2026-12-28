//! Finds the tracks that sound the same, from their fingerprints, on a
//! thread of its own. Comparing a whole library's fingerprints takes
//! seconds on a large one, which froze the window when it ran on the
//! thread that draws it (#1565).

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};

use opendj_engine::background::{self, Task};
use opendj_library::dupes;

/// Pairs of tracks (ids, smaller first) that sound the same.
pub type Alike = Vec<(usize, usize)>;

enum Job {
    /// Every fingerprint, in place of those held.
    All(HashMap<usize, Vec<u32>>),
    /// New or changed fingerprints.
    Add(Vec<(usize, Vec<u32>)>),
    /// Compare them all again.
    Match,
}

pub struct SoundMatch {
    jobs: Sender<Job>,
    done: Receiver<Alike>,
}

impl SoundMatch {
    pub fn start() -> Self {
        let (jobs, rx) = channel::<Job>();
        let (tx, done) = channel();
        std::thread::Builder::new()
            .name("sound-match".into())
            .spawn(move || {
                let mut prints: HashMap<usize, Vec<u32>> = HashMap::new();
                while let Ok(first) = rx.recv() {
                    // Takes every job waiting, so a burst is compared once.
                    let mut compare = false;
                    for job in std::iter::once(first).chain(rx.try_iter()) {
                        match job {
                            Job::All(all) => {
                                compare |= all != prints;
                                prints = all;
                            }
                            Job::Add(new) => prints.extend(new),
                            Job::Match => compare = true,
                        }
                    }
                    if !compare {
                        continue;
                    }
                    background::wait_while_held(Task::SoundCheck, || true);
                    if tx.send(dupes::same_sound(&prints)).is_err() {
                        break;
                    }
                }
            })
            .expect("spawn sound match thread");
        Self { jobs, done }
    }

    /// Hands over every fingerprint; compared again if they changed.
    pub fn set_all(&self, prints: HashMap<usize, Vec<u32>>) {
        let _ = self.jobs.send(Job::All(prints));
    }

    /// Hands over new fingerprints, compared at the next [`Self::compare`].
    pub fn add(&self, prints: Vec<(usize, Vec<u32>)>) {
        if !prints.is_empty() {
            let _ = self.jobs.send(Job::Add(prints));
        }
    }

    /// Compares all the fingerprints again.
    pub fn compare(&self) {
        let _ = self.jobs.send(Job::Match);
    }

    /// The latest pairs found since the last call, if any.
    pub fn take(&self) -> Option<Alike> {
        self.done.try_iter().last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait(m: &SoundMatch) -> Alike {
        let start = Instant::now();
        loop {
            if let Some(alike) = m.take() {
                return alike;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "no answer");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn print(seed: u32) -> Vec<u32> {
        let mut s = seed;
        (0..500)
            .map(|_| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                s
            })
            .collect()
    }

    #[test]
    fn finds_copies_away_from_the_caller() {
        let m = SoundMatch::start();
        m.set_all(HashMap::from([(1, print(7)), (2, print(9))]));
        assert_eq!(wait(&m), []);
        m.add(vec![(3, print(7))]);
        m.compare();
        assert_eq!(wait(&m), [(1, 3)]);
    }

    #[test]
    fn the_same_prints_again_are_not_compared() {
        let m = SoundMatch::start();
        let all = HashMap::from([(1, print(7)), (2, print(7))]);
        m.set_all(all.clone());
        assert_eq!(wait(&m), [(1, 2)]);
        m.set_all(all);
        m.compare();
        assert_eq!(wait(&m), [(1, 2)]);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(m.take(), None);
    }
}
