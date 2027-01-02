//! Lock-free receipt for a safe stopped-deck load. The audio callback is
//! the claim/commit boundary, never the network or UI thread.
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Pending,
    Claimed,
    Committed,
    Published,
    Rejected,
    Superseded,
}
impl State {
    pub fn terminal(self) -> bool {
        matches!(self, Self::Published | Self::Rejected | Self::Superseded)
    }

    /// External committed status requires both callback commit and publication.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Claimed => "committing",
            Self::Committed => "publishing",
            Self::Published => "committed",
            Self::Rejected => "rejected",
            Self::Superseded => "superseded",
        }
    }
}

struct Inner {
    state: AtomicU8,
    preparation_active: AtomicBool,
    // Installed on the loader before queueing, read without locking in RT.
    generation: OnceLock<(Arc<AtomicU64>, u64)>,
    // Installed before preparation; evaluation only reads atomic native
    // control values and revisions. No registry lookup or allocation on RT.
    transport_guard: OnceLock<Box<dyn Fn() -> bool + Send + Sync>>,
}

#[derive(Clone)]
pub struct StoppedLoad(Arc<Inner>);
impl fmt::Debug for StoppedLoad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoppedLoad")
            .field("state", &self.state())
            .finish()
    }
}
impl StoppedLoad {
    /// Reserve one background preparation until its worker has actually returned.
    pub(crate) fn begin_preparation(&self) -> bool {
        if self.state() != State::Pending
            || self
                .0
                .preparation_active
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
        {
            return false;
        }
        if self.state() != State::Pending {
            self.finish_preparation();
            return false;
        }
        true
    }
    pub(crate) fn preparation_active(&self) -> bool {
        self.0.preparation_active.load(Ordering::Acquire)
    }
    pub(crate) fn finish_preparation(&self) {
        self.0.preparation_active.store(false, Ordering::Release);
    }

    pub(crate) fn bind_transport_guard(
        &self,
        guard: impl Fn() -> bool + Send + Sync + 'static,
    ) -> bool {
        self.state() == State::Pending && self.0.transport_guard.set(Box::new(guard)).is_ok()
    }

    pub(crate) fn transport_current(&self) -> bool {
        self.0.transport_guard.get().is_none_or(|guard| guard())
    }
    pub(crate) fn new() -> Self {
        Self(Arc::new(Inner {
            state: AtomicU8::new(State::Pending as u8),
            preparation_active: AtomicBool::new(false),
            generation: OnceLock::new(),
            transport_guard: OnceLock::new(),
        }))
    }

    pub(crate) fn bind_generation(&self, current: Arc<AtomicU64>, expected: u64) -> bool {
        self.state() == State::Pending && self.0.generation.set((current, expected)).is_ok()
    }

    pub(crate) fn current_generation(&self) -> bool {
        self.0
            .generation
            .get()
            .is_none_or(|(current, expected)| current.load(Ordering::Acquire) == *expected)
    }

    pub(crate) fn generation(&self) -> Option<u64> {
        self.0.generation.get().map(|(_, expected)| *expected)
    }

    fn transition(&self, from: State, to: State) -> bool {
        self.0
            .state
            .compare_exchange(from as u8, to as u8, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    pub(crate) fn claim(&self) -> bool {
        if !self.current_generation() || !self.transport_current() {
            self.cancel();
            return false;
        }
        if !self.transition(State::Pending, State::Claimed) {
            return false;
        }
        if !self.current_generation() || !self.transport_current() {
            self.transition(State::Claimed, State::Rejected);
            return false;
        }
        true
    }

    /// Abort a claim before any change has been applied in the callback.
    pub(crate) fn reject_claim(&self) -> bool {
        self.transition(State::Claimed, State::Rejected)
    }

    /// Cancel only an unclaimed operation. A commit already in flight cannot
    /// truthfully be reported as rolled back.
    pub fn cancel(&self) -> bool {
        self.transition(State::Pending, State::Rejected)
    }

    pub(crate) fn commit(&self) -> bool {
        self.transition(State::Claimed, State::Committed)
    }

    pub(crate) fn publish(&self, current: bool) -> bool {
        self.transition(
            State::Committed,
            if current {
                State::Published
            } else {
                State::Superseded
            },
        )
    }

    pub fn state(&self) -> State {
        match self.0.state.load(Ordering::Acquire) {
            0 => State::Pending,
            1 => State::Claimed,
            2 => State::Committed,
            3 => State::Published,
            4 => State::Rejected,
            _ => State::Superseded,
        }
    }
}

#[cfg(test)]
#[path = "live_takeover_cases.rs"]
mod takeover_tests;
#[cfg(test)]
#[path = "live_receipt_cases.rs"]
mod tests;

#[cfg(test)]
#[path = "live_preparation_cases.rs"]
mod preparation_tests;
