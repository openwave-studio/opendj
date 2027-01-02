use super::*;

#[test]
fn cancelled_decode_keeps_its_resource_reservation_until_worker_returns() {
    let receipt = StoppedLoad::new();
    assert!(receipt.begin_preparation());
    assert!(receipt.preparation_active());
    assert!(receipt.cancel());
    assert_eq!(receipt.state(), State::Rejected);
    assert!(
        receipt.preparation_active(),
        "cancellation does not free an active decoder"
    );
    assert!(
        !receipt.begin_preparation(),
        "a cancelled request cannot be reused"
    );
    receipt.finish_preparation();
    assert!(!receipt.preparation_active());
    assert!(!receipt.claim(), "cancelled worker can never commit");
}

#[test]
fn a_receipt_has_at_most_one_active_preparation() {
    let receipt = StoppedLoad::new();
    assert!(receipt.begin_preparation());
    assert!(!receipt.begin_preparation());
    receipt.finish_preparation();
    assert!(!receipt.preparation_active());
}
