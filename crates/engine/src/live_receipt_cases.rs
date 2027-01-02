use super::*;

#[test]
fn cancelled_receipt_cannot_be_claimed() {
    let receipt = StoppedLoad::new();
    assert!(receipt.cancel());
    assert!(!receipt.claim());
    assert_eq!(receipt.state(), State::Rejected);
}

#[test]
fn claim_and_commit_are_not_publication() {
    let receipt = StoppedLoad::new();
    assert!(receipt.claim());
    assert!(!receipt.cancel()); // cutoff cannot describe an in-progress commit as undone
    assert_eq!(receipt.state(), State::Claimed);
    assert!(receipt.commit());
    assert_eq!(receipt.state(), State::Committed);
    assert!(receipt.publish(true));
    assert_eq!(receipt.state(), State::Published);
    assert!(!receipt.publish(true));
}

#[test]
fn stale_generation_cannot_claim() {
    let receipt = StoppedLoad::new();
    let generation = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1));
    assert!(receipt.bind_generation(generation.clone(), 1));
    generation.store(2, std::sync::atomic::Ordering::Release);
    assert!(!receipt.claim());
    assert_eq!(receipt.state(), State::Rejected);
}

#[test]
fn committed_but_superseded_load_is_not_published_or_called_rejected() {
    let receipt = StoppedLoad::new();
    assert!(receipt.claim());
    assert!(receipt.commit());
    assert!(receipt.publish(false));
    assert_eq!(receipt.state(), State::Superseded);
    assert!(!receipt.publish(true));
}

#[test]
fn only_one_of_concurrent_cutoff_or_claim_wins() {
    for _ in 0..64 {
        let receipt = StoppedLoad::new();
        let other = receipt.clone();
        let cancel = std::thread::spawn(move || other.cancel());
        let claimed = receipt.claim();
        assert_ne!(claimed, cancel.join().unwrap());
        assert_eq!(
            receipt.state(),
            if claimed {
                State::Claimed
            } else {
                State::Rejected
            }
        );
    }
}
