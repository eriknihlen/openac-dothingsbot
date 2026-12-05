//! Spell families, spell choice, refresh checks, mana and stamina recovery
//! and the rare timer (`Spells.cs`, §4.1.1, §4.1.3, §4.1.4).
//!
//! Spells are the game's spell table entries ([`Spell`]); the character's
//! spellbook, skills, vitals and enchantments come through [`Ctx::game`].
//! Every echo the original wrote from here is kept, word for word.

use crate::bot::Ctx;
use crate::game::{Enchantment, GameObject, Spell, char_property, skill};
use crate::util;

/// A spell family (`SpellClass`): the spell table's family number.
pub type Family = i32;

/// `Spells.SpellClass`: every family a profile can name, in declaration
/// order (`Enum.GetValues` order), with its enum name.
pub const FAMILIES: [(&str, Family); 70] = [
    ("UNKNOWN", 0),
    ("STRENGTH", 1),
    ("ENDURANCE", 3),
    ("QUICKNESS", 5),
    ("COORDINATION", 7),
    ("FOCUS", 9),
    ("WILLPOWER", 11),
    ("LIGHT_WEAPON_MASTERY", 17),
    ("MISSILE_WEAPON_MASTERY", 19),
    ("FINESSE_WEAPON_MASTERY", 23),
    ("HEAVY_WEAPON_MASTERY", 31),
    ("INVULNERABILITY", 37),
    ("IMPREGNABILITY", 39),
    ("MAGIC_RESISTANCE", 41),
    ("CREATURE_ENCHANTMENT_MASTERY", 43),
    ("ITEM_ENCHANTMENT_MASTERY", 45),
    ("LIFE_MAGIC_MASTERY", 47),
    ("WAR_MAGIC_MASTERY", 49),
    ("MANA_CONVERSION_MASTERY", 51),
    ("ARCANE_ENLIGHTENMENT", 53),
    ("ARMOR_TINKERING_EXPERTISE", 55),
    ("ITEM_TINKERING_EXPERTISE", 57),
    ("MAGIC_ITEM_TINKERING_EXPERTISE", 59),
    ("WEAPON_TINKERING_EXPERTISE", 61),
    ("MONSTER_ATTUNEMENT", 63),
    ("DECEPTION_MASTERY", 65),
    ("HEALING_MASTERY", 67),
    ("JUMPING_MASTERY", 69),
    ("LEADERSHIP_MASTERY", 71),
    ("LOCKPICK_MASTERY", 73),
    ("FEALTY", 75),
    ("SPRINT", 77),
    ("REGENERATION", 93),
    ("REJUVENATION", 95),
    ("MANA_RENEWAL", 97),
    ("ACID_PROTECTION", 101),
    ("BLUDGEONING_PROTECTION", 103),
    ("COLD_PROTECTION", 105),
    ("LIGHTNING_PROTECTION", 107),
    ("FIRE_PROTECTION", 109),
    ("PIERCING_PROTECTION", 111),
    ("BLADE_PROTECTION", 113),
    ("ARMOR", 115),
    ("AURA_OF_HEART_SEEKER", 152),
    ("AURA_OF_BLOOD_DRINKER", 154),
    ("AURA_OF_DEFENDER", 156),
    ("AURA_OF_SWIFT_KILLER", 158),
    ("IMPENETRABILITY", 160),
    ("ACID_BANE", 162),
    ("BLUDGEON_BANE", 164),
    ("FROST_BANE", 166),
    ("LIGHTNING_BANE", 168),
    ("FLAME_BANE", 170),
    ("PIERCING_BANE", 172),
    ("BLADE_BANE", 174),
    ("AURA_OF_HERMETIC_LINK", 195),
    ("PERSON_ATTUNEMENT", 205),
    ("COOKING_MASTERY", 216),
    ("FLETCHING_MASTERY", 218),
    ("ALCHEMY_MASTERY", 221),
    ("ARCANUM_SALVAGING", 435),
    ("TWO_HANDED_COMBAT_MASTERY", 593),
    ("VOID_MAGIC_MASTERY", 645),
    ("DIRTY_FIGHTING_MASTERY", 665),
    ("DUAL_WIELD_MASTERY", 668),
    ("RECKLESSNESS_MASTERY", 671),
    ("SHIELD_MASTERY", 674),
    ("SNEAK_ATTACK_MASTERY", 677),
    ("AURA_OF_SPIRIT_DRINKER", 695),
    ("SUMMONING_MASTERY", 696),
];

/// Named families, for readability where the original names them.
#[allow(missing_docs)]
pub mod family {
    use super::Family;
    pub const UNKNOWN: Family = 0;
    pub const STRENGTH: Family = 1;
    pub const ENDURANCE: Family = 3;
    pub const QUICKNESS: Family = 5;
    pub const COORDINATION: Family = 7;
    pub const FOCUS: Family = 9;
    pub const WILLPOWER: Family = 11;
    pub const LIGHT_WEAPON_MASTERY: Family = 17;
    pub const MISSILE_WEAPON_MASTERY: Family = 19;
    pub const FINESSE_WEAPON_MASTERY: Family = 23;
    pub const HEAVY_WEAPON_MASTERY: Family = 31;
    pub const INVULNERABILITY: Family = 37;
    pub const IMPREGNABILITY: Family = 39;
    pub const MAGIC_RESISTANCE: Family = 41;
    pub const CREATURE_ENCHANTMENT_MASTERY: Family = 43;
    pub const ITEM_ENCHANTMENT_MASTERY: Family = 45;
    pub const LIFE_MAGIC_MASTERY: Family = 47;
    pub const WAR_MAGIC_MASTERY: Family = 49;
    pub const ARCANE_ENLIGHTENMENT: Family = 53;
    pub const ARMOR_TINKERING_EXPERTISE: Family = 55;
    pub const ITEM_TINKERING_EXPERTISE: Family = 57;
    pub const MAGIC_ITEM_TINKERING_EXPERTISE: Family = 59;
    pub const WEAPON_TINKERING_EXPERTISE: Family = 61;
    pub const DECEPTION_MASTERY: Family = 65;
    pub const HEALING_MASTERY: Family = 67;
    pub const LEADERSHIP_MASTERY: Family = 71;
    pub const LOCKPICK_MASTERY: Family = 73;
    pub const FEALTY: Family = 75;
    pub const SPRINT: Family = 77;
    pub const REGENERATION: Family = 93;
    pub const REJUVENATION: Family = 95;
    pub const MANA_RENEWAL: Family = 97;
    pub const ACID_PROTECTION: Family = 101;
    pub const BLUDGEONING_PROTECTION: Family = 103;
    pub const COLD_PROTECTION: Family = 105;
    pub const LIGHTNING_PROTECTION: Family = 107;
    pub const FIRE_PROTECTION: Family = 109;
    pub const PIERCING_PROTECTION: Family = 111;
    pub const BLADE_PROTECTION: Family = 113;
    pub const ARMOR: Family = 115;
    pub const AURA_OF_HEART_SEEKER: Family = 152;
    pub const AURA_OF_BLOOD_DRINKER: Family = 154;
    pub const AURA_OF_DEFENDER: Family = 156;
    pub const AURA_OF_SWIFT_KILLER: Family = 158;
    pub const IMPENETRABILITY: Family = 160;
    pub const ACID_BANE: Family = 162;
    pub const BLUDGEON_BANE: Family = 164;
    pub const FROST_BANE: Family = 166;
    pub const LIGHTNING_BANE: Family = 168;
    pub const FLAME_BANE: Family = 170;
    pub const PIERCING_BANE: Family = 172;
    pub const BLADE_BANE: Family = 174;
    pub const AURA_OF_HERMETIC_LINK: Family = 195;
    pub const COOKING_MASTERY: Family = 216;
    pub const FLETCHING_MASTERY: Family = 218;
    pub const ALCHEMY_MASTERY: Family = 221;
    pub const ARCANUM_SALVAGING: Family = 435;
    pub const TWO_HANDED_COMBAT_MASTERY: Family = 593;
    pub const VOID_MAGIC_MASTERY: Family = 645;
    pub const DIRTY_FIGHTING_MASTERY: Family = 665;
    pub const DUAL_WIELD_MASTERY: Family = 668;
    pub const RECKLESSNESS_MASTERY: Family = 671;
    pub const SHIELD_MASTERY: Family = 674;
    pub const SNEAK_ATTACK_MASTERY: Family = 677;
    pub const AURA_OF_SPIRIT_DRINKER: Family = 695;
    pub const SUMMONING_MASTERY: Family = 696;
}

/// Every family with its enum name, in declaration order.
pub fn all_families() -> impl Iterator<Item = (&'static str, Family)> {
    FAMILIES.iter().copied()
}

/// The enum name of a family, none for a number the enum does not name.
#[must_use]
pub fn family_name(family: Family) -> Option<&'static str> {
    all_families().find(|(_, f)| *f == family).map(|(n, _)| n)
}

/// `family.ToString()`: the enum name, or the number for an undefined
/// value (as .NET prints one).
#[must_use]
pub fn family_to_string(family: Family) -> String {
    family_name(family).map_or_else(|| family.to_string(), str::to_owned)
}

/// `Enum.Parse(typeof(SpellClass), text)`: an enum name (exact case),
/// several names separated by commas (their values or-ed, as .NET does for
/// any enum), or an integer (any value, defined or not). Surrounding
/// spaces are ignored. None where .NET throws.
#[must_use]
pub fn parse_family(text: &str) -> Option<Family> {
    let text = text.trim();
    let first = text.chars().next()?;
    if first.is_ascii_digit() || first == '-' || first == '+' {
        return text.parse::<i32>().ok();
    }
    let mut value = 0;
    for part in text.split(',') {
        let part = part.trim();
        let (_, f) = all_families().find(|(n, _)| *n == part)?;
        value |= f;
    }
    Some(value)
}

/// The profile editor's `FriendlyName`: the enum name's words, each with
/// its first letter kept and the rest lower-cased (`Heavy Weapon
/// Mastery`). An undefined value is its number.
#[must_use]
pub fn friendly_name(family: Family) -> String {
    family_to_string(family)
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(c) => format!("{c}{}", chars.as_str().to_lowercase()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The profile editor's `UnFriendlyName`: spaces to `_`, upper-cased.
#[must_use]
pub fn unfriendly_name(friendly: &str) -> String {
    friendly.replace(' ', "_").to_uppercase()
}

/// The single-family profile's name (`Buffs.LoadProfiles`):
/// `lower(name)` without `_`, `mastery` and `expertise`, trimmed.
#[must_use]
pub fn single_profile_name(enum_name: &str) -> String {
    enum_name
        .to_lowercase()
        .replace('_', "")
        .replace("mastery", "")
        .replace("expertise", "")
        .trim()
        .to_owned()
}

/// `MANA_RECOVERY_SPELLS`.
pub const MANA_RECOVERY_SPELLS: [&str; 8] = [
    "Stamina to Mana Self I",
    "Stamina to Mana Self II",
    "Stamina to Mana Self III",
    "Stamina to Mana Self IV",
    "Stamina to Mana Self V",
    "Stamina to Mana Self VI",
    "Meditative Trance",
    "Incantation of Stamina to Mana Self",
];

/// `STAMINA_RECOVERY_SPELLS`.
pub const STAMINA_RECOVERY_SPELLS: [&str; 8] = [
    "Revitalize Self I",
    "Revitalize Self II",
    "Revitalize Self III",
    "Revitalize Self IV",
    "Revitalize Self V",
    "Revitalize Self VI",
    "Robustification",
    "Incantation of Revitalize Self",
];

/// Spell schools, as [`Spell::school`] numbers them.
pub mod school {
    /// War Magic.
    pub const WAR: i32 = 1;
    /// Life Magic.
    pub const LIFE: i32 = 2;
    /// Item Enchantment.
    pub const ITEM: i32 = 3;
    /// Creature Enchantment.
    pub const CREATURE: i32 = 4;
    /// Void Magic.
    pub const VOID: i32 = 5;
}

/// The school's name as Decal's `SpellSchool.ToString()` gave it.
#[must_use]
pub fn school_name(school: i32) -> &'static str {
    match school {
        school::WAR => "War Magic",
        school::LIFE => "Life Magic",
        school::ITEM => "Item Enchantment",
        school::CREATURE => "Creature Enchantment",
        school::VOID => "Void Magic",
        _ => "",
    }
}

/// `GetSpellLevel`: ` I`…` VIII` at the end give 1…8; a name starting
/// `Incantation ` or `Aura of Incantation ` is 8; anything else 7. (The
/// original cached it by name; the answer depends on the name only.)
#[must_use]
pub fn spell_level(spell: &Spell) -> i32 {
    let name = spell.name.as_str();
    let mut level = 7;
    for (suffix, l) in [
        (" I", 1),
        (" II", 2),
        (" III", 3),
        (" IV", 4),
        (" V", 5),
        (" VI", 6),
        (" VII", 7),
        (" VIII", 8),
    ] {
        if name.ends_with(suffix) {
            level = l;
        }
    }
    if name.starts_with("Incantation ") || name.starts_with("Aura of Incantation ") {
        level = 8;
    }
    level
}

/// `HasScarabsFor`: one scarab of the spell's level.
fn has_scarabs_for(cx: &mut Ctx<'_>, spell: &Spell) -> bool {
    let scarab = match spell_level(spell) {
        1 => "Lead Scarab",
        2 => "Iron Scarab",
        3 => "Copper Scarab",
        4 => "Silver Scarab",
        5 => "Gold Scarab",
        6 => "Pyreal Scarab",
        7 => "Platinum Scarab",
        8 => "Mana Scarab",
        _ => "",
    };
    util::get_item_count(cx.game, scarab) > 0
}

/// `HasFociFor`: the school's focus in the main pack or a side pack,
/// unless the character has the school's infused augmentation.
fn has_foci_for(cx: &mut Ctx<'_>, school: i32) -> bool {
    let (foci, infused) = match school {
        school::CREATURE => (
            "Foci of Enchantment",
            Some(char_property::AUGMENTATION_INFUSED_CREATURE_MAGIC),
        ),
        school::LIFE => (
            "Foci of Verdancy",
            Some(char_property::AUGMENTATION_INFUSED_LIFE_MAGIC),
        ),
        school::ITEM => (
            "Foci of Artifice",
            Some(char_property::AUGMENTATION_INFUSED_ITEM_MAGIC),
        ),
        school::WAR => (
            "Foci of Strife",
            Some(char_property::AUGMENTATION_INFUSED_WAR_MAGIC),
        ),
        school::VOID => ("Foci of Shadow", None),
        _ => ("Unknown", None),
    };
    if let Some(property) = infused
        && cx.game.character_int_property(property) == Some(1)
    {
        return true;
    }
    let me = cx.my_id();
    util::has_item(cx.game, me, foci)
}

/// `HasComponents`: the focus (or augmentation), a Prismatic Taper and the
/// level's scarab.
pub fn has_components(cx: &mut Ctx<'_>, spell: &Spell) -> bool {
    if !has_foci_for(cx, spell.school) {
        return false;
    }
    if util::get_item_count(cx.game, "Prismatic Taper") == 0 {
        return false;
    }
    has_scarabs_for(cx, spell)
}

/// `HasSkillToCast`: the school's skill trained and its buffed level at
/// least the difficulty less 10 (schools without a skill check: Void and
/// any other pass with skill 0).
fn has_skill_to_cast(cx: &mut Ctx<'_>, spell: &Spell) -> bool {
    let skill_id = match spell.school {
        school::CREATURE => Some(skill::CREATURE_ENCHANTMENT),
        school::LIFE => Some(skill::LIFE_MAGIC),
        school::ITEM => Some(skill::ITEM_ENCHANTMENT),
        school::WAR => Some(skill::WAR_MAGIC),
        _ => None,
    };
    let mut current = 0;
    if let Some(id) = skill_id {
        if !cx.game.skill_known(id) {
            return false;
        }
        current = cx.game.effective_skill(id);
    }
    current >= spell.difficulty.wrapping_sub(10)
}

/// `CanCast`: known, skill enough, components carried.
pub fn can_cast(cx: &mut Ctx<'_>, spell: &Spell) -> bool {
    if !cx.game.is_spell_known(spell.id) {
        return false;
    }
    if !has_skill_to_cast(cx, spell) {
        return false;
    }
    has_components(cx, spell)
}

/// `GetBestKnownSpellByClass(family, isSelf, levelLimit)`: over the
/// spellbook, self (untargeted) or other spells, no fellowship spells,
/// the family, level at most `level_limit` and castable; the highest
/// difficulty wins, the first found on a tie.
pub fn best_known_spell_by_class(
    cx: &mut Ctx<'_>,
    family: Family,
    is_self: bool,
    level_limit: i32,
) -> Option<Spell> {
    let mut best: Option<Spell> = None;
    for id in cx.game.spellbook() {
        let Some(spell) = cx.game.spell(id) else {
            continue;
        };
        if is_self != spell.is_untargeted || spell.is_fellowship {
            continue;
        }
        if spell.family == family && spell_level(&spell) <= level_limit && can_cast(cx, &spell) {
            match &best {
                Some(b) if spell.difficulty <= b.difficulty => {}
                _ => best = Some(spell),
            }
        }
    }
    best
}

/// The level limit of a self spell (`levelLimit = 999`).
pub const NO_LEVEL_LIMIT: i32 = 999;

/// `GetExampleSpellByClass`: the family's lowest-difficulty spell in the
/// whole table (the first found on a tie); the profile editor's icon and
/// school of a family.
pub fn example_spell_by_class(cx: &mut Ctx<'_>, family: Family) -> Option<Spell> {
    let mut example: Option<Spell> = None;
    for spell in cx.game.all_spells() {
        if spell.family != family {
            continue;
        }
        match &example {
            Some(e) if spell.difficulty >= e.difficulty => {}
            _ => example = Some(spell),
        }
    }
    example
}

/// `GetNameFromId`.
pub fn name_from_id(cx: &mut Ctx<'_>, id: i32) -> Option<String> {
    cx.game.spell(id).map(|s| s.name)
}

/// `GetIdFromName`: 0 when the table has no such spell.
pub fn id_from_name(cx: &mut Ctx<'_>, name: Option<&str>) -> i32 {
    // A missing name (the original's null) finds nothing.
    name.and_then(|n| cx.game.spell_by_name(n))
        .map_or(0, |s| s.id)
}

/// `DoesSpellNeedRefresh(spellName)`: not in the spellbook → echo
/// `I don't know this spell: {name} ({id})`, no. Otherwise the first
/// active enchantment of that exact spell (item-granted ones, duration -1,
/// skipped) decides: yes when it has less than `BuffRefreshTime` minutes
/// left. None active: yes.
///
/// `name` is `None` where the original passed null (a family it knows no
/// spell for); the table finds no such spell, so it echoes with an empty
/// name and id 0.
pub fn does_spell_need_refresh(cx: &mut Ctx<'_>, name: Option<&str>) -> bool {
    let id = id_from_name(cx, name);
    if !cx.game.is_spell_known(id) {
        cx.echo(&format!(
            "I don't know this spell: {} ({id})",
            name.unwrap_or_default()
        ));
        return false;
    }
    let refresh_minutes = *cx.bot.config.v.bot.buff_refresh_time.get();
    for enchantment in cx.game.enchantments() {
        let enchantment_name = name_from_id(cx, enchantment.spell_id);
        if is_item_granted(&enchantment) {
            continue;
        }
        if enchantment_name.as_deref() == name {
            return enchantment.seconds_remaining < f64::from(refresh_minutes) * 60.0;
        }
    }
    true
}

/// Decal's `Duration == -1`: an item's spell, which does not run out.
fn is_item_granted(enchantment: &Enchantment) -> bool {
    enchantment.duration == -1.0
}

/// `DoesAnySpellNeedRefresh(List<SpellClass>)`: any family's best known
/// self spell needs refreshing (families with no castable spell are
/// ignored).
pub fn does_any_spell_need_refresh(cx: &mut Ctx<'_>, families: &[Family]) -> bool {
    for &family in families {
        let Some(spell) = best_known_spell_by_class(cx, family, true, NO_LEVEL_LIMIT) else {
            continue;
        };
        if does_spell_need_refresh(cx, Some(&spell.name)) {
            return true;
        }
    }
    false
}

/// `GetBestKnownSpellFrom(names)`: the castable spell of the list with the
/// highest difficulty (the first on a tie); a name the table lacks echoes
/// `Could not find spell: {name}`.
fn best_known_spell_from(cx: &mut Ctx<'_>, names: &[&str]) -> Option<Spell> {
    let mut best: Option<Spell> = None;
    for name in names {
        let Some(spell) = cx.game.spell_by_name(name) else {
            cx.echo(&format!("Could not find spell: {name}"));
            continue;
        };
        if can_cast(cx, &spell)
            && best
                .as_ref()
                .is_none_or(|b| spell.difficulty > b.difficulty)
        {
            best = Some(spell);
        }
    }
    best
}

/// `GetBestStaminaRecoverySpell`.
pub fn best_stamina_recovery_spell(cx: &mut Ctx<'_>) -> Option<Spell> {
    best_known_spell_from(cx, &STAMINA_RECOVERY_SPELLS)
}

/// `GetBestManaRecoverySpell`.
pub fn best_mana_recovery_spell(cx: &mut Ctx<'_>) -> Option<Spell> {
    best_known_spell_from(cx, &MANA_RECOVERY_SPELLS)
}

/// The exception the original threw when it had no recovery spell to cast
/// (`spell.Id` of null): its message.
pub const NO_RECOVERY_SPELL: &str = "Object reference not set to an instance of an object.";

/// `current < max × (percent / 100f)`, in single precision as the original.
#[allow(clippy::cast_precision_loss)]
fn below(current: i32, max: i32, percent: i32) -> bool {
    (current as f32) < (max as f32) * (percent as f32 / 100f32)
}

/// `EnsureEnoughStamina(readyToCast)`: true when stamina is at least
/// `GetStaminaAt` % of full. Otherwise, when ready, casts the best stamina
/// recovery spell on itself; false. `Err` where the original threw (no
/// castable recovery spell): the caller logs it and stops this think, as
/// the original's exception did.
///
/// # Errors
/// No castable recovery spell.
pub fn try_ensure_enough_stamina(cx: &mut Ctx<'_>, ready_to_cast: bool) -> Result<bool, String> {
    let vitals = cx.game.vitals();
    let percent = *cx.bot.config.v.buff_bot.get_stamina_at.get();
    if below(vitals.stamina, vitals.max_stamina, percent) {
        if !ready_to_cast {
            return Ok(false);
        }
        let spell = best_stamina_recovery_spell(cx).ok_or_else(|| NO_RECOVERY_SPELL.to_owned())?;
        let me = cx.my_id();
        cx.game.cast(spell.id, me);
        return Ok(false);
    }
    Ok(true)
}

/// `EnsureEnoughMana(readyToCast)`: as [`try_ensure_enough_stamina`] with
/// `GetManaAt` and the stamina-to-mana spells.
///
/// # Errors
/// No castable recovery spell.
pub fn try_ensure_enough_mana(cx: &mut Ctx<'_>, ready_to_cast: bool) -> Result<bool, String> {
    let vitals = cx.game.vitals();
    let percent = *cx.bot.config.v.buff_bot.get_mana_at.get();
    if below(vitals.mana, vitals.max_mana, percent) {
        if !ready_to_cast {
            return Ok(false);
        }
        let spell = best_mana_recovery_spell(cx).ok_or_else(|| NO_RECOVERY_SPELL.to_owned())?;
        let me = cx.my_id();
        cx.game.cast(spell.id, me);
        return Ok(false);
    }
    Ok(true)
}

/// `EnsureEnoughStamina(readyToCast)` for a caller whose think simply ends
/// on the original's exception (the portal state): the exception logged,
/// false.
pub fn ensure_enough_stamina(cx: &mut Ctx<'_>, ready_to_cast: bool) -> bool {
    try_ensure_enough_stamina(cx, ready_to_cast).unwrap_or_else(|e| {
        cx.exception("Spells.EnsureEnoughStamina", &e);
        false
    })
}

/// `EnsureEnoughMana(readyToCast)`, as [`ensure_enough_stamina`].
pub fn ensure_enough_mana(cx: &mut Ctx<'_>, ready_to_cast: bool) -> bool {
    try_ensure_enough_mana(cx, ready_to_cast).unwrap_or_else(|e| {
        cx.exception("Spells.EnsureEnoughMana", &e);
        false
    })
}

/// Decal's integer `Duration` and `TimeRemaining` of an enchantment, and
/// their difference: how long ago it was cast, whole seconds.
#[allow(clippy::cast_possible_truncation)]
fn age_parts(enchantment: &Enchantment) -> (i64, i64, i64) {
    let duration = enchantment.duration as i64;
    let remaining = if enchantment.seconds_remaining.is_finite() {
        enchantment.seconds_remaining as i64
    } else {
        i64::from(i32::MAX)
    };
    (duration, remaining, duration - remaining)
}

/// `CanUseRare`: no Prodigal spell cast in the last 180 s.
pub fn can_use_rare(cx: &mut Ctx<'_>) -> bool {
    for enchantment in cx.game.enchantments() {
        let Some(name) = name_from_id(cx, enchantment.spell_id) else {
            continue;
        };
        if name.contains("Prodigal") && age_parts(&enchantment).2 < 60 * 3 {
            return false;
        }
    }
    true
}

/// `GetTimeUntilCanUseRareAgain`, seconds: 180 less the youngest Prodigal
/// spell's age. Echoes `{Duration} {TimeRemaining} {age}` for every
/// youngest-so-far one, as the original did.
pub fn time_until_can_use_rare_again(cx: &mut Ctx<'_>) -> u64 {
    let mut shortest: Option<i64> = None;
    for enchantment in cx.game.enchantments() {
        let Some(name) = name_from_id(cx, enchantment.spell_id) else {
            continue;
        };
        let (duration, remaining, age) = age_parts(&enchantment);
        if name.contains("Prodigal") && age < 60 * 3 && shortest.is_none_or(|s| age < s) {
            shortest = Some(age);
            cx.echo(&format!("{duration} {remaining} {age}"));
        }
    }
    // (ulong)shortest then 180 - it, unchecked.
    #[allow(clippy::cast_sign_loss)]
    let shortest = shortest.unwrap_or(i64::MAX) as u64;
    180u64.wrapping_sub(shortest)
}

/// `HasItemEnchantmentsAlready`: one of the item's spells is active on the
/// character.
pub fn has_item_enchantments_already(cx: &mut Ctx<'_>, object: &GameObject) -> bool {
    let active: Vec<i32> = cx.game.enchantments().iter().map(|e| e.spell_id).collect();
    object.spells.iter().any(|s| active.contains(s))
}
