//! Slice B2: salvage materials and which salvage goes on what
//! (`Salvage.cs`, §4.2.2 names, §4.2.3 tables).
//!
//! Stub: the signatures slice A calls; the bodies are B2's.

use crate::game::GameObject;

/// `Salvage.GetFromWorldObject(wo).MaterialName`: the material's name
/// (`Unkown` for an unknown id).
#[must_use]
pub fn material_name(object: &GameObject) -> String {
    let _ = object;
    "Unkown".to_owned()
}

/// `Salvage.GetName`: a salvage bag's name
/// (`{Material} {UsesRemaining} [w{round(wk,2)}]`).
#[must_use]
pub fn bag_name(object: &GameObject) -> String {
    object.name.clone()
}

/// `Salvage.IsImbueSalvage`: any imbue material.
#[must_use]
pub fn is_imbue_salvage(object: &GameObject) -> bool {
    let _ = object;
    false
}

/// `Salvage.IsWeaponImbueSalvage`.
#[must_use]
pub fn is_weapon_imbue_salvage(object: &GameObject) -> bool {
    let _ = object;
    false
}

/// `Salvage.IsAbleToApplyToMeleeWeapon`.
#[must_use]
pub fn is_able_to_apply_to_melee_weapon(object: &GameObject) -> bool {
    let _ = object;
    false
}

/// `Salvage.IsAbleToApplyToMissileWeapon`.
#[must_use]
pub fn is_able_to_apply_to_missile_weapon(object: &GameObject) -> bool {
    let _ = object;
    false
}

/// `Salvage.IsAbleToApplyToAnyMagicWeapon`.
#[must_use]
pub fn is_able_to_apply_to_any_magic_weapon(object: &GameObject) -> bool {
    let _ = object;
    false
}

/// `Salvage.IsAbleToApplyToArmor`.
#[must_use]
pub fn is_able_to_apply_to_armor(object: &GameObject) -> bool {
    let _ = object;
    false
}

/// `Salvage.IsAbleToApplyToJewelry`.
#[must_use]
pub fn is_able_to_apply_to_jewelry(object: &GameObject) -> bool {
    let _ = object;
    false
}
