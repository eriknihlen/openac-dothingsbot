//! Slice B1, the data: spell families and choice (§4.1.1, §4.1.3), mana
//! and stamina (§4.1.4), the rare timer, buff and bot profiles (§4.1.2,
//! §6.6), the profile editor's model (§7.2) and the TreeStats profile
//! (§4.1.5).

mod common;
#[path = "b1_fixtures.rs"]
mod fixtures;

use dothingsbot::bot::{Ctx, DoThingsBot, Shared};
use dothingsbot::buffs::editor::{self, EditableProfile, Filters, ProfileRow};
use dothingsbot::buffs::treestats::{self, FIXED_FAMILIES};
use dothingsbot::buffs::{self, BuffProfile, ProfileKind};
use dothingsbot::game::fake::{Action, FakeGame};
use dothingsbot::game::{CharacterIdentity, Enchantment, Game, Vitals};
use dothingsbot::spells::{self, family as f};

use fixtures::{ME, id};

/// Runs `body` with a context over a fresh shared state (default
/// settings), the character `Bot`.
fn with_cx<R>(game: &mut FakeGame, body: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
    let mut shared = Shared::new(game.now_ms, 1);
    shared.me = CharacterIdentity {
        id: ME,
        name: "Bot".to_owned(),
        server: "Coldeve".to_owned(),
    };
    let now = game.now_ms;
    let mut cx = Ctx {
        game,
        bot: &mut shared,
        now,
    };
    body(&mut cx)
}

fn buffer() -> FakeGame {
    let mut game = common::game();
    fixtures::make_buffer(&mut game);
    game
}

fn echoes(game: &FakeGame) -> Vec<String> {
    common::echoes(game)
}

// ---- Families (§4.1.1). ----

#[test]
fn the_family_table_is_the_enum() {
    assert_eq!(spells::FAMILIES.len(), 70);
    assert_eq!(spells::FAMILIES[0], ("UNKNOWN", 0));
    assert_eq!(spells::FAMILIES[69], ("SUMMONING_MASTERY", 696));
    assert_eq!(
        spells::family_name(f::AURA_OF_SPIRIT_DRINKER),
        Some("AURA_OF_SPIRIT_DRINKER")
    );
    assert_eq!(spells::family_to_string(81), "81");
    // Enum.Parse: exact names, numbers (defined or not), or-ed lists.
    assert_eq!(spells::parse_family("HEAVY_WEAPON_MASTERY"), Some(31));
    assert_eq!(spells::parse_family(" FOCUS "), Some(9));
    assert_eq!(spells::parse_family("heavy_weapon_mastery"), None);
    assert_eq!(spells::parse_family("2"), Some(2));
    assert_eq!(spells::parse_family("STRENGTH, ENDURANCE"), Some(3));
    assert_eq!(spells::parse_family("NOPE"), None);
    assert_eq!(
        spells::friendly_name(f::HEAVY_WEAPON_MASTERY),
        "Heavy Weapon Mastery"
    );
    assert_eq!(
        spells::friendly_name(f::AURA_OF_HERMETIC_LINK),
        "Aura Of Hermetic Link"
    );
    assert_eq!(
        spells::unfriendly_name("Aura Of Hermetic Link"),
        "AURA_OF_HERMETIC_LINK"
    );
    let singles: Vec<String> = [
        "STRENGTH",
        "WAR_MAGIC_MASTERY",
        "WEAPON_TINKERING_EXPERTISE",
        "AURA_OF_HEART_SEEKER",
        "UNKNOWN",
    ]
    .iter()
    .map(|n| spells::single_profile_name(n))
    .collect();
    assert_eq!(
        singles,
        [
            "strength",
            "warmagic",
            "weapontinkering",
            "auraofheartseeker",
            "unknown"
        ]
    );
}

#[test]
fn spell_levels_come_from_the_name() {
    let level = |name: &str| spells::spell_level(&fixtures::spell(1, name, 1, 1, 4, true));
    assert_eq!(level("Strength Other I"), 1);
    assert_eq!(level("Strength Other IV"), 4);
    assert_eq!(level("Strength Other VI"), 6);
    assert_eq!(level("Strength Other VIII"), 8);
    assert_eq!(level("Incantation of Strength Other"), 8);
    assert_eq!(level("Aura of Incantation of Blood Drinker Self"), 8);
    assert_eq!(level("Robustification"), 7);
}

// ---- Spell choice (§4.1.3). ----

#[test]
fn the_best_spell_is_the_hardest_castable_within_the_level() {
    let mut game = buffer();
    with_cx(&mut game, |cx| {
        let best = |cx: &mut Ctx<'_>, fam, is_self, limit| {
            spells::best_known_spell_by_class(cx, fam, is_self, limit).map(|s| s.id)
        };
        // Others: limited to level 7, so not the incantation; never the
        // fellowship spell.
        assert_eq!(
            best(cx, f::STRENGTH, false, 7),
            Some(id::STRENGTH_OTHER_VII)
        );
        assert_eq!(
            best(cx, f::STRENGTH, false, 8),
            Some(id::STRENGTH_OTHER_VIII)
        );
        assert_eq!(
            best(cx, f::STRENGTH, true, 999),
            Some(id::STRENGTH_SELF_VII)
        );
        assert_eq!(best(cx, f::WAR_MAGIC_MASTERY, true, 999), None);
    });
    // Not enough skill: difficulty 400 needs 390.
    game.skills
        .insert(dothingsbot::game::skill::CREATURE_ENCHANTMENT, 389);
    with_cx(&mut game, |cx| {
        assert_eq!(
            spells::best_known_spell_by_class(cx, f::STRENGTH, false, 8).map(|s| s.id),
            Some(id::STRENGTH_OTHER_VII)
        );
    });
    // No platinum scarab: no level 7.
    game.objects.retain(|o| o.name != "Platinum Scarab");
    with_cx(&mut game, |cx| {
        assert_eq!(
            spells::best_known_spell_by_class(cx, f::STRENGTH, false, 7).map(|s| s.id),
            Some(id::STRENGTH_OTHER_I)
        );
    });
    // No focus: nothing, unless the augmentation.
    game.objects.retain(|o| o.name != "Foci of Enchantment");
    with_cx(&mut game, |cx| {
        assert!(spells::best_known_spell_by_class(cx, f::STRENGTH, false, 7).is_none());
    });
    game.char_properties.insert(
        dothingsbot::game::char_property::AUGMENTATION_INFUSED_CREATURE_MAGIC,
        1,
    );
    with_cx(&mut game, |cx| {
        assert!(spells::best_known_spell_by_class(cx, f::STRENGTH, false, 7).is_some());
    });
    // An untrained school: nothing.
    game.known_skills.clear();
    with_cx(&mut game, |cx| {
        assert!(spells::best_known_spell_by_class(cx, f::STRENGTH, false, 7).is_none());
    });
}

#[test]
fn refresh_follows_the_time_left_of_that_exact_spell() {
    let mut game = buffer();
    let ench = |spell_id, left: f64, duration: f64| Enchantment {
        spell_id,
        seconds_remaining: left,
        duration,
        caster_id: 0,
    };
    // None active: refresh.
    assert!(with_cx(&mut game, |cx| spells::does_spell_need_refresh(
        cx,
        Some("Strength Self VII")
    )));
    // 10 minutes left, refresh time 5: no; 4 minutes: yes.
    game.enchantments = vec![ench(id::STRENGTH_SELF_VII, 600.0, 3600.0)];
    assert!(!with_cx(&mut game, |cx| spells::does_spell_need_refresh(
        cx,
        Some("Strength Self VII")
    )));
    game.enchantments = vec![ench(id::STRENGTH_SELF_VII, 240.0, 3600.0)];
    assert!(with_cx(&mut game, |cx| spells::does_spell_need_refresh(
        cx,
        Some("Strength Self VII")
    )));
    // An item's spell (duration -1) does not count; another level does
    // not count either.
    game.enchantments = vec![
        ench(id::STRENGTH_SELF_VII, f64::INFINITY, -1.0),
        ench(id::STRENGTH_SELF_I, 3000.0, 3600.0),
    ];
    assert!(with_cx(&mut game, |cx| spells::does_spell_need_refresh(
        cx,
        Some("Strength Self VII")
    )));
    // Unknown spells: echoed, no.
    game.clear_actions();
    assert!(!with_cx(&mut game, |cx| spells::does_spell_need_refresh(
        cx,
        Some("Robustification")
    )));
    assert!(!with_cx(&mut game, |cx| spells::does_spell_need_refresh(
        cx, None
    )));
    assert_eq!(
        echoes(&game),
        [
            "I don't know this spell: Robustification (4007)",
            "I don't know this spell:  (0)"
        ]
    );
    // Any family: by its best self spell; families without one ignored.
    game.enchantments = vec![ench(id::STRENGTH_SELF_VII, 3000.0, 3600.0)];
    assert!(!with_cx(&mut game, |cx| {
        spells::does_any_spell_need_refresh(cx, &[f::STRENGTH, f::WAR_MAGIC_MASTERY])
    }));
    assert!(with_cx(
        &mut game,
        |cx| spells::does_any_spell_need_refresh(cx, &[f::STRENGTH, f::FOCUS])
    ));
}

// ---- Mana and stamina (§4.1.4). ----

#[test]
fn low_stamina_or_mana_casts_the_best_recovery_spell() {
    let mut game = buffer();
    assert_eq!(
        with_cx(&mut game, |cx| spells::try_ensure_enough_stamina(cx, true)),
        Ok(true)
    );
    // 49 of 100 is below 50 %: Revitalize Self VI (the best known).
    game.vitals = Vitals {
        stamina: 49,
        max_stamina: 100,
        mana: 50,
        max_mana: 100,
    };
    assert_eq!(
        with_cx(&mut game, |cx| spells::try_ensure_enough_stamina(cx, true)),
        Ok(false)
    );
    assert_eq!(
        game.actions.last(),
        Some(&Action::Cast(id::REVITALIZE_SELF_VI, ME))
    );
    // Not ready: no cast.
    game.clear_actions();
    assert_eq!(
        with_cx(&mut game, |cx| spells::try_ensure_enough_stamina(cx, false)),
        Ok(false)
    );
    assert!(game.actions.is_empty());
    assert_eq!(
        with_cx(&mut game, |cx| spells::try_ensure_enough_mana(cx, true)),
        Ok(true)
    );
    game.vitals.mana = 10;
    assert_eq!(
        with_cx(&mut game, |cx| spells::try_ensure_enough_mana(cx, true)),
        Ok(false)
    );
    assert_eq!(
        game.actions.last(),
        Some(&Action::Cast(id::STAM_TO_MANA_SELF_VI, ME))
    );
    // A name missing from the table is echoed; no castable spell is the
    // original's exception.
    game.spells.retain(|s| s.name != "Meditative Trance");
    game.spellbook.retain(|s| *s != id::STAM_TO_MANA_SELF_VI);
    game.clear_actions();
    assert_eq!(
        with_cx(&mut game, |cx| spells::try_ensure_enough_mana(cx, true)),
        Err(spells::NO_RECOVERY_SPELL.to_owned())
    );
    assert_eq!(echoes(&game), ["Could not find spell: Meditative Trance"]);
}

#[test]
fn the_rare_timer_counts_from_the_prodigal_cast() {
    let mut game = buffer();
    assert!(with_cx(&mut game, spells::can_use_rare));
    game.enchantments = vec![Enchantment {
        spell_id: id::PRODIGAL_STRENGTH,
        seconds_remaining: 840.0,
        duration: 900.0,
        caster_id: 0,
    }];
    assert!(!with_cx(&mut game, spells::can_use_rare));
    game.clear_actions();
    assert_eq!(
        with_cx(&mut game, spells::time_until_can_use_rare_again),
        120
    );
    assert_eq!(echoes(&game), ["900 840 60"]);
    game.enchantments[0].seconds_remaining = 700.0;
    assert!(with_cx(&mut game, spells::can_use_rare));
}

// ---- Profiles (§4.1.2, §6.6). ----

fn shipped_bot(enable_singles: bool) -> (FakeGame, DoThingsBot) {
    let mut game = buffer();
    fixtures::ship_profiles(&mut game);
    let mut bot = common::logged_in(&mut game);
    if !enable_singles {
        bot.with(&mut game, |_, cx| {
            let Shared { config, log, .. } = &mut *cx.bot;
            config.set(cx.game, log, |v| &mut v.buff_bot.enable_single_buffs, false);
            buffs::reload_profiles(cx);
        });
    }
    (game, bot)
}

fn families(bot: &DoThingsBot, name: &str) -> Vec<i32> {
    bot.shared
        .buffs
        .get_profile(name)
        .expect(name)
        .family_ids
        .clone()
}

#[test]
fn shipped_profiles_load_with_their_aliases_in_folder_order() {
    let (_, bot) = shipped_bot(false);
    let b = &bot.shared.buffs;
    assert_eq!(
        b.profile_names(),
        [
            "2h", "banes", "finesse", "heavy", "light", "mage", "missile", "prots", "tink",
            "trades", "void", "xpchain", "_generic", "_melee"
        ]
    );
    assert_eq!(
        b.all_profile_commands(),
        [
            "2h",
            "twohand",
            "twohanded",
            "twohandedweapons",
            "banes",
            "bane",
            "armor",
            "finesse",
            "fw",
            "finesseweapons",
            "heavy",
            "hw",
            "heavyweapons",
            "light",
            "lw",
            "lightweapons",
            "mage",
            "war",
            "missile",
            "bow",
            "xbow",
            "thrown",
            "prots",
            "protections",
            "tink",
            "trades",
            "",
            "void",
            "xpchain",
            "_generic",
            "_melee"
        ]
    );
    assert_eq!(
        b.listed_profile_names(),
        [
            "2h", "banes", "finesse", "heavy", "light", "mage", "missile", "prots", "tink",
            "trades", "void", "xpchain"
        ]
    );
    assert_eq!(b.get_profile("hw").map(|p| p.name.as_str()), Some("heavy"));
    assert!(b.is_valid_profile("protections"));
    assert!(!b.is_valid_profile("strength"));
}

#[test]
fn including_reverses_the_included_profile_each_time() {
    let (_, bot) = shipped_bot(false);
    let melee_fwd = [
        f::AURA_OF_HEART_SEEKER,
        f::AURA_OF_BLOOD_DRINKER,
        f::AURA_OF_SWIFT_KILLER,
    ];
    let melee_rev = [
        f::AURA_OF_SWIFT_KILLER,
        f::AURA_OF_BLOOD_DRINKER,
        f::AURA_OF_HEART_SEEKER,
    ];
    let banes_fwd = [
        f::ACID_BANE,
        f::BLUDGEON_BANE,
        f::FROST_BANE,
        f::LIGHTNING_BANE,
        f::FLAME_BANE,
        f::PIERCING_BANE,
        f::BLADE_BANE,
        f::IMPENETRABILITY,
    ];
    let mut banes_rev = banes_fwd;
    banes_rev.reverse();
    // 2h first: _melee reversed once, _generic (own, xpchain reversed,
    // prots reversed) reversed once.
    let two = families(&bot, "2h");
    assert_eq!(
        two[..4],
        [
            f::TWO_HANDED_COMBAT_MASTERY,
            melee_rev[0],
            melee_rev[1],
            melee_rev[2]
        ]
    );
    assert_eq!(
        two[4..9],
        [
            f::ACID_PROTECTION,
            f::BLUDGEONING_PROTECTION,
            f::COLD_PROTECTION,
            f::LIGHTNING_PROTECTION,
            f::FIRE_PROTECTION
        ]
    );
    // finesse: _melee back to file order, _generic back to its own order
    // first, banes reversed.
    let fin = families(&bot, "finesse");
    assert_eq!(fin[3..6], melee_fwd);
    assert_eq!(fin[6], f::STRENGTH);
    assert_eq!(fin[fin.len() - 8..], banes_rev);
    // heavy: each once more.
    let heavy = families(&bot, "heavy");
    assert_eq!(
        heavy[..6],
        [
            f::HEAVY_WEAPON_MASTERY,
            f::DUAL_WIELD_MASTERY,
            f::SHIELD_MASTERY,
            melee_rev[0],
            melee_rev[1],
            melee_rev[2]
        ]
    );
    assert_eq!(heavy[6], f::ACID_PROTECTION);
    assert_eq!(heavy[heavy.len() - 8..], banes_fwd);
    // The same set either way: own, _melee, _generic (with xpchain and
    // prots), banes.
    let mut a = fin[3..].to_vec();
    let mut b = heavy[3..].to_vec();
    a.sort_unstable();
    b.sort_unstable();
    assert_eq!(a, b);
    assert_eq!(heavy.len(), 3 + 3 + 25 + 2 + 8 + 8);
}

#[test]
fn single_buffs_add_a_profile_per_family_unless_an_alias_has_the_name() {
    let (_, bot) = shipped_bot(true);
    let b = &bot.shared.buffs;
    let commands = b.all_profile_commands();
    assert!(commands.contains(&"warmagic".to_owned()));
    assert!(commands.contains(&"unknown".to_owned()));
    assert!(commands.contains(&"lightweapon".to_owned()));
    // `armor` stays the banes alias.
    assert_eq!(
        b.get_profile("armor").map(|p| p.name.as_str()),
        Some("banes")
    );
    assert!(
        b.get_profile("warmagic")
            .is_some_and(|p| p.is_auto_generated())
    );
    assert_eq!(
        b.get_profile("warmagic").map(|p| p.family_ids.clone()),
        Some(vec![f::WAR_MAGIC_MASTERY])
    );
    // Not listed by `profiles`.
    assert!(!b.listed_profile_names().contains(&"warmagic".to_owned()));
}

#[test]
fn login_keeps_old_aliases_and_reload_clears_them() {
    let (mut game, mut bot) = shipped_bot(true);
    // A second login: the alias table is kept, so no single is added
    // again and `strength` names no profile.
    bot.with(&mut game, |_, cx| buffs::load_profiles(cx));
    assert!(bot.shared.buffs.is_valid_profile("strength"));
    assert!(bot.shared.buffs.get_profile("strength").is_none());
    bot.with(&mut game, |_, cx| buffs::reload_profiles(cx));
    assert!(bot.shared.buffs.get_profile("strength").is_some());
}

#[test]
fn the_data_root_overrides_and_adds_to_the_shipped_files() {
    let mut game = buffer();
    fixtures::ship_profiles(&mut game);
    fixtures::data_profile(
        &mut game,
        "BuffProfiles/mage.xml",
        "<p aliases=\"wiz\"><spell family=\"FOCUS\" /></p>",
    );
    fixtures::data_profile(
        &mut game,
        "BuffProfiles/mine.xml",
        "<p><!-- note --><spell family=\"bad\" /><spell profile=\"nothere\" /><x family=\"9\" /></p>",
    );
    let bot = common::logged_in(&mut game);
    let b = &bot.shared.buffs;
    assert_eq!(families(&bot, "wiz"), [f::FOCUS]);
    assert!(b.get_profile("war").is_none());
    assert_eq!(families(&bot, "mine"), [f::FOCUS]);
    assert!(
        echoes(&game)
            .contains(&"Could not include profile nothere while generating mine".to_owned())
    );
}

#[test]
fn a_profile_file_parses_as_the_original_read_it() {
    let text = "\u{feff}<profile name=\"ignored\" aliases=\"a  b\">\r\n <spell family=\"FOCUS\" />\r\n <spell family=\"FOCUS\" />\r\n <spell profile=\"x\" />\r\n <spell family=\"\" profile=\"y\" />\r\n <spell family=\"0\" />\r\n</profile>";
    let p = BuffProfile::parse("named", text).expect("parses");
    assert_eq!(p.name, "named");
    assert_eq!(p.aliases, ["a", "", "b"]);
    assert_eq!(p.family_ids, [f::FOCUS]);
    assert_eq!(p.direct_family_ids, [f::FOCUS]);
    // Positions count every family row, duplicates included.
    assert_eq!(
        p.included_profiles,
        [(2, "x".to_owned()), (3, "y".to_owned())]
    );
    assert!(p.is_valid());
    assert!(BuffProfile::parse("bad", "<profile>").is_err());
}

#[test]
fn bot_profiles_are_read_each_time_and_missing_ones_echo() {
    let mut game = buffer();
    fixtures::ship_profiles(&mut game);
    game.data_root_description = Some("C:/Data".to_owned());
    with_cx(&mut game, |cx| {
        assert_eq!(
            buffs::bot_profile_families(cx, "idle"),
            [
                f::CREATURE_ENCHANTMENT_MASTERY,
                f::FOCUS,
                f::WILLPOWER,
                f::ARCANE_ENLIGHTENMENT,
                f::LEADERSHIP_MASTERY,
                f::FEALTY
            ]
        );
        assert!(buffs::bot_profile_families(cx, "nope").is_empty());
    });
    assert_eq!(
        echoes(&game),
        ["Invalid profile: nope: C:/Data/Resources/BotProfiles/nope.xml"]
    );
    fixtures::data_profile(
        &mut game,
        "BotProfiles/idle.xml",
        "<profile><spell family=\"STRENGTH\" /><spell profile=\"x\" /></profile>",
    );
    with_cx(&mut game, |cx| {
        assert_eq!(buffs::bot_profile_families(cx, "idle"), [f::STRENGTH]);
    });
}

// ---- The profile editor (§7.2). ----

#[test]
fn the_editor_writes_the_shipped_editor_files_back_byte_for_byte() {
    // The files the original's editor wrote (one-space indent, LF line
    // ends), shipped as its repository holds them.
    let (mut game, mut bot) = shipped_bot(false);
    for (kind, path, name) in [
        (ProfileKind::Buff, "BuffProfiles/2h.xml", "2h"),
        (ProfileKind::Buff, "BuffProfiles/_melee.xml", "_melee"),
        (ProfileKind::Buff, "BuffProfiles/mage.xml", "mage"),
        (ProfileKind::Buff, "BuffProfiles/missile.xml", "missile"),
        (ProfileKind::Buff, "BuffProfiles/prots.xml", "prots"),
        (ProfileKind::Bot, "BotProfiles/buff.xml", "buff"),
        (ProfileKind::Bot, "BotProfiles/idle.xml", "idle"),
    ] {
        let shipped = String::from_utf8(fixtures::shipped(path)).unwrap();
        let written = bot.with(&mut game, |_, cx| {
            let p = editor::load_for_edit(cx, kind, name).expect(name);
            editor::file_contents(&cx.bot.buffs, &p).unwrap()
        });
        assert_eq!(written, shipped, "{path}");
    }
}

#[test]
fn the_editor_lists_rows_in_file_order_and_saves_to_the_data_root() {
    let (mut game, mut bot) = shipped_bot(false);
    let generic = bot
        .with(&mut game, |_, cx| {
            editor::load_for_edit(cx, ProfileKind::Buff, "_generic")
        })
        .unwrap();
    assert_eq!(generic.aliases, "");
    assert_eq!(generic.rows.len(), 27);
    assert_eq!(generic.rows[13], ProfileRow::Include("xpchain".to_owned()));
    assert_eq!(generic.rows[26], ProfileRow::Include("prots".to_owned()));
    assert_eq!(generic.rows[0].label(), "Strength");
    assert_eq!(
        editor::profile_names(&bot.shared.buffs, ProfileKind::Bot),
        ["buff", "idle", "tinker"]
    );
    assert_eq!(
        editor::check_new_profile_name(""),
        Err("Profile name cannot be blank.")
    );
    assert_eq!(
        editor::check_new_profile_name("a b"),
        Err("Profile name cannot contain spaces.")
    );

    let mut p = EditableProfile::new_empty(ProfileKind::Buff, "mine");
    p.aliases = "me <x>".to_owned();
    p.add(ProfileRow::Family(f::FOCUS));
    p.add(ProfileRow::Include("xpchain".to_owned()));
    p.add(ProfileRow::Family(f::STRENGTH));
    p.add(ProfileRow::Family(f::FOCUS));
    p.move_up(2);
    game.clear_actions();
    bot.with(&mut game, |_, cx| editor::save_profile(cx, &p))
        .unwrap();
    assert_eq!(
        game.data_text("Resources/BuffProfiles/mine.xml").unwrap(),
        "<profile name=\"mine\" aliases=\"me <x>\">\n <spell family=\"FOCUS\" />\n <spell family=\"STRENGTH\" />\n <spell profile=\"xpchain\" />\n</profile>"
    );
    assert_eq!(echoes(&game), ["Saved profile: mine"]);
    // Reloaded: the new profile is known.
    assert!(bot.shared.buffs.is_valid_profile("me"));
    // An include that is not loaded: nothing written.
    let mut bad = EditableProfile::new_empty(ProfileKind::Buff, "bad");
    bad.add(ProfileRow::Include("ghost".to_owned()));
    assert!(
        bot.with(&mut game, |_, cx| editor::save_profile(cx, &bad))
            .is_err()
    );
    assert!(game.data_text("Resources/BuffProfiles/bad.xml").is_none());
}

#[test]
fn the_available_list_leaves_out_what_the_profile_has() {
    let (mut game, mut bot) = shipped_bot(false);
    let mut p = EditableProfile::new_empty(ProfileKind::Buff, "mine");
    p.add(ProfileRow::Family(f::FOCUS));
    p.add(ProfileRow::Include("xpchain".to_owned()));
    let entries = bot.with(&mut game, |_, cx| {
        editor::available_entries(cx, &p, Filters::default())
    });
    let labels: Vec<&str> = entries.iter().map(|e| e.label.as_str()).collect();
    // Families with a spell in the table (strength, focus, acid bane,
    // regeneration and the recovery families are not named families) and
    // every profile, sorted by key ignoring case.
    assert!(labels.contains(&"Strength"));
    assert!(labels.contains(&"Acid Bane"));
    assert!(!labels.contains(&"Focus"));
    assert!(!labels.contains(&"xpchain"));
    assert!(labels.contains(&"heavy"));
    let pos = |l: &str| labels.iter().position(|x| *x == l).unwrap();
    assert!(pos("2h") < pos("Acid Bane"));
    assert!(pos("Acid Bane") < pos("banes"));
    let strength = entries.iter().find(|e| e.label == "Strength").unwrap();
    assert_eq!(
        strength.icon,
        editor::full_icon(0x1000 + id::STRENGTH_OTHER_I)
    );
    // Filters.
    let no_creature = Filters {
        creature: false,
        profiles: false,
        ..Filters::default()
    };
    let entries = bot.with(&mut game, |_, cx| {
        editor::available_entries(cx, &p, no_creature)
    });
    let labels: Vec<&str> = entries.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, ["Acid Bane", "Regeneration"]);
}

// ---- TreeStats (§4.1.5). ----

/// A character page in TreeStats' shape (the fields the original read,
/// among others it ignored).
const TREESTATS_PAGE: &str = r#"{
  "name": "Cust",
  "server": "Coldeve",
  "race": "Aluvian",
  "level": 275,
  "updated_at": "2024-08-01T12:34:56.000Z",
  "attribs": {"strength": {"name": "strength", "base": 10, "creation": 10}},
  "skills": {
    "alchemy": {"name": "alchemy", "base": 5, "training": "Untrained"},
    "heavy_weapons": {"name": "heavy_weapons", "base": 400, "training": "Specialized"},
    "shield": {"name": "shield", "base": 300, "training": "Trained"},
    "war_magic": {"name": "war_magic", "base": 0, "training": "Unusable"},
    "melee_defense": {"name": "melee_defense", "base": 400, "training": "Specialized"},
    "healing": {"name": "healing", "base": 200, "training": "Trained"}
  }
}"#;

#[test]
fn a_treestats_page_becomes_a_profile() {
    // .NET's Uri escaped what the original formatted in; the host refuses
    // a space.
    let url = treestats::url("Coldeve", "Some One", 1_700_000_000_000);
    assert_eq!(
        url,
        "http://treestats.net/Coldeve/Some%20One.json?t=133444736000000000&client=DoThingsBot"
    );
    let mut game = FakeGame::default();
    assert!(game.http_get(&url).is_ok());
    assert!(
        game.http_get("http://treestats.net/Coldeve/Some One.json")
            .is_err()
    );
    assert_eq!(
        treestats::url("Two Words", "O'Neil-x\"<>`{|}^\\é%2F%G", 1_700_000_000_000),
        "http://treestats.net/Two%20Words/O'Neil-x%22%3C%3E%60%7B%7C%7D%5E/%C3%A9%2F%25G.json?t=133444736000000000&client=DoThingsBot"
    );
    let c = treestats::parse(TREESTATS_PAGE).unwrap();
    assert_eq!(c.updated_at.as_deref(), Some("2024-08-01T12:34:56.000Z"));
    let r = treestats::profile_from_body("Cust", TREESTATS_PAGE);
    assert!(r.profile.is_valid() && r.profile.is_loaded() && r.profile.is_auto_generated());
    let mut want = vec![
        f::HEAVY_WEAPON_MASTERY,
        f::SHIELD_MASTERY,
        f::HEALING_MASTERY,
    ];
    want.extend(FIXED_FAMILIES);
    want.extend([
        f::AURA_OF_HEART_SEEKER,
        f::AURA_OF_BLOOD_DRINKER,
        f::AURA_OF_SWIFT_KILLER,
    ]);
    want.extend(treestats::BANES);
    assert_eq!(r.profile.family_ids, want);
}

#[test]
fn a_treestats_page_of_the_wrong_shape_is_no_profile() {
    for body in [
        "",
        "<html>down</html>",
        "null",
        "[]",
        r#"{"skills": null}"#,
        r#"{"skills": {"x": {"name": "healing"}}}"#,
        r#"{"skills": {"x": null}}"#,
    ] {
        let r = treestats::profile_from_body("Cust", body);
        assert!(!r.profile.is_valid(), "{body}");
        assert!(r.profile.is_loaded());
    }
    // No skills at all: only the fixed list; no date: `unkown`.
    let r = treestats::profile_from_body("Cust", "{}");
    assert!(r.profile.is_valid());
    assert_eq!(r.profile.family_ids, FIXED_FAMILIES);
    assert_eq!(r.character.unwrap().updated_at.as_deref(), Some("unkown"));
    // A null date; numbers read as text; a skill whose training is not
    // there but is "Unusable" for war magic only.
    let r = treestats::profile_from_body(
        "Cust",
        r#"{"updated_at": null, "Skills": {"w": {"name": "war_magic", "training": 3}}}"#,
    );
    assert_eq!(r.character.as_ref().unwrap().updated_at, None);
    assert_eq!(r.profile.family_ids[0], f::WAR_MAGIC_MASTERY);
    assert_eq!(
        r.profile.family_ids.last(),
        Some(&f::AURA_OF_SPIRIT_DRINKER)
    );
}

#[test]
fn spells_are_found_by_name_as_decals_spell_table_found_them() {
    // Ignoring case, the lowest id first (the table is kept in id order).
    let mut game = common::game();
    let spell = |id: i32, name: &str| dothingsbot::game::Spell {
        id,
        name: name.to_owned(),
        ..dothingsbot::game::Spell::default()
    };
    game.spells = vec![
        spell(900, "Twin Name"),
        spell(7, "Strength Other VII"),
        spell(300, "twin name"),
    ];
    with_cx(&mut game, |cx| {
        assert_eq!(spells::id_from_name(cx, Some("strength other vii")), 7);
        assert_eq!(spells::id_from_name(cx, Some("TWIN NAME")), 300);
        assert_eq!(spells::id_from_name(cx, Some("Twin Name")), 300);
        assert_eq!(spells::id_from_name(cx, Some("Strength Other")), 0);
    });
}
