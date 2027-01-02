//! Connect the explicitly enabled loopback service to native deck preparation.
use crate::browser::Browser;
use crate::live_http::{Action, Server, ToolResult};
use opendj_control::ControlRegistry;
use opendj_engine::{deck_group, loader, AudioEngine, NUM_DECKS};
use opendj_i18n::tr;
use opendj_ui::{AppWindow, LiveMcpUi};
use serde_json::json;
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

struct Live {
    server: Server,
    loads: [Option<loader::StoppedLoad>; NUM_DECKS],
}

impl Drop for Live {
    fn drop(&mut self) {
        // Cutoff cancels every unclaimed load, including an in-flight decode.
        // Already claimed audio callbacks have crossed the commit boundary.
        for receipt in self.loads.iter().flatten() {
            receipt.cancel();
        }
    }
}

pub fn install(
    app: &AppWindow,
    browser: Rc<RefCell<Browser>>,
    engine: Rc<AudioEngine>,
    registry: std::sync::Arc<ControlRegistry>,
) -> Timer {
    let active = Rc::new(RefCell::new(None::<Live>));
    let window = app.as_weak();
    {
        let active = active.clone();
        app.global::<LiveMcpUi>().on_set_enabled(move |on| {
            let Some(app) = window.upgrade() else { return };
            let ui = app.global::<LiveMcpUi>();
            let mut active = active.borrow_mut();
            if !on {
                active.take();
                ui.set_running(false);
                ui.set_connected(false);
                ui.set_client_config("".into());
                ui.set_error("".into());
            } else if active.is_none() {
                match Server::start() {
                    Ok(server) => {
                        let config = json!({
                            "type":"http", "url":format!("http://{}/mcp",server.address),
                            "headers":{"Authorization":format!("Bearer {}",server.token)}
                        });
                        ui.set_client_config(config.to_string().into());
                        ui.set_error("".into());
                        ui.set_running(true);
                        *active = Some(Live {
                            server,
                            loads: Default::default(),
                        });
                    }
                    Err(_) => ui.set_error(tr!("Could not start the local MCP listener.").into()),
                }
            }
        });
    }
    let window = app.as_weak();
    let polling = Timer::default();
    polling.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let mut active = active.borrow_mut();
        let Some(live) = active.as_mut() else { return };
        if let Some(app) = window.upgrade() {
            let ui = app.global::<LiveMcpUi>();
            ui.set_connected(live.server.connected());
        }
        let Ok((action, deadline, reply)) = live.server.requests.try_recv() else {
            return;
        };
        if Instant::now() >= deadline {
            return;
        }
        let result = live.call(action, &browser, &engine, &registry);
        let _ = reply.try_send(result);
    });
    polling
}

impl Live {
    fn call(
        &mut self,
        action: Action,
        browser: &RefCell<Browser>,
        engine: &AudioEngine,
        registry: &ControlRegistry,
    ) -> ToolResult {
        match action {
            Action::State => {
                let loaded = engine.loaded_tracks();
                // Keep the loaded-slot read guard through the status snapshot:
                // publication writes the slot before marking its receipt complete.
                let tracks = loaded.read().map_err(|_| "Deck state unavailable")?;
                let decks:Vec<_>=(0..NUM_DECKS).map(|deck| {
                    let group=deck_group(deck);
                    let value=|key|registry.get(&group,key).map_or(0.0,|c|c.get());
                    let last_load=engine.stopped_load_status(deck);
                    let pending=last_load.is_some_and(|(_,state,_)| !state.terminal());
                    let ready=!pending && loader::asked(deck).is_none() && value("track_loaded")>0.0
                        && tracks[deck].as_ref().and_then(|t|t.audio.as_ref()).is_some_and(|a|a.is_complete());
                    let duration=value("duration");
                    let load=last_load.map(|(id,state,preparation_active)| json!({"track_id":id,"status":state.label(),"preparation_active":preparation_active}));
                    json!({"deck":deck+1,"track_id":tracks[deck].as_ref().map(|t|t.id),
                        "playing":value("play")>0.0,"ready":ready,
                        "cue_seconds":ready.then(||value("cue_point")),
                        "position_seconds":ready.then(||value("playposition")*duration),"load":load})
                }).collect();
                Ok(json!({"decks":decks}))
            }
            Action::Load { deck, track_id } => {
                if self
                    .loads
                    .get(deck)
                    .ok_or("Unknown deck")?
                    .as_ref()
                    .is_some_and(|receipt| !receipt.state().terminal())
                {
                    return Err("The deck already has a pending MCP load.".into());
                }
                let track = browser
                    .try_borrow()
                    .map_err(|_| "The library is busy")?
                    .track_by_id(track_id)
                    .cloned()
                    .ok_or("Unknown library track ID.")?;
                let receipt = engine.load_track_stopped(deck, track)?;
                self.loads[deck] = Some(receipt);
                Ok(json!({"deck":deck+1,"track_id":track_id,"status":"pending"}))
            }
        }
    }
}
