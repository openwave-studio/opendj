use super::*;
use crate::live_receipt::{State, StoppedLoad};
use opendj_control::ControlRegistry;

#[test]
fn real_control_revision_rejects_play_then_stop_even_when_value_matches() {
    let reg = ControlRegistry::new();
    let play = reg.toggle("[Channel2]", "play");
    let receipt = StoppedLoad::new();
    assert!(bind_controls(&receipt, vec![play.clone()]));
    play.set_bool(true);
    play.set_bool(false);
    assert!(!play.get_bool());
    assert!(!receipt.claim());
    assert_eq!(receipt.state(), State::Rejected);
}

#[test]
fn real_control_revision_unchanged_allows_claim() {
    let reg = ControlRegistry::new();
    let eject = reg.push("[Channel2]", "eject");
    let receipt = StoppedLoad::new();
    assert!(bind_controls(&receipt, vec![eject.clone()]));
    assert!(!eject.get_bool());
    assert!(receipt.claim());
}

#[test]
fn empty_control_capture_is_not_a_valid_guard() {
    let receipt = StoppedLoad::new();
    assert!(!bind_controls(&receipt, Vec::new()));
}
