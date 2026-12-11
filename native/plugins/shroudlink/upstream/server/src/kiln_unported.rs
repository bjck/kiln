// SPDX-License-Identifier: MIT
//! kiln: Kiln's own (not upstream's). The parts of shroudlink 0.9.0 that Kiln's build leaves out for now:
//! attributes, loot, movement, death (HostApi v9-v11), component fields by name (v11) and raising game events (v15,
//! `raise_event`, which writes records into the game's event queues). Upstream binds them with
//! byte patterns, struct offsets and a reflection table compiled into the core (`attributes.rs`, `loot.rs`,
//! `movement.rs`, `death.rs`, `fields.rs`, `component_fields.tsv`, common's `movement.rs`, `game_events.rs`
//! `append_raised`); Kiln's build takes every
//! game value from Kiln's sigdb or kiln.types instead (docs/kiln/sigport.md, "game values"), and these are not ported
//! there yet. Until they are, Kiln's build keeps the HostApi table the same size and order, so mods built against
//! shroudlink 0.9.0's SDK load, and each of these functions answers the way upstream's does when its feature is off:
//! false, 0 or nothing changed. Upstream's standalone build (no `kiln` feature) is unchanged.
//!
//! Only Ascension uses them among shroudlink's own mods; chestsort, assistants, storage, meter and gemforge do not.

use crate::hooks::Feature;

/// The features Kiln's build does not install, each turned off with [`REASON`].
pub const FEATURES: &[Feature] = &[Feature::Attributes, Feature::Loot, Feature::Movement, Feature::Death];

/// Why, in `kiln/state/shroudlink.json`, `shroudlink_hooks.txt` and the log.
pub const REASON: &str = "not in Kiln's build yet: shroudlink 0.9.0 binds it with game values Kiln's sigdb and kiln.types do not have yet";

/// Whether Kiln's build leaves this feature out.
pub fn left_out(feature: Feature) -> bool {
    FEATURES.contains(&feature)
}

pub mod attributes {
    pub unsafe extern "C" fn api_attribute(_entity: u32, _id: u32, _out: *mut f64) -> bool {
        false
    }

    pub unsafe extern "C" fn api_set_attribute(_entity: u32, _id: u32, _value: f64) -> bool {
        false
    }
}

pub mod loot {
    pub unsafe extern "C" fn api_set_loot_boost(_min_level: f64, _add_levels: f64, _rarity: *const f64) -> bool {
        false
    }
}

pub mod movement {
    pub unsafe extern "C" fn api_set_movement(_player: u32, _extra_jumps: u32, _extra_updrafts: u32) -> bool {
        false
    }

    pub unsafe extern "C" fn api_set_updraft_recharge(_player: u32, _seconds: f32) -> bool {
        false
    }
}

pub mod death {
    pub unsafe extern "C" fn api_set_death_guard(_entity: u32, _health: f32) -> bool {
        false
    }

    /// No guard is ever set, as upstream answers for an entity without one.
    pub unsafe extern "C" fn api_death_guard(_entity: u32) -> f32 {
        0.0
    }
}

// kiln: game_events.rs has the stub of `api_raise_event` (the HostApi table names it there).

pub mod fields {
    pub unsafe extern "C" fn api_read_field(_entity: u32, _component: *const u8, _component_len: usize, _path: *const u8, _path_len: usize, _out: *mut u8, _cap: usize) -> usize {
        0
    }

    pub unsafe extern "C" fn api_write_field(_entity: u32, _component: *const u8, _component_len: usize, _path: *const u8, _path_len: usize, _data: *const u8, _len: usize) -> bool {
        false
    }

    pub unsafe extern "C" fn api_field_offset(_component: *const u8, _component_len: usize, _stored: usize, _path: *const u8, _path_len: usize, _offset: *mut u32, _size: *mut u32) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_out_features_answer_like_upstream_with_the_feature_off() {
        unsafe {
            let mut value = 7.0;
            assert!(!attributes::api_attribute(1, 2, &mut value));
            assert_eq!(value, 7.0, "nothing written");
            assert!(!attributes::api_set_attribute(1, 2, 3.0));
            assert!(!loot::api_set_loot_boost(50.0, 3.0, std::ptr::null()));
            assert!(!movement::api_set_movement(1, 0, 2));
            assert!(!movement::api_set_updraft_recharge(1, 5.0));
            assert!(!death::api_set_death_guard(1, 0.5));
            assert_eq!(death::api_death_guard(1), 0.0);
            let (mut offset, mut size) = (9u32, 9u32);
            assert!(!fields::api_field_offset(b"Actor".as_ptr(), 5, 3832, b"currentAbilityMask".as_ptr(), 18, &mut offset, &mut size));
            assert_eq!((offset, size), (9, 9), "nothing written");
            assert_eq!(fields::api_read_field(1, b"Actor".as_ptr(), 5, b"x".as_ptr(), 1, std::ptr::null_mut(), 0), 0);
            assert!(!fields::api_write_field(1, b"Actor".as_ptr(), 5, b"x".as_ptr(), 1, std::ptr::null(), 0));
        }
        assert!(FEATURES.iter().all(|&f| left_out(f)));
        assert!(!left_out(Feature::Items) && !left_out(Feature::Inventory));
    }
}
