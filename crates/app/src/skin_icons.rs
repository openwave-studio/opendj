//! A skin's own icons (add-skin-assets 2.1): each window's `Icons` global
//! gets the skin's picture for every name it replaces, and the built-in one
//! back for every name it doesn't. Icons stay one colour: places colour
//! them with their theme token, so a skin's icons follow its scheme.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::Icons;

#[derive(Default)]
struct State {
    /// The skin icons in use, as given (name, SVG), to skip unchanged work.
    given: Vec<(String, Vec<u8>)>,
    /// The skin's pictures in use, by name.
    current: HashMap<String, slint::Image>,
    /// The built-in picture of every name a skin has ever replaced, kept
    /// from before the first change so it can be put back.
    builtin: HashMap<&'static str, slint::Image>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Uses these skin icons (`[]` for none) on the main window's `Icons`.
pub fn set(icons: &Icons, given: &[(String, Vec<u8>)]) {
    let changed = STATE.with_borrow_mut(|s| {
        if s.given == given {
            return false;
        }
        s.given = given.to_vec();
        s.current.clear();
        for (name, svg) in given {
            let Some(&known) = opendj_skin::ICON_NAMES.iter().find(|n| *n == name) else {
                continue;
            };
            match slint::Image::load_from_svg_data(svg) {
                Ok(image) => {
                    s.builtin.entry(known).or_insert_with(|| {
                        opendj_skin::get_icon!(icons, known).unwrap_or_default()
                    });
                    s.current.insert(name.clone(), image);
                }
                Err(e) => eprintln!(
                    "skins: icons/{name}.svg can't be drawn ({e:?}); the built-in icon stays"
                ),
            }
        }
        true
    });
    if changed {
        paint(icons);
    }
}

/// Gives a window's `Icons` the pictures in use: the skin's, and the
/// built-in ones for names a skin replaced before.
pub fn paint(icons: &Icons) {
    STATE.with_borrow(|s| {
        for (name, builtin) in &s.builtin {
            let image = s.current.get(*name).unwrap_or(builtin).clone();
            opendj_skin::set_icon!(icons, *name, image);
        }
    });
}
