//! The tinkering states over the fake game (§4.2.4): buff items, the
//! salvage applied, the craft question read and answered, the result line,
//! the customer's `go`/`cancel`, every timeout, with the original's replies.

mod b2_common;
mod common;

use dothingsbot::bot::DoThingsBot;
use dothingsbot::bundle::{BundleRef, CraftMode};
use dothingsbot::game::fake::{Action, FakeGame};
use dothingsbot::game::{GameObject, LongKey, ObjectClass, option};
use dothingsbot::states::tinkering::BotTinkeringState;
use dothingsbot::states::tinkering_try_success::parse_percent_confirmation;

use b2_common::{
    ask, chat, game, job, loot, owned, running, salvage, start_in, tick_until, told_bob,
};
use common::{send_tell, tick};

fn sword() -> GameObject {
    loot(9, "Sword", ObjectClass::MeleeWeapon, 61, 6, 0)
}

fn granite() -> GameObject {
    salvage(11, 67, 7.0)
}

fn jet() -> GameObject {
    salvage(12, 27, 8.0)
}

const SUCCESS: &str =
    "Bot successfully applies the Granite Salvage (100) (workmanship 7.00) to the Iron Sword.";
const FAILURE: &str = "Bot fails to apply the Granite Salvage (100) (workmanship 7.00) to the Iron Sword. The target is destroyed.";

/// Bob's tinker started in the tinkering state with these items.
fn tinker(items: &[GameObject]) -> (FakeGame, DoThingsBot, BundleRef) {
    let mut game = game();
    let mut bot = running(&mut game);
    let bundle = job(&mut bot, &mut game, CraftMode::WeaponTinkering, items);
    let b = bundle.clone();
    start_in(&mut bot, &mut game, |cx| {
        Box::new(BotTinkeringState::new(cx, b))
    });
    tick(&mut bot, &mut game, 8);
    assert!(bot.machine.is_in_state("BotTinkeringState"));
    (game, bot, bundle)
}

fn applies(game: &FakeGame, tool: i32, target: i32) -> usize {
    game.actions
        .iter()
        .filter(|a| **a == Action::ApplyItem(tool, target))
        .count()
}

#[test]
fn the_questions_text_is_read_with_the_original_pattern() {
    assert_eq!(
        parse_percent_confirmation("You determine that you have a 100 percent chance to succeed."),
        Some(("have a 100 percent chance to succeed.".to_owned(), 100.0))
    );
    assert_eq!(
        parse_percent_confirmation(
            "You have a 33.3% chance of using Black Garnet Salvage (100) on Green Jade Heavy Crossbow."
        ),
        Some((
            "have a 33.3% chance of using Black Garnet Salvage (100) on Green Jade Heavy Crossbow."
                .to_owned(),
            33.3
        ))
    );
    // A chance that does not parse reads 0; other text does not match.
    assert_eq!(
        parse_percent_confirmation("You have a lot% chance x").map(|m| m.1),
        Some(0.0)
    );
    assert_eq!(parse_percent_confirmation("Do you want to sell?"), None);
}

#[test]
fn a_sure_tinker_is_accepted_without_asking_and_the_item_goes_back() {
    let (mut game, mut bot, bundle) = tinker(&[sword(), granite()]);
    assert_eq!(bundle.borrow().job_type(), "tinker");
    // The stale question declined on the way in; the salvage applied.
    assert_eq!(applies(&game, 11, 9), 1);
    ask(
        &mut bot,
        &mut game,
        7,
        "You determine that you have a 100 percent chance to succeed.",
    );
    tick(&mut bot, &mut game, 4);
    assert!(game.actions.contains(&Action::AnswerDialog(7, true)));
    assert!(
        told_bob(&bot, &game)
            .iter()
            .all(|t| !t.contains("Respond with"))
    );
    assert_eq!(bundle.borrow().success_chance, 100.0);
    assert_eq!(
        bundle.borrow().success_chance_full_string,
        "I have a 100% chance of using Granite Salvage [w7] on Iron Sword [w6] (tink 1)"
    );
    chat(&mut bot, &mut game, SUCCESS, 0);
    tick_until(&mut bot, &mut game, "BotTradingState", 20);
    assert!(told_bob(&bot, &game).contains(&"Wooo! We did it!".to_owned()));
    let b = bundle.borrow();
    assert_eq!(b.craft_mode(), CraftMode::GiveBackItems);
    assert_eq!(b.items(), vec![9]);
    assert_eq!(b.tinker_count, 1);
    drop(b);
    assert!(common::echoes(&game).contains(&"Item 11 marked as destroyed".to_owned()));
    let g = &bot.shared.stats.global;
    assert_eq!(g.salvage_bags_used.get(&"Granite".to_owned()), Some(&1));
    assert_eq!(
        g.lowest_successful_tinker_chance_description,
        "Granite(wk7.00) on Iron Sword for Bob"
    );
}

#[test]
fn a_low_chance_asks_the_customer_and_go_accepts() {
    let (mut game, mut bot, bundle) = tinker(&[sword(), granite()]);
    ask(
        &mut bot,
        &mut game,
        8,
        "You have a 33.3% chance of using Granite Salvage (100) on Iron Sword.",
    );
    tick(&mut bot, &mut game, 4);
    assert_eq!(
        told_bob(&bot, &game).last().map(String::as_str),
        Some(
            "I I have a 33.3% chance of using Granite Salvage [w7] on Iron Sword [w6] (tink 1)'. Respond with 'go' or 'cancel'."
        )
    );
    assert!(!game.actions.contains(&Action::AnswerDialog(8, true)));
    send_tell(&mut bot, &mut game, "Bob", "go");
    tick(&mut bot, &mut game, 4);
    assert!(game.actions.contains(&Action::AnswerDialog(8, true)));
    chat(&mut bot, &mut game, FAILURE, 0);
    assert!(common::echoes(&game).contains(&"Failed. is: 33.3, max: 38, c: 0".to_owned()));
    tick_until(&mut bot, &mut game, "BotFinishState", 20);
    assert!(
        told_bob(&bot, &game)
            .contains(&"Ouch!  Maybe next time we'll have better luck.".to_owned())
    );
    assert!(bundle.borrow().items().is_empty());
    let g = &bot.shared.stats.global;
    assert_eq!(
        g.non_imbues_failed.get(&"Granite(wk7.00)".to_owned()),
        Some(&1)
    );
    assert_eq!(
        g.highest_failed_tinker_chance_description,
        "Granite(wk7.00) on Iron Sword for Bob"
    );
}

#[test]
fn cancel_while_asked_declines_and_gives_the_items_back() {
    let (mut game, mut bot, bundle) = tinker(&[sword(), granite()]);
    ask(&mut bot, &mut game, 8, "You have a 50% chance of x.");
    tick(&mut bot, &mut game, 4);
    // Anyone's cancel counts; the wrapper leaves it to the child here.
    send_tell(&mut bot, &mut game, "Eve", "cancel");
    tick(&mut bot, &mut game, 4);
    assert!(game.actions.contains(&Action::AnswerDialog(8, false)));
    tick_until(&mut bot, &mut game, "BotTradingState", 20);
    assert!(!told_bob(&bot, &game).contains(&"Cancelling this tinkering session.".to_owned()));
    assert_eq!(bundle.borrow().craft_mode(), CraftMode::GiveBackItems);
    assert_eq!(bundle.borrow().items(), vec![9, 11]);
}

#[test]
fn cancel_before_the_question_ends_the_session_at_once() {
    let (mut game, mut bot, bundle) = tinker(&[sword(), granite()]);
    send_tell(&mut bot, &mut game, "Bob", "cancel");
    assert!(told_bob(&bot, &game).contains(&"Cancelling this tinkering session.".to_owned()));
    tick_until(&mut bot, &mut game, "BotTradingState", 4);
    assert_eq!(bundle.borrow().craft_mode(), CraftMode::GiveBackItems);
    // The stopped child (waiting for the question) still hears it, as the
    // original's handler stayed subscribed.
    assert_eq!(bot.shared.orphaned_machines.len(), 1);
}

#[test]
fn a_lone_imbue_goes_on_from_38_percent() {
    let (mut game, mut bot, _) = tinker(&[sword(), jet()]);
    ask(
        &mut bot,
        &mut game,
        9,
        "You have a 38% chance of using Jet.",
    );
    tick(&mut bot, &mut game, 4);
    assert!(game.actions.contains(&Action::AnswerDialog(9, true)));
    chat(
        &mut bot,
        &mut game,
        "Bot successfully applies the Jet Salvage (100) (workmanship 8.00) to the Iron Sword.",
        0,
    );
    let g = &bot.shared.stats.global;
    assert_eq!(
        g.imbues_landed_by_salvage_type.get(&"Jet".to_owned()),
        Some(&1)
    );
    // Below 38 it asks.
    let (mut game, mut bot, _) = tinker(&[sword(), jet()]);
    ask(
        &mut bot,
        &mut game,
        9,
        "You have a 37.9% chance of using Jet.",
    );
    tick(&mut bot, &mut game, 4);
    assert!(!game.actions.contains(&Action::AnswerDialog(9, true)));
    assert!(
        told_bob(&bot, &game)
            .last()
            .unwrap()
            .ends_with("Respond with 'go' or 'cancel'.")
    );
    // An imbue with other salvage asks even at 50 %.
    let (mut game, mut bot, _) = tinker(&[sword(), jet(), granite()]);
    ask(
        &mut bot,
        &mut game,
        9,
        "You have a 50% chance of using Jet.",
    );
    tick(&mut bot, &mut game, 4);
    assert!(!game.actions.contains(&Action::AnswerDialog(9, true)));
}

#[test]
fn each_salvage_is_applied_in_turn_200_ms_after_the_last_landed() {
    let iron = salvage(13, 61, 6.0);
    let (mut game, mut bot, bundle) = tinker(&[sword(), granite(), iron]);
    // Lowest workmanship first.
    assert_eq!(applies(&game, 13, 9), 1);
    ask(
        &mut bot,
        &mut game,
        1,
        "You have a 100% chance of using Iron.",
    );
    tick(&mut bot, &mut game, 4);
    chat(
        &mut bot,
        &mut game,
        "Bot successfully applies the Iron Salvage (100) (workmanship 6.00) to the Iron Sword.",
        0,
    );
    tick(&mut bot, &mut game, 8);
    assert_eq!(applies(&game, 11, 9), 1);
    assert_eq!(bundle.borrow().tinker_count, 1);
    ask(
        &mut bot,
        &mut game,
        2,
        "You have a 100% chance of using Granite.",
    );
    tick(&mut bot, &mut game, 4);
    assert_eq!(
        bundle.borrow().success_chance_full_string,
        "I have a 100% chance of using Granite Salvage [w7] on Iron Sword [w6] (tink 2)"
    );
}

#[test]
fn the_salvage_is_applied_again_every_2_s_until_the_question_then_10_s_cancels() {
    let (mut game, mut bot, bundle) = tinker(&[sword(), granite()]);
    // 7 s more: applied about every 2 s (the original's `hasDoneCrafting`
    // is never set).
    tick(&mut bot, &mut game, 7000 / 60);
    assert_eq!(applies(&game, 11, 9), 4);
    tick(&mut bot, &mut game, 3500 / 60);
    assert!(told_bob(&bot, &game).contains(
        &"The tinkering request timed out, probably because something went wrong.".to_owned()
    ));
    tick_until(&mut bot, &mut game, "BotTradingState", 20);
    assert_eq!(bundle.borrow().items(), vec![9, 11]);
}

#[test]
fn an_unanswered_question_times_out_after_15_s() {
    let (mut game, mut bot, _) = tinker(&[sword(), granite()]);
    ask(&mut bot, &mut game, 8, "You have a 50% chance of x.");
    tick(&mut bot, &mut game, 4);
    tick(&mut bot, &mut game, 15_100 / 60);
    let told = told_bob(&bot, &game);
    assert_eq!(
        told.iter()
            .filter(|t| *t == "Your request has timed out.")
            .count(),
        1
    );
    tick_until(&mut bot, &mut game, "BotTradingState", 20);
    assert!(game.actions.contains(&Action::AnswerDialog(8, false)));
}

#[test]
fn no_result_line_within_5_s_cancels() {
    let (mut game, mut bot, _) = tinker(&[sword(), granite()]);
    ask(&mut bot, &mut game, 8, "You have a 100% chance of x.");
    tick(&mut bot, &mut game, 5200 / 60);
    assert!(told_bob(&bot, &game).contains(
        &"The tinkering request timed out, probably because something went wrong.".to_owned()
    ));
    tick_until(&mut bot, &mut game, "BotTradingState", 20);
}

#[test]
fn after_180_s_the_wrapper_stops_ticking_its_child_and_stays() {
    let (mut game, mut bot, _) = tinker(&[sword(), granite()]);
    ask(&mut bot, &mut game, 8, "You have a 50% chance of x.");
    tick(&mut bot, &mut game, 4);
    // Stuck in the question past the child's own 15 s: move the clock on.
    game.advance(181_000);
    tick(&mut bot, &mut game, 40);
    let told = told_bob(&bot, &game);
    assert_eq!(
        told.iter()
            .filter(
                |t| *t == "The tinkering request timed out, probably because something went wrong."
            )
            .count(),
        1
    );
    // The child never runs again: no decline, no way out but `cancel`.
    assert!(!game.actions.contains(&Action::AnswerDialog(8, false)));
    assert!(bot.machine.is_in_state("BotTinkeringState"));
}

fn pearl(id: i32) -> GameObject {
    owned(id, "Lich's Pearl", ObjectClass::Misc)
}

#[test]
fn buff_items_are_used_one_by_one_and_only_buffs_end_the_job() {
    let (mut game, mut bot, bundle) = tinker(&[pearl(21)]);
    tick(&mut bot, &mut game, 20);
    assert!(game.actions.contains(&Action::UseItem(21)));
    // Every line is echoed while an item is in use; colour 7 with its name
    // is the use.
    chat(&mut bot, &mut game, "Someone says hi", 2);
    assert!(common::echoes(&game).contains(&"Someone says hi".to_owned()));
    chat(&mut bot, &mut game, "Lich's Pearl casts a spell on you.", 7);
    assert!(bundle.borrow().items().is_empty());
    tick_until(&mut bot, &mut game, "BotFinishState", 40);
    assert!(told_bob(&bot, &game).contains(&"Thanks for the buffs!".to_owned()));
}

#[test]
fn a_rare_with_the_confirm_option_is_accepted_on_the_next_pass() {
    let mut rare = pearl(21);
    rare.set_long(LongKey::IconUnderlay, 23308);
    let mut game = game();
    game.options
        .insert(option::CONFIRM_VOLATILE_RARE_USE.to_owned(), true);
    let mut bot = running(&mut game);
    let bundle = job(
        &mut bot,
        &mut game,
        CraftMode::WeaponTinkering,
        &[rare, sword(), granite()],
    );
    start_in(&mut bot, &mut game, |cx| {
        Box::new(BotTinkeringState::new(cx, bundle.clone()))
    });
    tick(&mut bot, &mut game, 20);
    assert!(game.actions.contains(&Action::UseItem(21)));
    ask(
        &mut bot,
        &mut game,
        4,
        "Are you sure you want to use this rare?",
    );
    tick(&mut bot, &mut game, 20);
    assert!(game.actions.contains(&Action::AnswerDialog(4, true)));
    chat(&mut bot, &mut game, "Lich's Pearl casts a spell on you.", 7);
    tick(&mut bot, &mut game, 40);
    // The salvage is next.
    assert!(applies(&game, 11, 9) >= 1);
}

#[test]
fn a_buff_item_never_confirmed_times_out_after_15_s() {
    let (mut game, mut bot, _) = tinker(&[pearl(21), sword(), granite()]);
    tick(&mut bot, &mut game, 15_500 / 60);
    assert!(
        told_bob(&bot, &game).contains(&"Something went wrong using the buff items.".to_owned())
    );
    tick_until(&mut bot, &mut game, "BotTradingState", 20);
}
