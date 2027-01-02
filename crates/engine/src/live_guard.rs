//! An MCP preparation lease captures revisions of transport and ownership
//! controls before background work. A completed press/release or mode change
//! must not be mistaken for an unchanged stopped deck at delivery.
use crate::live_receipt::StoppedLoad;
use opendj_control::{ControlHandle, ControlRegistry};

pub(crate) fn bind_controls(receipt: &StoppedLoad, controls: Vec<ControlHandle>) -> bool {
    if controls.is_empty() {
        return false;
    }
    let snapshot: Vec<_> = controls
        .into_iter()
        .map(|c| {
            let version = c.version();
            let value = c.get().to_bits();
            (c, version, value)
        })
        .collect();
    receipt.bind_transport_guard(move || {
        snapshot
            .iter()
            .all(|(c, version, value)| c.version() == *version && c.get().to_bits() == *value)
    })
}

/// Capture only native transport/ownership controls, not changing meters.
/// The callback also verifies actual deck-local movement and route state.
pub(crate) fn bind_transport(receipt: &StoppedLoad, reg: &ControlRegistry, deck: usize) -> bool {
    if deck >= 4 {
        return false;
    }
    let group = format!("[Channel{}]", deck + 1);
    let must_idle = [
        "play",
        "play_next",
        "cue_default",
        "cue_play",
        "eject",
        "scratch2_enable",
        "scrub_enable",
        "seek_hold",
        "jog",
        "jog_bend",
        "jog_search",
        "jog_scratch",
        "rateSearch",
        "live_input",
        "passthrough",
        "reverse",
        "reverseroll",
    ];
    let mut controls = Vec::new();
    for key in must_idle {
        let Some(c) = reg.get(&group, key) else {
            return false;
        };
        if c.get() != 0.0 {
            return false;
        }
        controls.push(c);
    }
    for key in [
        "playposition",
        "track_loaded",
        "scratch2",
        "scrub_position",
        "session_track",
        "rate_temp_up",
        "rate_temp_down",
        "rate_temp_up_small",
        "rate_temp_down_small",
        "vinylcontrol_enabled",
        "sync_enabled",
        "sync_leader",
    ] {
        let Some(c) = reg.get(&group, key) else {
            return false;
        };
        if matches!(
            key,
            "vinylcontrol_enabled"
                | "rate_temp_up"
                | "rate_temp_down"
                | "rate_temp_up_small"
                | "rate_temp_down_small"
        ) && c.get() != 0.0
            || key == "sync_leader" && c.get().round() == 2.0
        {
            return false;
        }
        controls.push(c);
    }
    for n in 1..=16 {
        let key = format!("hotcue_{n}_activate");
        let Some(c) = reg.get(&group, &key) else {
            return false;
        };
        if c.get_bool() {
            return false;
        }
        controls.push(c);
    }
    for mode in ["Groove", "Looper"] {
        let Some(c) = reg.get(&format!("[{mode}{}]", deck + 1), "enabled") else {
            return false;
        };
        if c.get_bool() {
            return false;
        }
        controls.push(c);
    }
    // A Remix route on any deck may read the staged deck's clock or source.
    for number in 1..=4 {
        let Some(c) = reg.get(&format!("[Remix{number}]"), "enabled") else {
            return false;
        };
        if c.get_bool() {
            return false;
        }
        controls.push(c);
    }
    for (group, key) in [("[AutoDJ]", "enabled"), ("[Master]", "external_mixer")] {
        let Some(c) = reg.get(group, key) else {
            return false;
        };
        if c.get_bool() {
            return false;
        }
        controls.push(c);
    }
    bind_controls(receipt, controls)
}
#[cfg(test)]
#[path = "live_guard_cases.rs"]
mod tests;
