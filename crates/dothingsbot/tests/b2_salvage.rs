//! Salvage tables, imbue rules, names, the application order and the
//! item checks of a tinker trade (§4.2.1–§4.2.3), against the original's
//! `Salvage.cs`, `Util.cs` naming and `ItemBundle.cs` checks.

mod b2_common;
mod common;

use dothingsbot::bundle::CraftMode;
use dothingsbot::game::{GameObject, LongKey, ObjectClass};
use dothingsbot::salvage::{self, material_data};
use dothingsbot::util;

use b2_common::{game, loot, owned, running, salvage as bag, validate};

// The sets of §4.2.3, written out from the spec's table (material ids).
const WEAPON_IMBUE: &[i32] = &[27, 21, 26, 15, 13, 35, 47, 16, 22, 41];
const MAGIC_WEAPON_IMBUE: &[i32] = &[27, 21, 26, 15, 13, 35, 47, 16, 22];
const ARMOR_IMBUE: &[i32] = &[66, 34, 49, 50];
const JEWELRY_IMBUE: &[i32] = &[30, 29, 28, 25, 14, 10, 18, 19, 17, 37, 36, 40];
const TREASURE: &[i32] = &[4, 60, 73, 59, 5, 2, 31, 76, 77, 63, 52, 51, 70, 6];

fn union(sets: &[&[i32]]) -> Vec<i32> {
    let mut all: Vec<i32> = sets.iter().flat_map(|s| s.iter().copied()).collect();
    all.sort_unstable();
    all.dedup();
    all
}

#[test]
fn material_names_follow_the_table_and_unknown_ids_read_unkown() {
    assert_eq!(material_data(1).0, "Ceramic");
    assert_eq!(material_data(15).0, "Black Garnet");
    assert_eq!(material_data(55).0, "Reed Shark Hide");
    assert_eq!(material_data(77).0, "Teak");
    assert_eq!(material_data(0).0, "Unkown");
    assert_eq!(material_data(78).0, "Unkown");
}

#[test]
fn every_material_applies_where_the_spec_table_says() {
    let imbue = union(&[WEAPON_IMBUE, MAGIC_WEAPON_IMBUE, ARMOR_IMBUE, JEWELRY_IMBUE]);
    let armor = union(&[TREASURE, ARMOR_IMBUE, &[66, 1, 58, 53, 55, 68, 64, 8]]);
    let jewelry = union(&[TREASURE, JEWELRY_IMBUE]);
    let magic = union(&[MAGIC_WEAPON_IMBUE, TREASURE, &[33, 23, 57]]);
    let any_weapon = union(&[WEAPON_IMBUE, TREASURE, &[57]]);
    let melee_or_missile = union(&[&any_weapon, &[75, 41, 57]]);
    let melee = union(&[&melee_or_missile, &[67, 61, 7, 57]]);
    let missile = union(&[&melee_or_missile, &[74, 57]]);
    for id in 0..=80 {
        let s = bag(1, id, 7.0);
        let is = |set: &[i32]| set.contains(&id);
        assert_eq!(salvage::is_imbue_salvage(&s), is(&imbue), "{id}");
        assert_eq!(
            salvage::is_weapon_imbue_salvage(&s),
            is(WEAPON_IMBUE),
            "{id}"
        );
        assert_eq!(
            salvage::is_magic_weapon_imbue_salvage(&s),
            is(MAGIC_WEAPON_IMBUE),
            "{id}"
        );
        assert_eq!(salvage::is_able_to_apply_to_armor(&s), is(&armor), "{id}");
        assert_eq!(
            salvage::is_able_to_apply_to_jewelry(&s),
            is(&jewelry),
            "{id}"
        );
        assert_eq!(
            salvage::is_able_to_apply_to_any_magic_weapon(&s),
            is(&magic),
            "{id}"
        );
        assert_eq!(
            salvage::is_able_to_apply_to_melee_weapon(&s),
            is(&melee),
            "{id}"
        );
        assert_eq!(
            salvage::is_able_to_apply_to_missile_weapon(&s),
            is(&missile),
            "{id}"
        );
        // Only a salvage bag is salvage.
        let not_salvage = owned(2, "Gem", ObjectClass::Gem).with_long(LongKey::Material, id);
        assert!(!salvage::is_imbue_salvage(&not_salvage));
        assert!(!salvage::is_able_to_apply_to_armor(&not_salvage));
    }
    // Sunstone imbues a melee or missile weapon but not a caster.
    assert!(salvage::is_able_to_apply_to_melee_weapon(&bag(1, 41, 7.0)));
    assert!(!salvage::is_able_to_apply_to_any_magic_weapon(&bag(
        1, 41, 7.0
    )));
}

#[test]
fn names_round_the_workmanship_half_to_even_and_print_it_as_dotnet() {
    let granite = bag(1, 67, 7.25);
    assert_eq!(salvage::bag_name(&granite), "Granite 100 [w7.25]");
    assert_eq!(util::item_name(&granite), "Granite Salvage [w7.25]");
    assert_eq!(util::item_short_name(Some(&granite)), "Granite[w7.25]");
    // 712.5 rounds to 712; a whole number prints without decimals.
    assert_eq!(
        util::item_short_name(Some(&bag(1, 67, 7.125))),
        "Granite[w7.12]"
    );
    assert_eq!(util::item_short_name(Some(&bag(1, 67, 8.0))), "Granite[w8]");
    // The server's single-precision average of 22 over 3.
    let third = f64::from(22.0f32 / 3.0f32);
    assert_eq!(
        util::item_name(&bag(1, 67, third)),
        "Granite Salvage [w7.33]"
    );
    let sword = loot(2, "Sword", ObjectClass::MeleeWeapon, 61, 6, 0);
    assert_eq!(util::item_name(&sword), "Iron Sword [w6]");
    assert_eq!(util::display_name(&sword), "Iron Sword");
}

fn order(salvages: &[GameObject]) -> String {
    let mut game = game();
    let mut bot = running(&mut game);
    let mut items = vec![loot(9, "Sword", ObjectClass::MeleeWeapon, 61, 6, 0)];
    items.extend_from_slice(salvages);
    let bundle = b2_common::job(&mut bot, &mut game, CraftMode::WeaponTinkering, &items);
    bot.with(&mut game, |_, cx| bundle.borrow_mut().set_item_targets(cx));
    let b = bundle.borrow();
    assert_eq!(b.use_item_on_target(), 9);
    b.sorted_salvage_names.clone()
}

#[test]
fn salvage_goes_on_imbue_first_then_lowest_workmanship() {
    let names = order(&[bag(11, 67, 7.0), bag(12, 61, 6.0), bag(13, 27, 9.0)]);
    assert_eq!(names, "Jet[w9], Iron[w6], Granite[w7]");
}

#[test]
fn equal_workmanships_come_out_as_dotnets_quicksort_left_them() {
    // Not a stable sort: two equal bags swap, three equal bags reverse.
    assert_eq!(
        order(&[bag(11, 67, 5.0), bag(12, 61, 5.0)]),
        "Iron[w5], Granite[w5]"
    );
    assert_eq!(
        order(&[bag(11, 67, 5.0), bag(12, 61, 5.0), bag(13, 7, 5.0)]),
        "Velvet[w5], Iron[w5], Granite[w5]"
    );
}

fn reason(mode: CraftMode, items: &[GameObject]) -> Option<String> {
    let mut game = game();
    let mut bot = running(&mut game);
    validate(&mut bot, &mut game, mode, items).1
}

fn sword() -> GameObject {
    loot(9, "Sword", ObjectClass::MeleeWeapon, 61, 6, 0)
}

#[test]
fn a_tinker_trade_refuses_items_with_the_originals_reasons() {
    let t = CraftMode::WeaponTinkering;
    assert_eq!(
        reason(t, &[sword(), bag(11, 27, 8.0), bag(12, 21, 8.0)]).as_deref(),
        Some("You can only add one imbue salvage to an item, you already added Jet Salvage [w8]")
    );
    // The refused item is named, not the one already there.
    let axe = loot(10, "Axe", ObjectClass::MeleeWeapon, 64, 5, 0);
    assert_eq!(
        reason(t, &[sword(), axe]).as_deref(),
        Some(
            "You can only add one target item to be tinkered, you already added your Steel Axe [w5]!"
        )
    );
    assert_eq!(
        reason(t, &[sword(), bag(11, 74, 7.0)]).as_deref(),
        Some(
            "I can't add Mahogany Salvage [w7] to your Iron Sword [w6], that's the wrong type of salvage!"
        )
    );
    let imbued = sword().with_long(LongKey::Imbued, 1);
    assert_eq!(
        reason(t, &[imbued, bag(11, 27, 8.0)]).as_deref(),
        Some("I can't add Jet Salvage [w8] to your Iron Sword [w6], it's already imbued!")
    );
    let nine = loot(9, "Sword", ObjectClass::MeleeWeapon, 61, 6, 9);
    assert_eq!(reason(t, &[nine.clone(), bag(11, 67, 7.0)]), None);
    assert_eq!(
        reason(t, &[nine, bag(11, 67, 7.0), bag(12, 67, 7.0)]).as_deref(),
        Some("You can only tinker an item 10 times.  That's too much salvage.")
    );
    assert_eq!(
        reason(t, &[loot(9, "Sword", ObjectClass::MeleeWeapon, 61, 6, 10)]).as_deref(),
        Some("That item has already been tinkered 10 times, that's the max!")
    );
    // Salvage first, then the target it cannot go on.
    assert_eq!(
        reason(t, &[bag(11, 74, 7.0), sword()]).as_deref(),
        Some("I wouldn't be able to apply the Mahogany Salvage [w7] to your Iron Sword [w6]")
    );
    let eleven: Vec<GameObject> = (0..11).map(|i| bag(20 + i, 67, 7.0)).collect();
    assert_eq!(
        reason(t, &eleven).as_deref(),
        Some("You can only tinker an item 10 times.  That's too much salvage.")
    );
    // Anything else is taken.
    assert_eq!(reason(t, &[owned(5, "Rock", ObjectClass::Misc)]), None);
}

#[test]
fn leather_and_dye_trades_check_their_items() {
    assert_eq!(
        reason(
            CraftMode::InfiniteLeather,
            &[owned(5, "Rock", ObjectClass::Misc)]
        )
        .as_deref(),
        Some("You can only add leather to lootgen items.")
    );
    assert_eq!(reason(CraftMode::InfiniteLeather, &[sword()]), None);
    assert_eq!(
        reason(CraftMode::InfiniteDye, &[sword()]).as_deref(),
        Some("That item doesn't appear to be dyeable: Iron Sword")
    );
    assert_eq!(
        reason(CraftMode::InfiniteDye, &[b2_common::dyeable(5, "Shirt")]),
        None
    );
}

fn final_check(items: &[GameObject]) -> (bool, Option<String>) {
    let mut game = game();
    let mut bot = running(&mut game);
    let (bundle, refused) = validate(&mut bot, &mut game, CraftMode::WeaponTinkering, items);
    assert_eq!(refused, None);
    let valid = bot.with(&mut game, |_, cx| {
        bundle.borrow_mut().check_is_valid_final(cx)
    });
    let reason = bundle.borrow().invalid_reason();
    (valid, reason)
}

#[test]
fn the_accept_check_needs_a_target_for_the_salvage() {
    assert_eq!(final_check(&[sword(), bag(11, 67, 7.0)]), (true, None));
    assert_eq!(
        final_check(&[bag(11, 67, 7.0)]),
        (
            false,
            Some("You didn't add an item for me to use those salvages on.".to_owned())
        )
    );
    // Clothing is never a target.
    let shirt = loot(9, "Shirt", ObjectClass::Clothing, 6, 6, 0);
    assert_eq!(
        final_check(&[shirt, bag(11, 6, 7.0)]).0,
        false,
        "clothing is no target"
    );
    // No salvage: checked as a recipe, whatever the command, so buff items
    // alone are refused (the "only buff items" test comes after).
    let pearl = owned(5, "Lich's Pearl", ObjectClass::Misc);
    assert_eq!(
        final_check(&[pearl]),
        (
            false,
            Some(
                "I don't know how to make anything with those ingredients: Lich's Pearl".to_owned()
            )
        )
    );
}
