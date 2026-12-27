//! Generic input profiles: which Flash key each 3DS button sends.
//!
//! This module is platform-independent (no `ctru` or `ruffle_core`
//! types) so the mapping logic can be unit-tested on a host
//! (`cargo test -p ruffle_3ds`). `app.rs` translates HID `KeyPad`
//! bits into [`PadButton`]s, asks the active profile for the set of
//! [`FlashKey`]s that should be down, and diffs it against the previous
//! frame. Tracking state per `FlashKey` (not per physical button) means
//! two buttons mapped to the same key (e.g. D-Pad up + Circle Pad up)
//! hold it until both are released, and two independent axes (Circle
//! Pad = WASD, face buttons = arrow keys) can be held in opposite
//! directions at the same time.
//!
//! Profiles are generic keyboard layouts, never per-game branches:
//!
//! | Profile          | Left axis (D-Pad / Circle Pad) | Face buttons (A/B/X/Y)   | L / R        | START |
//! |------------------|--------------------------------|--------------------------|--------------|-------|
//! | Classic          | Arrow keys                     | Enter / Esc / X / Y      | Shift / Ctrl | Enter |
//! | Arrows + Space   | Arrow keys                     | Space / Z / Enter / Esc  | Shift / Ctrl | Enter |
//! | WASD + Space     | WASD                           | Space / Z / Enter / Esc  | Shift / Ctrl | Enter |
//! | Dual WASD+Arrows | WASD                           | Arrow keys (diamond)     | Space / E    | P     |
//! | Dual Arrows+WASD | Arrow keys                     | WASD (diamond)           | Space / E    | P     |
//! | Mouse            | D-Pad arrows, Circle Pad aims  | Space / Space / Z / Enter| Shift / Ctrl | Esc   |
//!
//! Face-button diamond: X = up, B = down, Y = left, A = right, matching
//! the physical layout, so the right thumb is the second axis while the
//! left thumb stays on the Circle Pad / D-Pad. (D-Pad and Circle Pad are
//! both under the left thumb, so they cannot be the two simultaneous
//! axes; in the dual profiles the D-Pad mirrors the Circle Pad axis for
//! precise movement when the second axis is not needed.)
//!
//! SELECT is not part of any profile: the frontend reserves it for
//! leaving cursor (mouse) mode, and SELECT+START returns to the file
//! list. That is why no profile maps SELECT to Escape; Escape is on B
//! (Classic), Y (Arrows/WASD + Space), or START (Mouse), and the dual
//! profiles use P for pause instead.

/// A Flash keyboard key a profile can send. `app.rs` turns this into
/// a `ruffle_core` key descriptor; keeping the enum local is what
/// makes this module host-testable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlashKey {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Escape,
    Space,
    Shift,
    Control,
    A,
    D,
    E,
    P,
    S,
    W,
    X,
    Y,
    Z,
}

/// A physical 3DS button that a profile can map. SELECT and touch are
/// frontend controls (cursor mode), not profile inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadButton {
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    CPadUp,
    CPadDown,
    CPadLeft,
    CPadRight,
    A,
    B,
    X,
    Y,
    L,
    R,
    Start,
}

pub const ALL_PAD_BUTTONS: [PadButton; 15] = [
    PadButton::DPadUp,
    PadButton::DPadDown,
    PadButton::DPadLeft,
    PadButton::DPadRight,
    PadButton::CPadUp,
    PadButton::CPadDown,
    PadButton::CPadLeft,
    PadButton::CPadRight,
    PadButton::A,
    PadButton::B,
    PadButton::X,
    PadButton::Y,
    PadButton::L,
    PadButton::R,
    PadButton::Start,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputProfile {
    /// Pre-#21 mapping, kept as the default so existing games and
    /// muscle memory do not change under the user.
    #[default]
    Classic,
    ArrowsSpace,
    WasdSpace,
    DualWasdArrows,
    DualArrowsWasd,
    Mouse,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    fn arrow(self) -> FlashKey {
        match self {
            Direction::Up => FlashKey::Up,
            Direction::Down => FlashKey::Down,
            Direction::Left => FlashKey::Left,
            Direction::Right => FlashKey::Right,
        }
    }

    fn wasd(self) -> FlashKey {
        match self {
            Direction::Up => FlashKey::W,
            Direction::Down => FlashKey::S,
            Direction::Left => FlashKey::A,
            Direction::Right => FlashKey::D,
        }
    }
}

/// Direction of a D-Pad / Circle Pad button, if it is one.
fn pad_direction(button: PadButton) -> Option<Direction> {
    Some(match button {
        PadButton::DPadUp | PadButton::CPadUp => Direction::Up,
        PadButton::DPadDown | PadButton::CPadDown => Direction::Down,
        PadButton::DPadLeft | PadButton::CPadLeft => Direction::Left,
        PadButton::DPadRight | PadButton::CPadRight => Direction::Right,
        _ => return None,
    })
}

/// Direction of a face button in diamond layout (X up, B down, Y left,
/// A right), if it is one.
fn face_direction(button: PadButton) -> Option<Direction> {
    Some(match button {
        PadButton::X => Direction::Up,
        PadButton::B => Direction::Down,
        PadButton::Y => Direction::Left,
        PadButton::A => Direction::Right,
        _ => return None,
    })
}

impl InputProfile {
    /// Next profile in cycle order (wraps around).
    pub fn next_profile(self) -> Self {
        match self {
            InputProfile::Classic => InputProfile::ArrowsSpace,
            InputProfile::ArrowsSpace => InputProfile::WasdSpace,
            InputProfile::WasdSpace => InputProfile::DualWasdArrows,
            InputProfile::DualWasdArrows => InputProfile::DualArrowsWasd,
            InputProfile::DualArrowsWasd => InputProfile::Mouse,
            InputProfile::Mouse => InputProfile::Classic,
        }
    }

    /// Short name for the bottom screen, with cycle position.
    pub fn name(self) -> &'static str {
        match self {
            InputProfile::Classic => "Profile 1/6: Classic",
            InputProfile::ArrowsSpace => "Profile 2/6: Arrows + Space",
            InputProfile::WasdSpace => "Profile 3/6: WASD + Space",
            InputProfile::DualWasdArrows => "Profile 4/6: Dual WASD+Arrows",
            InputProfile::DualArrowsWasd => "Profile 5/6: Dual Arrows+WASD",
            InputProfile::Mouse => "Profile 6/6: Mouse",
        }
    }

    /// One-line mapping summary for the bottom screen (<= ~46 chars at
    /// the 11px UI font so it fits the 320px-wide screen).
    pub fn summary(self) -> &'static str {
        match self {
            InputProfile::Classic => "Pad:Arrows A:Enter B:Esc X/Y L:Shift R:Ctrl",
            InputProfile::ArrowsSpace => "Pad:Arrows A:Space B:Z X:Enter Y:Esc L:Shift",
            InputProfile::WasdSpace => "Pad:WASD A:Space B:Z X:Enter Y:Esc L:Shift",
            InputProfile::DualWasdArrows => "Pad:WASD ABXY:Arrows L:Space R:E START:P",
            InputProfile::DualArrowsWasd => "Pad:Arrows ABXY:WASD L:Space R:E START:P",
            InputProfile::Mouse => "A/R:click B:Space X:Z Y:Enter DPad:Arrows",
        }
    }

    /// Flash key for one physical button in this profile, or `None`
    /// when the button is a pointer control in this profile (Circle
    /// Pad aiming in Mouse; the caller also suppresses click buttons
    /// in cursor mode for every profile).
    pub fn key_for(self, button: PadButton) -> Option<FlashKey> {
        match self {
            InputProfile::Classic => {
                if let Some(dir) = pad_direction(button) {
                    return Some(dir.arrow());
                }
                Some(match button {
                    PadButton::A | PadButton::Start => FlashKey::Enter,
                    PadButton::B => FlashKey::Escape,
                    PadButton::X => FlashKey::X,
                    PadButton::Y => FlashKey::Y,
                    PadButton::L => FlashKey::Shift,
                    PadButton::R => FlashKey::Control,
                    _ => return None,
                })
            }
            InputProfile::ArrowsSpace | InputProfile::WasdSpace => {
                if let Some(dir) = pad_direction(button) {
                    return Some(if self == InputProfile::ArrowsSpace {
                        dir.arrow()
                    } else {
                        dir.wasd()
                    });
                }
                Some(match button {
                    PadButton::A => FlashKey::Space,
                    PadButton::B => FlashKey::Z,
                    PadButton::X | PadButton::Start => FlashKey::Enter,
                    PadButton::Y => FlashKey::Escape,
                    PadButton::L => FlashKey::Shift,
                    PadButton::R => FlashKey::Control,
                    _ => return None,
                })
            }
            InputProfile::DualWasdArrows | InputProfile::DualArrowsWasd => {
                let wasd_on_pad = self == InputProfile::DualWasdArrows;
                if let Some(dir) = pad_direction(button) {
                    return Some(if wasd_on_pad { dir.wasd() } else { dir.arrow() });
                }
                if let Some(dir) = face_direction(button) {
                    return Some(if wasd_on_pad { dir.arrow() } else { dir.wasd() });
                }
                Some(match button {
                    PadButton::L => FlashKey::Space,
                    PadButton::R => FlashKey::E,
                    PadButton::Start => FlashKey::P,
                    _ => return None,
                })
            }
            InputProfile::Mouse => {
                // Circle Pad aims the cursor; only the D-Pad sends keys.
                if matches!(
                    button,
                    PadButton::DPadUp
                        | PadButton::DPadDown
                        | PadButton::DPadLeft
                        | PadButton::DPadRight
                ) {
                    return pad_direction(button).map(Direction::arrow);
                }
                Some(match button {
                    // A is click in cursor mode (suppressed by the
                    // caller there); B keeps Space reachable while
                    // aiming. Both map to Space outside cursor mode.
                    PadButton::A | PadButton::B => FlashKey::Space,
                    PadButton::X => FlashKey::Z,
                    PadButton::Y => FlashKey::Enter,
                    PadButton::L => FlashKey::Shift,
                    PadButton::R => FlashKey::Control,
                    PadButton::Start => FlashKey::Escape,
                    _ => return None,
                })
            }
        }
    }

    /// Set of Flash keys that should be down for the given held
    /// buttons. Duplicates (two buttons, same key) collapse to one
    /// entry, which is what makes per-key release tracking correct.
    pub fn keys_for(self, held: impl IntoIterator<Item = PadButton>) -> KeysDown {
        let mut keys = KeysDown::default();
        for button in held {
            if let Some(key) = self.key_for(button) {
                keys.insert(key);
            }
        }
        keys
    }
}

/// Small deduplicated set of currently-down Flash keys. At most one
/// entry per physical button, so a fixed array is enough.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeysDown {
    keys: [Option<FlashKey>; ALL_PAD_BUTTONS.len()],
    len: usize,
}

impl KeysDown {
    fn insert(&mut self, key: FlashKey) {
        if !self.contains(key) && self.len < self.keys.len() {
            self.keys[self.len] = Some(key);
            self.len += 1;
        }
    }

    pub fn contains(&self, key: FlashKey) -> bool {
        self.keys[..self.len].contains(&Some(key))
    }

    pub fn iter(&self) -> impl Iterator<Item = FlashKey> + '_ {
        self.keys[..self.len].iter().filter_map(|key| *key)
    }
}

/// Text character a desktop keyboard would also report for this key
/// (`TextInput`), if any. AS2 `keyPress "<Space>"` / `keyPress "z"`
/// button handlers only fire from text input, not from key-down alone,
/// so printable mapped keys send both, exactly like the desktop
/// frontend. Non-printable keys (arrows, Enter, Escape, modifiers)
/// return `None`; Enter/Escape keyPress handlers fire from key-down.
pub fn text_for(key: FlashKey) -> Option<char> {
    Some(match key {
        FlashKey::Space => ' ',
        FlashKey::A => 'a',
        FlashKey::D => 'd',
        FlashKey::E => 'e',
        FlashKey::P => 'p',
        FlashKey::S => 's',
        FlashKey::W => 'w',
        FlashKey::X => 'x',
        FlashKey::Y => 'y',
        FlashKey::Z => 'z',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_matches_pre_profile_mapping() {
        let p = InputProfile::Classic;
        assert_eq!(p.key_for(PadButton::DPadUp), Some(FlashKey::Up));
        assert_eq!(p.key_for(PadButton::CPadLeft), Some(FlashKey::Left));
        assert_eq!(p.key_for(PadButton::A), Some(FlashKey::Enter));
        assert_eq!(p.key_for(PadButton::B), Some(FlashKey::Escape));
        assert_eq!(p.key_for(PadButton::X), Some(FlashKey::X));
        assert_eq!(p.key_for(PadButton::Y), Some(FlashKey::Y));
        assert_eq!(p.key_for(PadButton::L), Some(FlashKey::Shift));
        assert_eq!(p.key_for(PadButton::R), Some(FlashKey::Control));
        assert_eq!(p.key_for(PadButton::Start), Some(FlashKey::Enter));
    }

    #[test]
    fn space_and_z_reachable_outside_classic() {
        for p in [
            InputProfile::ArrowsSpace,
            InputProfile::WasdSpace,
            InputProfile::Mouse,
        ] {
            let keys = p.keys_for(ALL_PAD_BUTTONS);
            assert!(keys.contains(FlashKey::Space), "{p:?} has no Space");
            assert!(keys.contains(FlashKey::Z), "{p:?} has no Z");
        }
        // Dual profiles trade Z for the second axis + E; Space stays.
        for p in [InputProfile::DualWasdArrows, InputProfile::DualArrowsWasd] {
            assert!(p.keys_for(ALL_PAD_BUTTONS).contains(FlashKey::Space));
            assert!(p.keys_for(ALL_PAD_BUTTONS).contains(FlashKey::E));
            assert!(p.keys_for(ALL_PAD_BUTTONS).contains(FlashKey::P));
        }
    }

    #[test]
    fn dual_axes_are_simultaneous_and_opposite() {
        // Move left (Circle Pad = A) while aiming right (A button =
        // Right arrow), plus Space on L: all three held at once.
        let keys = InputProfile::DualWasdArrows.keys_for([
            PadButton::CPadLeft,
            PadButton::A,
            PadButton::L,
        ]);
        assert!(keys.contains(FlashKey::A));
        assert!(keys.contains(FlashKey::Right));
        assert!(keys.contains(FlashKey::Space));
        assert_eq!(keys.iter().count(), 3);

        // Swapped: move right (Circle Pad = Right) while aiming left
        // (Y button = A).
        let keys = InputProfile::DualArrowsWasd
            .keys_for([PadButton::CPadRight, PadButton::Y]);
        assert!(keys.contains(FlashKey::Right));
        assert!(keys.contains(FlashKey::A));
    }

    #[test]
    fn duplicate_buttons_collapse_to_one_key() {
        // D-Pad up + Circle Pad up both mean Up in Classic; the set
        // holds it once, so releasing one button keeps it down.
        let keys = InputProfile::Classic
            .keys_for([PadButton::DPadUp, PadButton::CPadUp]);
        assert_eq!(keys.iter().collect::<Vec<_>>(), vec![FlashKey::Up]);
    }

    #[test]
    fn mouse_profile_leaves_circle_pad_to_cursor() {
        let p = InputProfile::Mouse;
        assert_eq!(p.key_for(PadButton::CPadUp), None);
        assert_eq!(p.key_for(PadButton::DPadUp), Some(FlashKey::Up));
        assert_eq!(p.key_for(PadButton::B), Some(FlashKey::Space));
    }

    #[test]
    fn cycle_visits_every_profile_and_wraps() {
        let mut seen = Vec::new();
        let mut p = InputProfile::default();
        for _ in 0..6 {
            seen.push(p);
            p = p.next_profile();
        }
        assert_eq!(p, InputProfile::Classic);
        for profile in [
            InputProfile::Classic,
            InputProfile::ArrowsSpace,
            InputProfile::WasdSpace,
            InputProfile::DualWasdArrows,
            InputProfile::DualArrowsWasd,
            InputProfile::Mouse,
        ] {
            assert!(seen.contains(&profile));
        }
    }

    #[test]
    fn summaries_fit_bottom_screen() {
        for profile in [
            InputProfile::Classic,
            InputProfile::ArrowsSpace,
            InputProfile::WasdSpace,
            InputProfile::DualWasdArrows,
            InputProfile::DualArrowsWasd,
            InputProfile::Mouse,
        ] {
            assert!(
                profile.summary().len() <= 46,
                "{profile:?} summary too long: {}",
                profile.summary()
            );
            assert!(profile.name().len() <= 32);
        }
    }

    #[test]
    fn printable_keys_have_text_non_printable_do_not() {
        assert_eq!(text_for(FlashKey::Space), Some(' '));
        assert_eq!(text_for(FlashKey::Z), Some('z'));
        assert_eq!(text_for(FlashKey::W), Some('w'));
        assert_eq!(text_for(FlashKey::Up), None);
        assert_eq!(text_for(FlashKey::Enter), None);
        assert_eq!(text_for(FlashKey::Escape), None);
        assert_eq!(text_for(FlashKey::Shift), None);
    }
}
