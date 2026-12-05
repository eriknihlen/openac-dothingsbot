//! The infinites states over the fake game (§4.5): rations, leather and
//! dye, with the original's replies, timeouts and quirks.

mod b2_common;
mod common;

use dothingsbot::bot::DoThingsBot;
use dothingsbot::bundle::{BundleRef, CraftMode};
use dothingsbot::fsm::StateBox;
use dothingsbot::game::fake::{Action, FakeGame};
use dothingsbot::game::{GameObject, ObjectClass};
use dothingsbot::states::infinites_apply_dye::BotInfinitesApplyDyeState;
use dothingsbot::states::infinites_choose_dye::BotInfinitesChooseDyeState;
use dothingsbot::states::infinites_leather::BotInfinitesLeatherState;
use dothingsbot::states::infinites_rations::BotInfinitesRationsState;

use b2_common::{
    chat, configure, dyeable, game, job, loot, owned, running, start_in, tick_until, told_bob,
};
use common::{send_tell, tick};

fn infinite(id: i32, name: &str) -> GameObject {
    owned(id, name, ObjectClass::Misc)
}

/// Bob's job in `mode` with `items`, the bot holding `infinites` (listed in
/// the settings), started in the state `make` builds.
fn start(
    mode: CraftMode,
    items: &[GameObject],
    infinites: &[GameObject],
    make: fn(&mut dothingsbot::bot::Ctx<'_>, BundleRef) -> StateBox,
) -> (FakeGame, DoThingsBot, BundleRef) {
    let mut game = game();
    let mut bot = running(&mut game);
    for o in infinites {
        game.add_object(o.clone());
    }
    let ids: Vec<i32> = infinites.iter().map(|o| o.id).collect();
    configure(&mut bot, &mut game, |c, g, l| {
        c.set(g, l, |v| &mut v.bot.infinite_item_ids, ids);
    });
    let bundle = job(&mut bot, &mut game, mode, items);
    let b = bundle.clone();
    start_in(&mut bot, &mut game, move |cx| make(cx, b));
    tick(&mut bot, &mut game, 3);
    (game, bot, bundle)
}

fn rations(cx: &mut dothingsbot::bot::Ctx<'_>, b: BundleRef) -> StateBox {
    Box::new(BotInfinitesRationsState::new(cx, b))
}
fn leather(cx: &mut dothingsbot::bot::Ctx<'_>, b: BundleRef) -> StateBox {
    Box::new(BotInfinitesLeatherState::new(cx, b))
}
fn choose(cx: &mut dothingsbot::bot::Ctx<'_>, b: BundleRef) -> StateBox {
    Box::new(BotInfinitesChooseDyeState::new(cx, b))
}
fn apply_dye(cx: &mut dothingsbot::bot::Ctx<'_>, b: BundleRef) -> StateBox {
    Box::new(BotInfinitesApplyDyeState::new(cx, b))
}

#[test]
fn rations_are_cooked_accepted_and_traded_over() {
    let pot = owned(50, "Cooking Pot", ObjectClass::Misc);
    let inf = infinite(51, "Infinite Simple Dried Rations");
    let (mut game, mut bot, bundle) = start(CraftMode::InfiniteRations, &[], &[pot, inf], rations);
    // Its name is the original's (wrong) one.
    assert!(bot.machine.is_in_state("BotTrading_ReturnItemsState"));
    assert_eq!(told_bob(&bot, &game), ["Ok, Making you some rations."]);
    tick(&mut bot, &mut game, 10);
    assert!(game.actions.contains(&Action::ApplyItem(50, 51)));
    b2_common::ask(&mut bot, &mut game, 3, "You have a 100% chance of x.");
    tick(&mut bot, &mut game, 10);
    assert!(game.actions.contains(&Action::AnswerDialog(3, true)));
    game.add_object(owned(52, "Simple Field Rations", ObjectClass::Food));
    tick_until(&mut bot, &mut game, "BotTradingState", 20);
    assert_eq!(bundle.borrow().items(), vec![52]);
}

#[test]
fn rations_need_the_customer_close_and_a_cooking_pot() {
    let (game, bot, _) = start(CraftMode::InfiniteRations, &[], &[], rations);
    assert_eq!(
        told_bob(&bot, &game),
        [
            "I'm missing a Cooking Pot.  It can be purchased from Acina Hilmad the Grocer at 25.7N, 48.5E in Cragstone"
        ]
    );
    assert!(
        bot.machine.is_in_state("BotFinishState")
            || bot.machine.next_name() == Some("BotFinishState")
    );
    let mut game = game_far();
    let mut bot = common::running(&mut game);
    let bundle = job(&mut bot, &mut game, CraftMode::InfiniteRations, &[]);
    start_in(&mut bot, &mut game, move |cx| rations(cx, bundle));
    tick(&mut bot, &mut game, 3);
    assert_eq!(
        told_bob(&bot, &game),
        ["Please stand closer to me and try again."]
    );
}

fn game_far() -> FakeGame {
    let mut game = game();
    game.add_object(GameObject {
        id: b2_common::BOB,
        name: "Bob".to_owned(),
        object_class: ObjectClass::Player,
        ..GameObject::default()
    });
    game.distances.push(((common::ME, b2_common::BOB), 2.5));
    game
}

#[test]
fn a_rations_timeout_leaves_the_bot_stuck_in_a_cancelled_trade() {
    let pot = owned(50, "Cooking Pot", ObjectClass::Misc);
    let inf = infinite(51, "Infinite Elaborate Dried Rations");
    let (mut game, mut bot, _) = start(CraftMode::InfiniteRations, &[], &[pot, inf], rations);
    tick(&mut bot, &mut game, 21_000 / 60);
    assert!(
        told_bob(&bot, &game).contains(&"Timed out. I was unable to craft rations.".to_owned())
    );
    tick(&mut bot, &mut game, 200);
    assert!(bot.machine.is_in_state("BotTrading_TradeCancelledState"));
}

#[test]
fn leather_goes_on_each_item_then_they_go_back() {
    let items = [
        loot(1, "Sword", ObjectClass::MeleeWeapon, 61, 6, 0),
        loot(2, "Robe", ObjectClass::Clothing, 6, 5, 0),
    ];
    let tool = infinite(60, "Infinite Leather");
    let (mut game, mut bot, bundle) = start(CraftMode::InfiniteLeather, &items, &[tool], leather);
    assert_eq!(told_bob(&bot, &game), ["Ok, applying some leather."]);
    tick(&mut bot, &mut game, 10);
    assert!(game.actions.contains(&Action::ApplyItem(60, 1)));
    assert!(!game.actions.contains(&Action::ApplyItem(60, 2)));
    chat(
        &mut bot,
        &mut game,
        "You apply the leather to the Sword.",
        0,
    );
    tick(&mut bot, &mut game, 10);
    assert!(game.actions.contains(&Action::ApplyItem(60, 2)));
    chat(&mut bot, &mut game, "You apply the leather to the Robe.", 0);
    tick_until(&mut bot, &mut game, "BotTradingState", 20);
    assert_eq!(bundle.borrow().craft_mode(), CraftMode::GiveBackItems);
}

#[test]
fn leather_times_out_five_seconds_after_the_last_application() {
    let items = [loot(1, "Sword", ObjectClass::MeleeWeapon, 61, 6, 0)];
    let tool = infinite(60, "Infinite Leather");
    let (mut game, mut bot, _) = start(CraftMode::InfiniteLeather, &items, &[tool], leather);
    tick_until(&mut bot, &mut game, "BotTradingState", 6000 / 60);
    assert!(
        told_bob(&bot, &game).contains(&"Timed out. I was unable to apply the leather.".to_owned())
    );
    let (game, bot, _) = start(CraftMode::InfiniteLeather, &items, &[], leather);
    assert_eq!(
        told_bob(&bot, &game),
        ["Error: Unable to find Infinite Leather."]
    );
}

fn dyes() -> Vec<GameObject> {
    vec![
        infinite(70, "Perennial Argenory Dye"),
        infinite(71, "Perennial Hennacin Dye"),
    ]
}

#[test]
fn one_dye_is_used_without_asking() {
    let (game, bot, bundle) = start(
        CraftMode::InfiniteDye,
        &[],
        &[infinite(71, "Perennial Hennacin Dye")],
        choose,
    );
    assert_eq!(
        told_bob(&bot, &game),
        ["I will dye your items with hennacin (red)"]
    );
    assert!(
        bot.machine.next_name() == Some("BotTradingState")
            || bot.machine.is_in_state("BotTradingState")
    );
    assert_eq!(bundle.borrow().infinite_dye, None);
}

#[test]
fn several_dyes_are_offered_and_a_colour_word_picks_one() {
    let (mut game, mut bot, bundle) = start(CraftMode::InfiniteDye, &[], &dyes(), choose);
    send_tell(&mut bot, &mut game, "Bob", "pink");
    send_tell(&mut bot, &mut game, "Bob", "red");
    tick(&mut bot, &mut game, 3);
    assert_eq!(
        told_bob(&bot, &game)[..3],
        [
            "I have the following colors available, please /t me with the name of a color: argenory (white), hennacin (red)",
            "Invalid color. I have the following dyes: argenory (white), hennacin (red).",
            "I will use the Hennacin (red) dye.",
        ]
    );
    assert_eq!(
        bundle.borrow().infinite_dye.as_deref(),
        Some("Perennial Hennacin Dye")
    );
    assert!(bot.machine.is_in_state("BotTradingState"));
}

#[test]
fn a_dye_the_bot_lacks_is_chosen_anyway() {
    let (mut game, mut bot, bundle) = start(CraftMode::InfiniteDye, &[], &dyes(), choose);
    send_tell(&mut bot, &mut game, "Bob", "darkgreen");
    let told = told_bob(&bot, &game);
    assert_eq!(
        told[1..],
        [
            "I only have the following dyes: argenory (white), hennacin (red).",
            "I will use the Verdalim (darkgreen) dye.",
        ]
    );
    assert_eq!(
        bundle.borrow().infinite_dye.as_deref(),
        Some("Perennial Verdalim Dye")
    );
}

#[test]
fn choosing_a_dye_times_out_or_is_cancelled() {
    let (mut game, mut bot, _) = start(CraftMode::InfiniteDye, &[], &dyes(), choose);
    assert!(passes_finish(&mut bot, &mut game, 31_500 / 60));
    assert!(told_bob(&bot, &game).contains(&"Timed out. Please start over.".to_owned()));
    let (mut game, mut bot, _) = start(CraftMode::InfiniteDye, &[], &dyes(), choose);
    send_tell(&mut bot, &mut game, "Eve", "cancel");
    assert!(passes_finish(&mut bot, &mut game, 4));
}

/// The job reaches the finish state within `ticks` (it moves on at once).
fn passes_finish(bot: &mut DoThingsBot, game: &mut FakeGame, ticks: usize) -> bool {
    (0..ticks).any(|_| {
        tick(bot, game, 1);
        bot.machine.is_in_state("BotFinishState")
    })
}

#[test]
fn the_dye_goes_on_each_item_falling_back_to_the_first_dye_listed() {
    let items = [dyeable(1, "Shirt")];
    let (mut game, mut bot, bundle) = start(CraftMode::InfiniteDye, &items, &dyes(), apply_dye);
    assert_eq!(
        bundle.borrow().infinite_dye.as_deref(),
        Some("Perennial Argenory Dye")
    );
    assert_eq!(
        told_bob(&bot, &game),
        ["Ok, applying Perennial Argenory Dye."]
    );
    tick(&mut bot, &mut game, 10);
    assert!(game.actions.contains(&Action::ApplyItem(70, 1)));
    chat(&mut bot, &mut game, "You apply the dye.", 0);
    tick_until(&mut bot, &mut game, "BotTradingState", 20);
    assert_eq!(bundle.borrow().craft_mode(), CraftMode::GiveBackItems);
    // No dye at all.
    let (game, bot, _) = start(CraftMode::InfiniteDye, &items, &[], apply_dye);
    assert_eq!(told_bob(&bot, &game), ["Error: Unable to find ."]);
}
