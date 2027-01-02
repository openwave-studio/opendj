use super::*;

#[test]
fn a_completed_manual_epoch_change_revokes_pending_claim() {
    let receipt = StoppedLoad::new();
    let revision = Arc::new(AtomicU64::new(1));
    let observed = revision.clone();
    assert!(receipt.bind_transport_guard(move || observed.load(Ordering::Acquire) == 1));
    // Transport may be stopped again by the time the prepared command arrives.
    revision.fetch_add(2, Ordering::AcqRel);
    assert!(!receipt.claim());
    assert_eq!(receipt.state(), State::Rejected);
}

#[test]
fn a_bound_transport_guard_cannot_be_replaced() {
    let receipt = StoppedLoad::new();
    assert!(receipt.bind_transport_guard(|| false));
    assert!(!receipt.bind_transport_guard(|| true));
    assert!(!receipt.claim());
    assert_eq!(receipt.state(), State::Rejected);
}

#[test]
fn manual_change_after_atomic_claim_recheck_does_not_fake_rollback() {
    let receipt = StoppedLoad::new();
    let revision = Arc::new(AtomicU64::new(1));
    let observed = revision.clone();
    assert!(receipt.bind_transport_guard(move || observed.load(Ordering::Acquire) == 1));
    assert!(receipt.claim());
    revision.fetch_add(1, Ordering::AcqRel);
    assert!(!receipt.cancel());
    assert!(receipt.commit());
    assert_eq!(receipt.state(), State::Committed);
}
