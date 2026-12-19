// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Guitar Pro's sound (RSE) → the built-in guitar's pickup.
//!
//! Guitar Pro 7 and 8 store the pickup selector as one number counted from the neck
//! (`Pickups/OverloudPosition`); Guitar Pro 6 as the pickups that sound (`Pickups/Pickup id`,
//! one or two, counted from the neck). Which guitar the number belongs to comes from the sound
//! bank: a Stratocaster ("Strat-Guitar") has three single coils on a five-way switch, the
//! other electric guitars ("Classic-Guitar", a Les Paul–style guitar) two humbuckers on a
//! three-way switch. That the numbers count from the neck is inferred (a listener heard
//! "Classic-Guitar" setting 2 as the bridge pickup, ADR 0005), not documented:
//! `knowledge/gp-rse-sound.md`.

use model::{GpSound, Pickup};

/// The highest pickup setting (the bridge pickup of a five-way switch). Higher numbers are no
/// setting; the document couldn't store 255 either (#636).
pub const MAX_SETTING: u8 = 4;

/// Guitar Pro 6's pickups (indices counted from the neck, one or two of them) as the pickup
/// setting of Guitar Pro 7: one pickup `p` is setting `2p`, two neighbours `p` and `q` are
/// `p + q`. On a guitar with three pickups that gives 0 neck, 1 neck + middle, 2 middle, 3
/// middle + bridge, 4 bridge; with two pickups 0 neck, 1 both, 2 bridge.
pub fn setting_from_gp6(pickups: &[i64]) -> Option<u8> {
    let sounding: Vec<i64> = pickups.iter().copied().filter(|&p| p >= 0).collect();
    let setting = match sounding[..] {
        [p] => 2 * p,
        [p, q] => p + q,
        _ => return None,
    };
    u8::try_from(setting).ok().filter(|&s| s <= MAX_SETTING)
}

/// The pickup of the built-in guitar engine for a track's Guitar Pro sound, or `None` to
/// leave it to the engine's default: for acoustic and unknown instruments, for basses with a
/// single pickup, and for a setting the engine has no match for (two humbuckers together).
pub fn pickup(sound: &GpSound, bass: bool) -> Option<Pickup> {
    let setting = sound.pickup_setting?;
    let bank = sound.soundbank.as_str();
    if bass {
        // The basses seen in files ("Sting-Bass", "Pre-Bass") have one pickup.
        if bank == "Sting-Bass" || bank == "Pre-Bass" || !sound.category.contains("Bass") {
            return None;
        }
        return match setting {
            0 => Some(Pickup::NeckSingleCoil),
            1 => None,
            _ => Some(Pickup::BridgeSingleCoil),
        };
    }
    if bank.contains("Strat") {
        return Some(match setting {
            0 => Pickup::NeckSingleCoil,
            1 => Pickup::NeckMiddle,
            2 => Pickup::MiddleSingleCoil,
            3 => Pickup::BridgeMiddle,
            _ => Pickup::BridgeSingleCoil,
        });
    }
    let humbuckers = matches!(bank, "Classic-Guitar" | "Baritone-Guitar")
        || !is_acoustic(bank) && sound.category.contains("Electric Guitars");
    if !humbuckers {
        return None;
    }
    match setting {
        0 => Some(Pickup::NeckHumbucker),
        1 => None,
        _ => Some(Pickup::BridgeHumbucker),
    }
}

/// Sound banks of acoustic instruments, whatever the track calls itself.
fn is_acoustic(bank: &str) -> bool {
    ["Steel", "Nylon", "Banjo", "Ukulele", "Mandolin"]
        .iter()
        .any(|word| bank.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(bank: &str, category: &str, setting: u8) -> GpSound {
        GpSound {
            soundbank: bank.into(),
            category: category.into(),
            pickup_setting: Some(setting),
            ..GpSound::default()
        }
    }

    #[test]
    fn strat_settings_count_from_the_neck() {
        let strat = |s| pickup(&sound("Strat-Guitar", "", s), false);
        assert_eq!(strat(0), Some(Pickup::NeckSingleCoil));
        assert_eq!(strat(1), Some(Pickup::NeckMiddle));
        assert_eq!(strat(2), Some(Pickup::MiddleSingleCoil));
        assert_eq!(strat(3), Some(Pickup::BridgeMiddle));
        assert_eq!(strat(4), Some(Pickup::BridgeSingleCoil));
    }

    #[test]
    fn humbucker_guitars_and_the_rest() {
        let classic = |s| pickup(&sound("Classic-Guitar", "", s), false);
        assert_eq!(classic(0), Some(Pickup::NeckHumbucker));
        assert_eq!(classic(1), None);
        assert_eq!(classic(2), Some(Pickup::BridgeHumbucker));
        // An unknown electric guitar is taken for a humbucker guitar.
        let other = sound("New-Guitar", "Stringed/Electric Guitars/Clean Guitar", 0);
        assert_eq!(pickup(&other, false), Some(Pickup::NeckHumbucker));
        // Acoustic sound banks have no magnetic pickup, even on an "electric guitar" track.
        let steel = sound("D-Steel", "Stringed/Electric Guitars/Clean Guitar", 2);
        assert_eq!(pickup(&steel, false), None);
        // Single-pickup basses keep the engine's default.
        assert_eq!(
            pickup(&sound("Sting-Bass", "Stringed/Basses/Crunch Bass", 2), true),
            None
        );
        let mut none = sound("Strat-Guitar", "", 0);
        none.pickup_setting = None;
        assert_eq!(pickup(&none, false), None);
    }

    #[test]
    fn gp6_pickups_become_settings() {
        assert_eq!(setting_from_gp6(&[1, -1]), Some(2));
        assert_eq!(setting_from_gp6(&[0, -1]), Some(0));
        assert_eq!(setting_from_gp6(&[1, 2]), Some(3));
        assert_eq!(setting_from_gp6(&[2, -1]), Some(4));
        assert_eq!(setting_from_gp6(&[-1, -1]), None);
        assert_eq!(setting_from_gp6(&[3, -1]), None);
    }
}
