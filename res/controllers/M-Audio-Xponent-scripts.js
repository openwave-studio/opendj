// M-Audio Torq Xponent, written for openDJ. The MIDI messages are the ones
// Mixxx's two old Xponent mappings used (Luca Franceschini and Juan Pedro
// Bolívar Puente).
//
// Only what the mapping's rows can't say is here: the scratch wheels, the
// TRANSFORM buttons and the X and − buttons' brake and spinback.

var MAudioXponent = {};

// The wheel sends about 384 steps a turn.
MAudioXponent.wheelSteps = 384;
// Wheel steps for one line of the library with SHIFT.
MAudioXponent.browseSteps = 12;

MAudioXponent.init = function() {
    MAudioXponent.browsed = 0;
    MAudioXponent.punched = {};
};

MAudioXponent.shutdown = function() {};

MAudioXponent._deck = function(group) {
    return parseInt(group.substring(8, 9), 10);
};

// Touching the wheel's top scratches. The mapping only sends the touch
// here while the deck's TOUCH button is lit; letting go always comes.
MAudioXponent.touch = function(_channel, _control, value, status, group) {
    var deck = MAudioXponent._deck(group);
    var down = (status & 0xF0) === 0x90 && value > 0;
    if (down) {
        var alpha = 1.0 / 8;
        engine.scratchEnable(deck, MAudioXponent.wheelSteps, 33 + 1 / 3, alpha, alpha / 32);
    } else {
        engine.scratchDisable(deck);
    }
};

// 64 is still, 65 one step forward, 63 one step back.
MAudioXponent.wheel = function(_channel, _control, value, _status, group) {
    var deck = MAudioXponent._deck(group);
    var steps = value - 64;
    if (engine.isScratching(deck)) {
        engine.scratchTick(deck, steps);
    } else {
        engine.setValue(group, "jog", steps / 8);
    }
};

// SHIFT + the wheel moves through the library.
MAudioXponent.browse = function(_channel, _control, value) {
    MAudioXponent.browsed += value - 64;
    while (Math.abs(MAudioXponent.browsed) >= MAudioXponent.browseSteps) {
        var step = MAudioXponent.browsed > 0 ? 1 : -1;
        engine.setValue("[Browse]", "move", step);
        MAudioXponent.browsed -= step * MAudioXponent.browseSteps;
    }
};

// TRANSFORM: while held with the crossfader on the other deck's side, the
// crossfader goes to the middle so this deck is heard too.
MAudioXponent.punch = function(_channel, _control, value, status, group) {
    var deck = MAudioXponent._deck(group);
    var down = (status & 0xF0) === 0x90 && value > 0;
    if (down) {
        var pos = engine.getValue("[Master]", "crossfader");
        var away = deck === 1 ? pos > 0.9 : pos < -0.9;
        if (away && MAudioXponent.punched[deck] === undefined) {
            MAudioXponent.punched[deck] = pos;
            engine.setValue("[Master]", "crossfader", 0);
        }
    } else if (MAudioXponent.punched[deck] !== undefined) {
        engine.setValue("[Master]", "crossfader", MAudioXponent.punched[deck]);
        delete MAudioXponent.punched[deck];
    }
};

MAudioXponent.brake = function(_channel, _control, value, status, group) {
    engine.brake(MAudioXponent._deck(group), (status & 0xF0) === 0x90 && value > 0);
};

MAudioXponent.spinback = function(_channel, _control, value, status, group) {
    engine.spinback(MAudioXponent._deck(group), (status & 0xF0) === 0x90 && value > 0);
};
