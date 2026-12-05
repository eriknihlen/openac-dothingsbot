//! Salvage materials and which salvage goes on what (`Salvage.cs`, §4.2.2
//! names, §4.2.3 tables), and the order salvages are applied in
//! (`ItemBundle.SetItemTargets`' sort).
//!
//! Every set test requires object class Salvage, as the original's did.

use std::cmp::Ordering;

use crate::game::{DoubleKey, GameObject, LongKey, ObjectClass};
use crate::util;

/// The material ids (`Material`), as the game numbers them.
#[allow(missing_docs)]
pub mod material {
    pub const CERAMIC: i32 = 1;
    pub const PORCELAIN: i32 = 2;
    pub const CLOTH: i32 = 3;
    pub const LINEN: i32 = 4;
    pub const SATIN: i32 = 5;
    pub const SILK: i32 = 6;
    pub const VELVET: i32 = 7;
    pub const WOOL: i32 = 8;
    pub const GEM: i32 = 9;
    pub const AGATE: i32 = 10;
    pub const AMBER: i32 = 11;
    pub const AMETHYST: i32 = 12;
    pub const AQUAMARINE: i32 = 13;
    pub const AZURITE: i32 = 14;
    pub const BLACK_GARNET: i32 = 15;
    pub const BLACK_OPAL: i32 = 16;
    pub const BLOODSTONE: i32 = 17;
    pub const CARNELIAN: i32 = 18;
    pub const CITRINE: i32 = 19;
    pub const DIAMOND: i32 = 20;
    pub const EMERALD: i32 = 21;
    pub const FIRE_OPAL: i32 = 22;
    pub const GREEN_GARNET: i32 = 23;
    pub const GREEN_JADE: i32 = 24;
    pub const HEMATITE: i32 = 25;
    pub const IMPERIAL_TOPAZ: i32 = 26;
    pub const JET: i32 = 27;
    pub const LAPIS_LAZULI: i32 = 28;
    pub const LAVENDER_JADE: i32 = 29;
    pub const MALACHITE: i32 = 30;
    pub const MOONSTONE: i32 = 31;
    pub const ONYX: i32 = 32;
    pub const OPAL: i32 = 33;
    pub const PERIDOT: i32 = 34;
    pub const RED_GARNET: i32 = 35;
    pub const RED_JADE: i32 = 36;
    pub const ROSE_QUARTZ: i32 = 37;
    pub const RUBY: i32 = 38;
    pub const SAPPHIRE: i32 = 39;
    pub const SMOKY_QUARTZ: i32 = 40;
    pub const SUNSTONE: i32 = 41;
    pub const TIGER_EYE: i32 = 42;
    pub const TOURMALINE: i32 = 43;
    pub const TURQUOISE: i32 = 44;
    pub const WHITE_JADE: i32 = 45;
    pub const WHITE_QUARTZ: i32 = 46;
    pub const WHITE_SAPPHIRE: i32 = 47;
    pub const YELLOW_GARNET: i32 = 48;
    pub const YELLOW_TOPAZ: i32 = 49;
    pub const ZIRCON: i32 = 50;
    pub const IVORY: i32 = 51;
    pub const LEATHER: i32 = 52;
    pub const DILLO_HIDE: i32 = 53;
    pub const GROMNIE_HIDE: i32 = 54;
    pub const REEDSHARK_HIDE: i32 = 55;
    pub const METAL: i32 = 56;
    pub const BRASS: i32 = 57;
    pub const BRONZE: i32 = 58;
    pub const COPPER: i32 = 59;
    pub const GOLD: i32 = 60;
    pub const IRON: i32 = 61;
    pub const PYREAL: i32 = 62;
    pub const SILVER: i32 = 63;
    pub const STEEL: i32 = 64;
    pub const STONE: i32 = 65;
    pub const ALABASTER: i32 = 66;
    pub const GRANITE: i32 = 67;
    pub const MARBLE: i32 = 68;
    pub const OBSIDIAN: i32 = 69;
    pub const SANDSTONE: i32 = 70;
    pub const SERPENTINE: i32 = 71;
    pub const WOOD: i32 = 72;
    pub const EBONY: i32 = 73;
    pub const MAHOGANY: i32 = 74;
    pub const OAK: i32 = 75;
    pub const PINE: i32 = 76;
    pub const TEAK: i32 = 77;
}

use material::*;

/// `TinkerType`: the material's tinkering kind (read only by dead code in
/// the original; kept with the table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TinkerType {
    /// `Unknown`.
    Unknown,
    /// `Weapon`.
    Weapon,
}

/// The name table (`Salvage.GetFromWorldObject`): name and tinker kind of
/// a material id; `Unkown` (sic) for any other id.
#[must_use]
pub fn material_data(id: i32) -> (&'static str, TinkerType) {
    use TinkerType::{Unknown as U, Weapon as W};
    match id {
        1 => ("Ceramic", U),
        2 => ("Porcelain", U),
        3 => ("Cloth", U),
        4 => ("Linen", U),
        5 => ("Satin", U),
        6 => ("Silk", U),
        7 => ("Velvet", W),
        8 => ("Wool", U),
        9 => ("Gem", U),
        10 => ("Agate", U),
        11 => ("Amber", U),
        12 => ("Amethyst", U),
        13 => ("Aquamarine", W),
        14 => ("Azurite", U),
        15 => ("Black Garnet", W),
        16 => ("Black Opal", W),
        17 => ("Bloodstone", U),
        18 => ("Carnelian", U),
        19 => ("Citrine", U),
        20 => ("Diamond", U),
        21 => ("Emerald", W),
        22 => ("Fire Opal", W),
        23 => ("Green Garnet", U),
        24 => ("Green Jade", U),
        25 => ("Hematite", U),
        26 => ("Imperial Topaz", W),
        27 => ("Jet", W),
        28 => ("Lapis Lazuli", U),
        29 => ("Lavender Jade", U),
        30 => ("Malachite", U),
        31 => ("Moonstone", U),
        32 => ("Onyx", U),
        33 => ("Opal", U),
        34 => ("Peridot", U),
        35 => ("Red Garnet", W),
        36 => ("Red Jade", U),
        37 => ("Rose Quartz", U),
        38 => ("Ruby", U),
        39 => ("Sapphire", U),
        40 => ("Smoky Quartz", U),
        41 => ("Sunstone", W),
        42 => ("Tiger Eye", U),
        43 => ("Tourmaline", U),
        44 => ("Turquoise", U),
        45 => ("White Jade", U),
        46 => ("White Quartz", U),
        47 => ("White Sapphire", W),
        48 => ("Yellow Garnet", U),
        49 => ("Yellow Topaz", U),
        50 => ("Zircon", U),
        51 => ("Ivory", U),
        52 => ("Leather", U),
        53 => ("Dillo Hide", U),
        54 => ("Gromnie Hide", U),
        55 => ("Reed Shark Hide", U),
        56 => ("Metal", U),
        57 => ("Brass", W),
        58 => ("Bronze", U),
        59 => ("Copper", U),
        60 => ("Gold", U),
        61 => ("Iron", W),
        62 => ("Pyreal", U),
        63 => ("Silver", U),
        64 => ("Steel", U),
        65 => ("Stone", U),
        66 => ("Alabaster", U),
        67 => ("Granite", W),
        68 => ("Marble", U),
        69 => ("Obsidian", U),
        70 => ("Sandstone", U),
        71 => ("Serpentine", U),
        72 => ("Wood", U),
        73 => ("Ebony", U),
        74 => ("Mahogany", W),
        75 => ("Oak", W),
        76 => ("Pine", U),
        77 => ("Teak", U),
        _ => ("Unkown", U),
    }
}

fn material_of(object: &GameObject) -> i32 {
    object.long(LongKey::Material, 0)
}

fn is_salvage(object: &GameObject) -> bool {
    object.object_class == ObjectClass::Salvage
}

/// `Salvage.GetFromWorldObject(wo).MaterialName`: the material's name
/// (`Unkown` for an unknown id).
#[must_use]
pub fn material_name(object: &GameObject) -> String {
    material_data(material_of(object)).0.to_owned()
}

/// `Math.Round(wk * 100) / 100` printed as .NET prints a double.
#[must_use]
pub fn workmanship_text(workmanship: f64) -> String {
    util::double_g(util::round_half_even(workmanship * 100.0) / 100.0)
}

/// `Salvage.GetName`: a salvage bag's name
/// (`{Material} {UsesRemaining} [w{round(wk,2)}]`).
#[must_use]
pub fn bag_name(object: &GameObject) -> String {
    format!(
        "{} {} [w{}]",
        material_name(object),
        object.long(LongKey::UsesRemaining, 0),
        workmanship_text(object.double(DoubleKey::SalvageWorkmanship, 0.0))
    )
}

/// `Salvage.IsWeaponImbueSalvage`.
#[must_use]
pub fn is_weapon_imbue_salvage(object: &GameObject) -> bool {
    is_salvage(object)
        && matches!(
            material_of(object),
            JET | EMERALD
                | IMPERIAL_TOPAZ
                | BLACK_GARNET
                | AQUAMARINE
                | RED_GARNET
                | WHITE_SAPPHIRE
                | BLACK_OPAL
                | FIRE_OPAL
                | SUNSTONE
        )
}

/// `Salvage.IsMagicWeaponImbueSalvage`: the weapon imbues but Sunstone.
#[must_use]
pub fn is_magic_weapon_imbue_salvage(object: &GameObject) -> bool {
    is_salvage(object)
        && matches!(
            material_of(object),
            JET | EMERALD
                | IMPERIAL_TOPAZ
                | BLACK_GARNET
                | AQUAMARINE
                | RED_GARNET
                | WHITE_SAPPHIRE
                | BLACK_OPAL
                | FIRE_OPAL
        )
}

/// `Salvage.IsArmorImbueSalvage`.
#[must_use]
pub fn is_armor_imbue_salvage(object: &GameObject) -> bool {
    is_salvage(object)
        && matches!(
            material_of(object),
            ALABASTER | PERIDOT | YELLOW_TOPAZ | ZIRCON
        )
}

/// `Salvage.IsJewelryImbueSalvage`.
#[must_use]
pub fn is_jewelry_imbue_salvage(object: &GameObject) -> bool {
    is_salvage(object)
        && matches!(
            material_of(object),
            MALACHITE
                | LAVENDER_JADE
                | LAPIS_LAZULI
                | HEMATITE
                | AZURITE
                | AGATE
                | CARNELIAN
                | CITRINE
                | BLOODSTONE
                | ROSE_QUARTZ
                | RED_JADE
                | SMOKY_QUARTZ
        )
}

/// `Salvage.IsImbueSalvage`: any imbue material.
#[must_use]
pub fn is_imbue_salvage(object: &GameObject) -> bool {
    is_magic_weapon_imbue_salvage(object)
        || is_weapon_imbue_salvage(object)
        || is_armor_imbue_salvage(object)
        || is_jewelry_imbue_salvage(object)
}

/// `Salvage.IsAbleToApplyToAnyTreasureGeneratedItem`.
#[must_use]
pub fn is_able_to_apply_to_any_treasure_generated_item(object: &GameObject) -> bool {
    is_salvage(object)
        && matches!(
            material_of(object),
            LINEN
                | GOLD
                | EBONY
                | COPPER
                | SATIN
                | PORCELAIN
                | MOONSTONE
                | PINE
                | TEAK
                | SILVER
                | LEATHER
                | IVORY
                | SANDSTONE
                | SILK
        )
}

/// `Salvage.IsAbleToApplyToArmor`.
#[must_use]
pub fn is_able_to_apply_to_armor(object: &GameObject) -> bool {
    if !is_salvage(object) {
        return false;
    }
    if is_able_to_apply_to_any_treasure_generated_item(object) || is_armor_imbue_salvage(object) {
        return true;
    }
    matches!(
        material_of(object),
        ALABASTER | CERAMIC | BRONZE | DILLO_HIDE | REEDSHARK_HIDE | MARBLE | STEEL | WOOL
    )
}

/// `Salvage.IsAbleToApplyToJewelry`.
#[must_use]
pub fn is_able_to_apply_to_jewelry(object: &GameObject) -> bool {
    is_salvage(object)
        && (is_able_to_apply_to_any_treasure_generated_item(object)
            || is_jewelry_imbue_salvage(object))
}

/// `Salvage.IsAbleToApplyToAnyMagicWeapon` (wand, staff, orb).
#[must_use]
pub fn is_able_to_apply_to_any_magic_weapon(object: &GameObject) -> bool {
    if !is_salvage(object) {
        return false;
    }
    if is_magic_weapon_imbue_salvage(object)
        || is_able_to_apply_to_any_treasure_generated_item(object)
    {
        return true;
    }
    matches!(material_of(object), OPAL | GREEN_GARNET | BRASS)
}

/// `Salvage.IsAbleToApplyToAnyWeapon`.
#[must_use]
pub fn is_able_to_apply_to_any_weapon(object: &GameObject) -> bool {
    if !is_salvage(object) {
        return false;
    }
    if is_weapon_imbue_salvage(object) || is_able_to_apply_to_any_treasure_generated_item(object) {
        return true;
    }
    material_of(object) == BRASS
}

/// `Salvage.IsAbleToApplyToMeleeOrMissleWeapon`.
#[must_use]
pub fn is_able_to_apply_to_melee_or_missile_weapon(object: &GameObject) -> bool {
    if !is_salvage(object) {
        return false;
    }
    if is_able_to_apply_to_any_weapon(object) {
        return true;
    }
    matches!(material_of(object), OAK | SUNSTONE | BRASS)
}

/// `Salvage.IsAbleToApplyToMeleeWeapon`.
#[must_use]
pub fn is_able_to_apply_to_melee_weapon(object: &GameObject) -> bool {
    if !is_salvage(object) {
        return false;
    }
    if is_able_to_apply_to_any_weapon(object) || is_able_to_apply_to_melee_or_missile_weapon(object)
    {
        return true;
    }
    matches!(material_of(object), GRANITE | IRON | VELVET | BRASS)
}

/// `Salvage.IsAbleToApplyToMissileWeapon`.
#[must_use]
pub fn is_able_to_apply_to_missile_weapon(object: &GameObject) -> bool {
    if !is_salvage(object) {
        return false;
    }
    if is_able_to_apply_to_any_weapon(object) || is_able_to_apply_to_melee_or_missile_weapon(object)
    {
        return true;
    }
    matches!(material_of(object), MAHOGANY | BRASS)
}

/// `SetItemTargets`' comparison: imbue salvage first (two imbues equal),
/// the others by ascending salvage workmanship (`double.CompareTo`).
#[must_use]
pub fn compare_application_order(a: &GameObject, b: &GameObject) -> Ordering {
    match (is_imbue_salvage(a), is_imbue_salvage(b)) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => a
            .double(DoubleKey::SalvageWorkmanship, 0.0)
            .total_cmp(&b.double(DoubleKey::SalvageWorkmanship, 0.0)),
    }
}

/// Sorts the salvages into application order as the original's
/// `List<T>.Sort(Comparison<T>)` did: the .NET Framework's quicksort
/// (median of three, not stable), so salvages of equal workmanship come
/// out in the order the original gave them, which is not their list order.
pub fn sort_application_order(salvages: &mut [GameObject]) {
    dotnet_sort(salvages, &compare_application_order);
}

/// The .NET Framework's `ArraySortHelper<T>` quicksort (the one used when
/// the process does not target .NET 4.5 behaviour, as a Decal plugin's
/// host does not): median of three, the pivot held by value.
pub fn dotnet_sort<T: Clone>(keys: &mut [T], compare: &dyn Fn(&T, &T) -> Ordering) {
    if keys.len() < 2 {
        return;
    }
    let right = isize::try_from(keys.len()).unwrap_or(isize::MAX) - 1;
    quick_sort(keys, 0, right, compare, 32);
}

#[allow(clippy::cast_sign_loss)]
fn swap_if_greater<T>(keys: &mut [T], compare: &dyn Fn(&T, &T) -> Ordering, a: isize, b: isize) {
    if a != b && compare(&keys[a as usize], &keys[b as usize]) == Ordering::Greater {
        keys.swap(a as usize, b as usize);
    }
}

#[allow(clippy::cast_sign_loss)]
fn quick_sort<T: Clone>(
    keys: &mut [T],
    mut left: isize,
    mut right: isize,
    compare: &dyn Fn(&T, &T) -> Ordering,
    mut depth_limit: i32,
) {
    loop {
        if depth_limit == 0 {
            // The heap sort fallback needs 32 levels of bad pivots; a tinker
            // holds at most 10 salvages.
            keys[left as usize..=right as usize].sort_by(|a, b| compare(a, b));
            return;
        }
        let mut i = left;
        let mut j = right;
        let middle = i + ((j - i) >> 1);
        swap_if_greater(keys, compare, i, middle);
        swap_if_greater(keys, compare, i, j);
        swap_if_greater(keys, compare, middle, j);
        let x = keys[middle as usize].clone();
        loop {
            while compare(&keys[i as usize], &x) == Ordering::Less {
                i += 1;
            }
            while compare(&x, &keys[j as usize]) == Ordering::Less {
                j -= 1;
            }
            if i > j {
                break;
            }
            if i < j {
                keys.swap(i as usize, j as usize);
            }
            i += 1;
            j -= 1;
            if i > j {
                break;
            }
        }
        depth_limit -= 1;
        if j - left <= right - i {
            if left < j {
                quick_sort(keys, left, j, compare, depth_limit);
            }
            left = i;
        } else {
            if i < right {
                quick_sort(keys, i, right, compare, depth_limit);
            }
            right = j;
        }
        if left >= right {
            return;
        }
    }
}
