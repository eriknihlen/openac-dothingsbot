//! Slice B1's test fixtures: a spell table, a character who can buff, the
//! shipped profile files, a customer. Included by the `b1_*` tests with
//! `#[path]`; as a test target of its own it holds no tests.
#![allow(dead_code, missing_docs)]

use dothingsbot::game::fake::FakeGame;
use dothingsbot::game::{GameObject, LongKey, ObjectClass, Spell, Vitals, skill};
use dothingsbot::spells::{family, school};

/// The bot's id (as `common::ME`).
pub const ME: i32 = 0x5000_000A;
/// The customer's id.
pub const CUST: i32 = 0x5000_0B00;

/// A spell.
pub fn spell(
    id: i32,
    name: &str,
    family: i32,
    difficulty: i32,
    school: i32,
    untargeted: bool,
) -> Spell {
    // Built as the client reports it and read through the bot's binding, so
    // the tests see the client's numbering, not the bot's.
    dothingsbot::game::spell_of(openac_plugin::magic::SpellInfo {
        spell_id: u32::try_from(id).unwrap(),
        name: name.to_owned(),
        family: u32::try_from(family).unwrap(),
        difficulty,
        school: client_school(school),
        // A self buff has the table's self-targeted bit; the client's own
        // `is_untargeted` is false for one with a creature talisman.
        raw_flags: if untargeted { 0x8 } else { 0 },
        is_untargeted: false,
        icon_id: u32::try_from(0x1000 + id).unwrap(),
        ..Default::default()
    })
}

/// The casting skill the client reports a school as (its `SpellInfo`
/// documents 31 creature, 32 item, 33 life, 34 war, 43 void).
fn client_school(school: i32) -> u32 {
    match school {
        1 => 34,
        2 => 33,
        3 => 32,
        4 => 31,
        5 => 43,
        _ => 0,
    }
}

/// Spell ids used by the tests.
pub mod id {
    pub const STRENGTH_OTHER_I: i32 = 1;
    pub const STRENGTH_SELF_I: i32 = 2;
    pub const STRENGTH_OTHER_VII: i32 = 2087;
    pub const STRENGTH_SELF_VII: i32 = 2086;
    pub const STRENGTH_OTHER_VIII: i32 = 4325;
    pub const FOCUS_SELF_VII: i32 = 3001;
    pub const FOCUS_OTHER_VII: i32 = 3002;
    pub const ACID_BANE_VII: i32 = 3101;
    pub const REGEN_OTHER_VII: i32 = 3201;
    pub const FELLOW_STRENGTH: i32 = 3301;
    pub const REVITALIZE_SELF_VI: i32 = 4006;
    pub const STAM_TO_MANA_SELF_VI: i32 = 4106;
    pub const PRODIGAL_STRENGTH: i32 = 5001;
}

/// The spell table: every recovery spell named by the original (low ones
/// unknown to the character), strength, focus, a bane, regeneration.
pub fn spell_table() -> Vec<Spell> {
    let mut t = vec![
        spell(
            id::STRENGTH_OTHER_I,
            "Strength Other I",
            family::STRENGTH,
            1,
            school::CREATURE,
            false,
        ),
        spell(
            id::STRENGTH_SELF_I,
            "Strength Self I",
            family::STRENGTH,
            1,
            school::CREATURE,
            true,
        ),
        spell(
            id::STRENGTH_OTHER_VII,
            "Strength Other VII",
            family::STRENGTH,
            300,
            school::CREATURE,
            false,
        ),
        spell(
            id::STRENGTH_SELF_VII,
            "Strength Self VII",
            family::STRENGTH,
            300,
            school::CREATURE,
            true,
        ),
        spell(
            id::STRENGTH_OTHER_VIII,
            "Incantation of Strength Other",
            family::STRENGTH,
            400,
            school::CREATURE,
            false,
        ),
        spell(
            id::FOCUS_SELF_VII,
            "Focus Self VII",
            family::FOCUS,
            300,
            school::CREATURE,
            true,
        ),
        spell(
            id::FOCUS_OTHER_VII,
            "Focus Other VII",
            family::FOCUS,
            300,
            school::CREATURE,
            false,
        ),
        spell(
            id::ACID_BANE_VII,
            "Acid Bane VII",
            family::ACID_BANE,
            300,
            school::ITEM,
            false,
        ),
        spell(
            id::REGEN_OTHER_VII,
            "Regeneration Other VII",
            family::REGENERATION,
            300,
            school::LIFE,
            false,
        ),
        spell(
            id::PRODIGAL_STRENGTH,
            "Prodigal Strength",
            family::STRENGTH,
            10,
            school::CREATURE,
            true,
        ),
    ];
    let mut fellow = spell(
        id::FELLOW_STRENGTH,
        "Fellowship Strength",
        family::STRENGTH,
        999,
        school::CREATURE,
        false,
    );
    fellow.is_fellowship = true;
    t.push(fellow);
    for (i, n) in ["I", "II", "III", "IV", "V", "VI"].iter().enumerate() {
        let i = i32::try_from(i).unwrap();
        t.push(spell(
            4001 + i,
            &format!("Revitalize Self {n}"),
            81,
            50 * (i + 1),
            school::LIFE,
            true,
        ));
        t.push(spell(
            4101 + i,
            &format!("Stamina to Mana Self {n}"),
            83,
            50 * (i + 1),
            school::LIFE,
            true,
        ));
    }
    t.push(spell(4007, "Robustification", 81, 350, school::LIFE, true));
    t.push(spell(
        4008,
        "Incantation of Revitalize Self",
        81,
        400,
        school::LIFE,
        true,
    ));
    t.push(spell(
        4107,
        "Meditative Trance",
        83,
        350,
        school::LIFE,
        true,
    ));
    t.push(spell(
        4108,
        "Incantation of Stamina to Mana Self",
        83,
        400,
        school::LIFE,
        true,
    ));
    t
}

/// An inventory stack in the main pack.
pub fn stack(id: i32, name: &str, count: i32) -> GameObject {
    GameObject {
        id,
        name: name.to_owned(),
        object_class: ObjectClass::SpellComponent,
        container: ME,
        is_owned: true,
        ..GameObject::default()
    }
    .with_long(LongKey::StackCount, count)
}

/// Makes the fake character a buffer: the spell table, a spellbook of the
/// VII spells, Revitalize VI and Stamina to Mana VI, the three schools at
/// 400, full vitals, foci, a taper and every scarab.
pub fn make_buffer(game: &mut FakeGame) {
    game.spells = spell_table();
    game.spellbook = vec![
        id::STRENGTH_OTHER_I,
        id::STRENGTH_SELF_I,
        id::STRENGTH_OTHER_VII,
        id::STRENGTH_SELF_VII,
        id::STRENGTH_OTHER_VIII,
        id::FOCUS_SELF_VII,
        id::FOCUS_OTHER_VII,
        id::ACID_BANE_VII,
        id::REGEN_OTHER_VII,
        id::FELLOW_STRENGTH,
        id::REVITALIZE_SELF_VI,
        id::STAM_TO_MANA_SELF_VI,
    ];
    for s in [
        skill::CREATURE_ENCHANTMENT,
        skill::LIFE_MAGIC,
        skill::ITEM_ENCHANTMENT,
    ] {
        game.known_skills.push(s);
        game.skills.insert(s, 400);
    }
    game.vitals = Vitals {
        stamina: 100,
        max_stamina: 100,
        mana: 100,
        max_mana: 100,
    };
    for (next, name) in (0x7000_0000..).zip([
        "Foci of Enchantment",
        "Foci of Verdancy",
        "Foci of Artifice",
        "Prismatic Taper",
        "Lead Scarab",
        "Iron Scarab",
        "Copper Scarab",
        "Silver Scarab",
        "Gold Scarab",
        "Pyreal Scarab",
        "Platinum Scarab",
        "Mana Scarab",
    ]) {
        game.add_object(stack(next, name, 10));
    }
}

/// The customer, a player 5 m away.
pub fn add_customer(game: &mut FakeGame) {
    game.add_object(GameObject {
        id: CUST,
        name: "Cust".to_owned(),
        object_class: ObjectClass::Player,
        ..GameObject::default()
    });
    game.distances.push(((ME, CUST), 5.0));
}

/// A shipped resource's bytes, from the repository's `package/`.
pub fn shipped(path: &str) -> Vec<u8> {
    let full = format!(
        "{}/../../package/Resources/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&full).unwrap_or_else(|e| panic!("{full}: {e}"))
}

/// Every shipped profile file.
pub const SHIPPED_PROFILES: [&str; 18] = [
    "BuffProfiles/2h.xml",
    "BuffProfiles/_generic.xml",
    "BuffProfiles/_melee.xml",
    "BuffProfiles/banes.xml",
    "BuffProfiles/finesse.xml",
    "BuffProfiles/heavy.xml",
    "BuffProfiles/light.xml",
    "BuffProfiles/mage.xml",
    "BuffProfiles/missile.xml",
    "BuffProfiles/prots.xml",
    "BuffProfiles/tink.xml",
    "BuffProfiles/trades.xml",
    "BuffProfiles/void.xml",
    "BuffProfiles/xpchain.xml",
    "BotProfiles/buff.xml",
    "BotProfiles/crafting.xml",
    "BotProfiles/idle.xml",
    "BotProfiles/tinker.xml",
];

/// Puts the shipped profiles in the fake's shipped files.
pub fn ship_profiles(game: &mut FakeGame) {
    for p in SHIPPED_PROFILES {
        game.shipped.insert(format!("Resources/{p}"), shipped(p));
    }
}

/// Writes a profile file in the data root.
pub fn data_profile(game: &mut FakeGame, path: &str, text: &str) {
    game.data
        .insert(format!("Resources/{path}"), text.as_bytes().to_vec());
}
