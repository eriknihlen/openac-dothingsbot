//! Slice B3: the trade states over the fake game (§3.4 `BotTradingState`
//! and its five children): opening, awaiting and identifying items,
//! accepting, cancelling, resets by the partner and by the bot's own
//! completed trade, giving items back, the timeouts, and the replies word
//! for word.

mod common;

use dothingsbot::bot::DoThingsBot;
use dothingsbot::bundle::{BundleRef, CraftMode, ItemBundle};
use dothingsbot::fsm::Machine;
use dothingsbot::game::fake::{Action, FakeGame};
use dothingsbot::game::{
    BotEvent, GameObject, HostGame, LongKey, ObjectChange, ObjectClass, to_sdk_id,
};
use dothingsbot::states::trading::BotTradingState;
use dothingsbot::states::trading_finished::BotTradingFinishedState;
use openac_plugin::Event;
use openac_plugin::trade::TradeEvent;

use common::{ME, game, pending, running, send_tell, tick};

const BOB: i32 = 0x5000_0B0B;
const VEST: i32 = 0x7000_0001;
const SWORD: i32 = 0x7000_0002;

fn bob_near(game: &mut FakeGame) {
    game.add_object(GameObject {
        id: BOB,
        name: "Bob".to_owned(),
        object_class: ObjectClass::Player,
        ..GameObject::default()
    });
    game.distances.push(((ME, BOB), 1.5));
}

fn vest(id_data: bool, material: i32) -> GameObject {
    GameObject {
        id: VEST,
        name: "Leather Vest".to_owned(),
        object_class: ObjectClass::Armor,
        has_id_data: id_data,
        ..GameObject::default()
    }
    .with_long(LongKey::Material, material)
    .with_long(LongKey::Workmanship, 7)
    .with_long(LongKey::NumberTimesTinkered, 3)
}

/// A trade job for Bob in `mode`, as the dispatcher starts one.
fn start_trading(
    bot: &mut DoThingsBot,
    game: &mut FakeGame,
    mode: CraftMode,
    setup: impl FnOnce(&mut dothingsbot::bot::Ctx<'_>, &mut ItemBundle),
) -> BundleRef {
    bot.with(game, |m: &mut Machine, cx| {
        let mut b = ItemBundle::for_player(cx, "Bob");
        b.set_craft_mode(mode);
        setup(cx, &mut b);
        let b = b.into_ref();
        cx.bot.current_bundle = Some(b.clone());
        let s = BotTradingState::new(cx, b.clone());
        m.change_state(cx, Box::new(s));
        b
    })
}

/// Everything the bot has told or said, sent or still queued.
fn said(bot: &DoThingsBot, game: &FakeGame) -> Vec<String> {
    let mut lines = game.submitted();
    lines.extend(pending(bot));
    lines
}

fn told(bot: &DoThingsBot, game: &FakeGame, text: &str) -> bool {
    said(bot, game).contains(&format!("/tell Bob, {text}"))
}

/// The debug log so far.
fn debug_log(bot: &mut DoThingsBot, game: &mut FakeGame) -> String {
    bot.flush(game);
    game.data
        .iter()
        .filter(|(k, _)| k.contains("/logs/debug."))
        .map(|(_, v)| String::from_utf8_lossy(v).into_owned())
        .collect()
}

fn entered(bot: &mut DoThingsBot, game: &mut FakeGame, state: &str) -> usize {
    debug_log(bot, game)
        .matches(&format!("BotTradingState.{state}: EnterState"))
        .count()
}

fn count(game: &FakeGame, action: &Action) -> usize {
    game.actions.iter().filter(|a| *a == action).count()
}

fn opened(bot: &mut DoThingsBot, game: &mut FakeGame) {
    bot.on_event(
        game,
        &BotEvent::TradeOpened {
            trader: ME,
            tradee: BOB,
        },
    );
}

/// Runs a leather job to the awaiting state (the trade opened).
fn awaiting(mode: CraftMode) -> (DoThingsBot, FakeGame, BundleRef) {
    let mut game = game();
    let mut bot = running(&mut game);
    bob_near(&mut game);
    let bundle = start_trading(&mut bot, &mut game, mode, |_, _| {});
    tick(&mut bot, &mut game, 5);
    assert_eq!(count(&game, &Action::TradeOpen(BOB)), 1);
    opened(&mut bot, &mut game);
    tick(&mut bot, &mut game, 2);
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_AwaitingItemsState"),
        1
    );
    (bot, game, bundle)
}

#[test]
fn open_trade_asks_the_customer_close_then_opens_a_trade() {
    let (bot, game, _) = awaiting(CraftMode::InfiniteLeather);
    assert!(told(
        &bot,
        &game,
        "I'm attempting to open a trade window with you, please stand close to me."
    ));
    assert!(told(
        &bot,
        &game,
        "Add your items to the trade window, and hit Accept Trade."
    ));
    assert!(bot.shared.has_trade_open);
    assert_eq!(bot.shared.trade_partner_id, BOB);
}

#[test]
fn open_trade_asks_once_to_come_closer_then_gives_up() {
    let mut game = game();
    let mut bot = running(&mut game);
    // Bob is not in sight.
    start_trading(&mut bot, &mut game, CraftMode::WeaponTinkering, |_, _| {});
    tick(&mut bot, &mut game, 5);
    assert!(told(
        &bot,
        &game,
        "Please get closer to me, I'm unable to open a trade window.  I will retry in 5 seconds."
    ));
    assert!(!told(
        &bot,
        &game,
        "I was unable to open a trade with you. You'll have to start over."
    ));
    // Five seconds later: given up, the trade ended, the job finished.
    tick(&mut bot, &mut game, 5000 / 60 + 6);
    assert!(told(
        &bot,
        &game,
        "I was unable to open a trade with you. You'll have to start over."
    ));
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_TradeCancelledState"),
        1
    );
    assert!(game.actions.contains(&Action::TradeEnd));
    assert!(
        !game
            .actions
            .iter()
            .any(|a| matches!(a, Action::TradeOpen(_)))
    );
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains("BotTradingState: ChangeState -> BotFinishState"));
}

#[test]
fn open_trade_tries_three_times_then_gives_up_and_still_tries_once_more() {
    let mut game = game();
    let mut bot = running(&mut game);
    bob_near(&mut game);
    start_trading(&mut bot, &mut game, CraftMode::WeaponTinkering, |_, _| {});
    // Tries at 0, 5, 10 and 15 s; nobody answers.
    tick(&mut bot, &mut game, 5);
    tick(&mut bot, &mut game, 15_000 / 60 + 6);
    // The fourth try gives up and opens again (DIFFERENCES.md, known issue 20).
    assert_eq!(count(&game, &Action::TradeOpen(BOB)), 4);
    assert!(told(
        &bot,
        &game,
        "I was unable to open a trade with you. You'll have to start over."
    ));
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_TradeCancelledState"),
        1
    );
}

#[test]
fn open_trade_ends_a_trade_with_someone_else() {
    let mut game = game();
    let mut bot = running(&mut game);
    bob_near(&mut game);
    bot.on_event(
        &mut game,
        &BotEvent::TradeOpened {
            trader: ME,
            tradee: 0x5000_0C0C,
        },
    );
    start_trading(&mut bot, &mut game, CraftMode::WeaponTinkering, |_, _| {});
    tick(&mut bot, &mut game, 5);
    // A trade was open: no "attempting" line; the other trade is ended.
    assert!(!told(
        &bot,
        &game,
        "I'm attempting to open a trade window with you, please stand close to me."
    ));
    assert!(game.actions.contains(&Action::TradeEnd));
    assert_eq!(count(&game, &Action::TradeOpen(BOB)), 0);
}

#[test]
fn open_trade_already_open_with_the_customer_goes_on() {
    let mut game = game();
    let mut bot = running(&mut game);
    bob_near(&mut game);
    opened(&mut bot, &mut game);
    start_trading(&mut bot, &mut game, CraftMode::WeaponTinkering, |_, _| {});
    tick(&mut bot, &mut game, 7);
    assert_eq!(count(&game, &Action::TradeOpen(BOB)), 0);
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_AwaitingItemsState"),
        1
    );
}

#[test]
fn awaiting_identifies_items_then_accepts_a_valid_job() {
    let (mut bot, mut game, bundle) = awaiting(CraftMode::InfiniteLeather);
    game.add_object(vest(false, 5));
    bot.on_event(
        &mut game,
        &BotEvent::TradeItemAdded {
            item: VEST,
            side: 2,
        },
    );
    assert_eq!(count(&game, &Action::RequestId(VEST)), 1);
    // Added again (an echo): asked for once only.
    bot.on_event(
        &mut game,
        &BotEvent::TradeItemAdded {
            item: VEST,
            side: 2,
        },
    );
    assert_eq!(count(&game, &Action::RequestId(VEST)), 1);
    // Bob accepts before the appraisal is in: the bot waits.
    bot.on_event(&mut game, &BotEvent::TradeAccepted { target: BOB });
    tick(&mut bot, &mut game, 3);
    assert_eq!(count(&game, &Action::TradeAccept), 0);
    game.add_object(vest(true, 5));
    bot.on_event(
        &mut game,
        &BotEvent::ObjectChanged {
            id: VEST,
            change: ObjectChange::IdentReceived,
        },
    );
    assert_eq!(bundle.borrow().items(), vec![VEST]);
    tick(&mut bot, &mut game, 1);
    assert_eq!(count(&game, &Action::TradeAccept), 1);
    assert!(
        common::echoes(&game)
            .iter()
            .any(|e| e.starts_with("ItemBundle is valid: ")),
        "{:?}",
        common::echoes(&game)
    );
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains(&format!("Bob showed me: ({VEST})")), "{log}");
    // The finished child ends the trade; the parent goes on to leather.
    tick(&mut bot, &mut game, 6);
    assert!(game.actions.contains(&Action::TradeEnd));
    assert_eq!(
        bot.machine.current_name(),
        Some("BotInfinites_LeatherState")
    );
    // The job's file was saved with the item.
    let file = game
        .data_text("Coldeve/Bot/users/resumable/Bob.json")
        .unwrap_or_default()
        + &game
            .data_text("Coldeve/Bot/users/Bob.json")
            .unwrap_or_default();
    assert!(file.contains(&VEST.to_string()), "{file}");
}

#[test]
fn a_tinkerable_target_sets_the_jobs_tinker_count() {
    let (mut bot, mut game, bundle) = awaiting(CraftMode::WeaponTinkering);
    let sword = GameObject {
        id: SWORD,
        name: "Sword".to_owned(),
        object_class: ObjectClass::MeleeWeapon,
        has_id_data: true,
        ..GameObject::default()
    }
    .with_long(LongKey::Workmanship, 6)
    .with_long(LongKey::NumberTimesTinkered, 4);
    bot.on_event(
        &mut game,
        &BotEvent::TradeItemAdded {
            item: SWORD,
            side: 2,
        },
    );
    // Unknown to the client when added: appraised.
    assert_eq!(count(&game, &Action::RequestId(SWORD)), 1);
    game.add_object(sword);
    bot.on_event(
        &mut game,
        &BotEvent::ObjectChanged {
            id: SWORD,
            change: ObjectChange::IdentReceived,
        },
    );
    assert_eq!(bundle.borrow().tinker_count, 4);
    assert_eq!(bundle.borrow().items(), vec![SWORD]);
}

#[test]
fn an_item_that_already_had_identify_data_never_joins_the_job() {
    let (mut bot, mut game, bundle) = awaiting(CraftMode::WeaponTinkering);
    game.add_object(vest(true, 5));
    bot.on_event(
        &mut game,
        &BotEvent::TradeItemAdded {
            item: VEST,
            side: 2,
        },
    );
    assert_eq!(count(&game, &Action::RequestId(VEST)), 0);
    bot.on_event(&mut game, &BotEvent::TradeAccepted { target: BOB });
    tick(&mut bot, &mut game, 1);
    // §9 14: the job is empty, so it fails as a recipe with nothing in it.
    assert!(bundle.borrow().items().is_empty());
    assert!(told(
        &bot,
        &game,
        "I don't know how to make anything with those ingredients: "
    ));
    assert!(
        common::echoes(&game).contains(
            &"ItemBundle is invalid: I don't know how to make anything with those ingredients: "
                .to_owned()
        )
    );
    assert_eq!(count(&game, &Action::TradeAccept), 0);
    tick(&mut bot, &mut game, 6);
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_TradeCancelledState"),
        1
    );
    assert!(game.actions.contains(&Action::TradeEnd));
}

#[test]
fn an_invalid_item_resets_the_trade_and_starts_over_a_second_later() {
    let (mut bot, mut game, bundle) = awaiting(CraftMode::InfiniteLeather);
    // Not lootgen: no material.
    game.add_object(vest(false, 0));
    bot.on_event(
        &mut game,
        &BotEvent::TradeItemAdded {
            item: VEST,
            side: 2,
        },
    );
    game.add_object(vest(true, 0));
    bot.on_event(
        &mut game,
        &BotEvent::ObjectChanged {
            id: VEST,
            change: ObjectChange::IdentReceived,
        },
    );
    assert!(told(
        &bot,
        &game,
        "You can only add leather to lootgen items."
    ));
    assert_eq!(count(&game, &Action::TradeReset), 1);
    assert!(bundle.borrow().items().is_empty());
    // The server's reset names the bot: not ended.
    bot.on_event(&mut game, &BotEvent::TradeReset { trader: ME });
    assert!(!common::echoes(&game).contains(&"I am ending the trade.".to_owned()));
    assert_eq!(count(&game, &Action::TradeEnd), 0);
    // A second later the state starts over and asks again.
    tick(&mut bot, &mut game, 1000 / 60 - 2);
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_AwaitingItemsState"),
        1
    );
    tick(&mut bot, &mut game, 6);
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_AwaitingItemsState"),
        2
    );
}

#[test]
fn a_reset_by_the_customer_ends_the_trade_and_the_close_cancels_the_job() {
    let (mut bot, mut game, _) = awaiting(CraftMode::WeaponTinkering);
    bot.on_event(&mut game, &BotEvent::TradeReset { trader: BOB });
    assert!(common::echoes(&game).contains(&"I am ending the trade.".to_owned()));
    assert_eq!(count(&game, &Action::TradeEnd), 1);
    bot.on_event(&mut game, &BotEvent::TradeEnded { reason: 0 });
    assert!(told(
        &bot,
        &game,
        "The trade was cancelled, you will need to send me a command to start again."
    ));
    tick(&mut bot, &mut game, 6);
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_TradeCancelledState"),
        1
    );
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains("Got EndTrade: tradeAccepted? False"));
    assert!(log.contains("BotTradingState: ChangeState -> BotFinishState"));
}

#[test]
fn after_the_customers_accept_a_reset_or_close_is_ignored() {
    let (mut bot, mut game, _) = awaiting(CraftMode::WeaponTinkering);
    bot.on_event(&mut game, &BotEvent::TradeAccepted { target: BOB });
    bot.on_event(&mut game, &BotEvent::TradeReset { trader: BOB });
    bot.on_event(&mut game, &BotEvent::TradeEnded { reason: 0 });
    assert!(!common::echoes(&game).contains(&"I am ending the trade.".to_owned()));
    assert!(!told(
        &bot,
        &game,
        "The trade was cancelled, you will need to send me a command to start again."
    ));
}

#[test]
fn awaiting_warns_at_90_s_and_gives_up_at_120_s() {
    let (mut bot, mut game, _) = awaiting(CraftMode::WeaponTinkering);
    let warning = "This bot session will timeout in 30 seconds unless you complete the trade.";
    tick(&mut bot, &mut game, 88_000 / 60);
    assert!(!told(&bot, &game, warning));
    tick(&mut bot, &mut game, 3000 / 60);
    assert!(told(&bot, &game, warning));
    tick(&mut bot, &mut game, 30_000 / 60);
    assert!(told(&bot, &game, "This bot session has timed out."));
    assert!(game.actions.contains(&Action::TradeEnd));
    tick(&mut bot, &mut game, 6);
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_TradeCancelledState"),
        1
    );
    assert_eq!(
        said(&bot, &game)
            .iter()
            .filter(|l| l.contains(warning))
            .count(),
        1
    );
}

#[test]
fn the_whole_trade_times_out_after_180_s() {
    let (mut bot, mut game, _) = awaiting(CraftMode::InfiniteLeather);
    // Starting over at 110 s keeps the awaiting state alive past 180 s.
    tick(&mut bot, &mut game, 110_000 / 60);
    game.add_object(vest(false, 0));
    bot.on_event(
        &mut game,
        &BotEvent::TradeItemAdded {
            item: VEST,
            side: 2,
        },
    );
    bot.on_event(
        &mut game,
        &BotEvent::ObjectChanged {
            id: VEST,
            change: ObjectChange::IdentReceived,
        },
    );
    tick(&mut bot, &mut game, 72_000 / 60);
    assert!(told(
        &bot,
        &game,
        "The trade request timed out, probably because something went wrong.  Tell me 'lostitems' if you think I have something of yours."
    ));
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains("BotTradingState: ChangeState -> BotFinishState"));
}

#[test]
fn cancel_declines_finishes_and_the_orphaned_child_still_answers_the_close() {
    let (mut bot, mut game, _) = awaiting(CraftMode::WeaponTinkering);
    // Any player may cancel (§9 2).
    send_tell(&mut bot, &mut game, "Eve", "cancel");
    assert_eq!(count(&game, &Action::TradeDecline), 1);
    tick(&mut bot, &mut game, 3);
    assert_eq!(bot.machine.current_name(), Some("BotFinishState"));
    assert_eq!(bot.shared.orphaned_machines.len(), 1);
    // The child state was never exited: the trade's close still reaches it.
    bot.on_event(&mut game, &BotEvent::TradeEnded { reason: 0 });
    assert!(told(
        &bot,
        &game,
        "The trade was cancelled, you will need to send me a command to start again."
    ));
    // And a later reset by anyone still makes it end the trade.
    let ends = count(&game, &Action::TradeEnd);
    bot.on_event(&mut game, &BotEvent::TradeReset { trader: BOB });
    assert!(common::echoes(&game).contains(&"I am ending the trade.".to_owned()));
    assert_eq!(count(&game, &Action::TradeEnd), ends + 1);
}

#[test]
fn a_finished_trade_names_the_salvage_order() {
    let mut game = game();
    let mut bot = running(&mut game);
    let sword = GameObject {
        id: SWORD,
        name: "Sword".to_owned(),
        object_class: ObjectClass::MeleeWeapon,
        ..GameObject::default()
    };
    game.add_object(sword.clone());
    let salvage = |id: i32| GameObject {
        id,
        name: "Salvage".to_owned(),
        object_class: ObjectClass::Salvage,
        ..GameObject::default()
    };
    for n in 0..7 {
        game.add_object(salvage(0x7100_0000 + n));
    }
    let run = |bot: &mut DoThingsBot, game: &mut FakeGame, salvages: i32| {
        bot.with(game, |_, cx| {
            let mut b = ItemBundle::for_player(cx, "Bob");
            b.set_craft_mode(CraftMode::WeaponTinkering);
            b.add_world_object(cx, &sword, true);
            for n in 0..salvages {
                let o = cx.game.object(0x7100_0000 + n).unwrap();
                b.add_world_object(cx, &o, true);
            }
            "A, B".clone_into(&mut b.sorted_salvage_names);
            BotTradingFinishedState::try_new(cx, b.into_ref()).map(|_| ())
        })
    };
    assert!(run(&mut bot, &mut game, 1).is_ok());
    assert!(pending(&bot).is_empty());
    assert!(run(&mut bot, &mut game, 2).is_ok());
    assert!(run(&mut bot, &mut game, 7).is_ok());
    assert_eq!(
        pending(&bot),
        vec![
            "/tell Bob, I will apply the salvages to your Sword in this order: A, B",
            "/tell Bob, I will apply the salvages to your Sword in the following order:",
            "/tell Bob, A, B",
        ]
    );
    // Two salvages and no target: the original's constructor threw.
    game.remove_object(SWORD);
    assert!(run(&mut bot, &mut game, 2).is_err());
}

// ---- Giving items back. ----

/// A give-back job for Bob holding `items` (as a tinker job's end does).
fn give_back(items: &[GameObject]) -> (DoThingsBot, FakeGame, BundleRef) {
    let mut game = game();
    let mut bot = running(&mut game);
    bob_near(&mut game);
    for i in items {
        game.add_object(i.clone());
    }
    let items = items.to_vec();
    let bundle = start_trading(&mut bot, &mut game, CraftMode::GiveBackItems, |cx, b| {
        for i in &items {
            b.add_world_object(cx, i, true);
        }
    });
    tick(&mut bot, &mut game, 5);
    opened(&mut bot, &mut game);
    tick(&mut bot, &mut game, 2);
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_ReturnItemsState"),
        1
    );
    (bot, game, bundle)
}

fn owned_vest() -> GameObject {
    GameObject {
        is_owned: true,
        container: ME,
        ..vest(true, 5)
    }
}

#[test]
fn return_items_adds_accepts_and_a_completed_trade_marks_them_given() {
    let (mut bot, mut game, bundle) = give_back(&[owned_vest()]);
    tick(&mut bot, &mut game, 10);
    assert_eq!(count(&game, &Action::TradeAdd(VEST)), 1);
    assert_eq!(count(&game, &Action::TradeAccept), 0);
    // The server confirms the add: nothing left pending, the bot accepts.
    bot.on_event(
        &mut game,
        &BotEvent::TradeItemAdded {
            item: VEST,
            side: 1,
        },
    );
    assert_eq!(count(&game, &Action::TradeAccept), 1);
    // Bob accepts: accepted again.
    bot.on_event(&mut game, &BotEvent::TradeAccepted { target: BOB });
    assert_eq!(count(&game, &Action::TradeAccept), 2);
    // The bot's own accept is no reason to accept.
    bot.on_event(&mut game, &BotEvent::TradeAccepted { target: ME });
    assert_eq!(count(&game, &Action::TradeAccept), 2);
    // ACE after the exchange: completed, then a reset in the bot's own name.
    bot.on_event(&mut game, &BotEvent::TradeCompleted);
    bot.on_event(&mut game, &BotEvent::TradeReset { trader: ME });
    assert!(common::echoes(&game).contains(&format!("Item {VEST} marked as removed")));
    assert!(bundle.borrow().items().is_empty());
    assert!(told(
        &bot,
        &game,
        "You should have all of your items back.  If you don't think so, try the lostitems command or leave me a message."
    ));
    tick(&mut bot, &mut game, 6);
    assert!(game.actions.contains(&Action::TradeEnd));
    assert_eq!(bot.machine.current_name(), Some("BotFinishState"));
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains("itemsToAddToTrade size is 1"));
    assert!(log.contains("Attempting to add 1 items to the trade window"));
    assert!(log.contains(&format!("Got WorldFilter_ResetTrade: {ME} me:{ME}")));
    assert!(log.contains("Trade was ended, marking all items as given."));
}

#[test]
fn a_reset_by_the_customer_while_returning_ends_the_trade() {
    let (mut bot, mut game, bundle) = give_back(&[owned_vest()]);
    tick(&mut bot, &mut game, 10);
    bot.on_event(&mut game, &BotEvent::TradeReset { trader: BOB });
    assert_eq!(count(&game, &Action::TradeEnd), 1);
    assert!(told(
        &bot,
        &game,
        "It looks like you reset or ended the trade.  You will have to tell me 'lostitems' to get your items back."
    ));
    // Nothing marked given.
    assert_eq!(bundle.borrow().items(), vec![VEST]);
    tick(&mut bot, &mut game, 6);
    assert_eq!(bot.machine.current_name(), Some("BotFinishState"));
}

#[test]
fn the_trade_closing_while_returning_cancels() {
    let (mut bot, mut game, _) = give_back(&[owned_vest()]);
    bot.on_event(&mut game, &BotEvent::TradeEnded { reason: 0 });
    assert!(told(
        &bot,
        &game,
        "The trade was cancelled, tell me 'lostitems' and I will attempt to return your items again."
    ));
    tick(&mut bot, &mut game, 6);
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_TradeCancelledState"),
        1
    );
    assert_eq!(bot.machine.current_name(), Some("BotFinishState"));
}

#[test]
fn return_items_times_out_after_20_s() {
    let (mut bot, mut game, _) = give_back(&[owned_vest()]);
    // The add is never confirmed.
    tick(&mut bot, &mut game, 19_000 / 60);
    assert_eq!(count(&game, &Action::TradeAdd(VEST)), 1);
    tick(&mut bot, &mut game, 2000 / 60);
    assert!(told(
        &bot,
        &game,
        "The trade has timed out.  Tell me 'lostitems' to check for any items of yours that I still have."
    ));
}

#[test]
fn return_items_accepts_anyway_when_no_add_was_confirmed() {
    let (mut bot, mut game, _) = give_back(&[owned_vest()]);
    // The item left the pack after the list was taken.
    game.remove_object(VEST);
    tick(&mut bot, &mut game, 20);
    assert_eq!(count(&game, &Action::TradeAdd(VEST)), 0);
    assert_eq!(count(&game, &Action::TradeAccept), 1);
    assert!(told(
        &bot,
        &game,
        "I was unable to confirm I gave you your items back.  Tell me 'lostitems' to check for any items of yours that I still have."
    ));
}

#[test]
fn nothing_to_return_finishes_at_once() {
    let (mut bot, mut game, _) = give_back(&[]);
    tick(&mut bot, &mut game, 6);
    assert!(told(
        &bot,
        &game,
        "You should have all of your items back.  If you don't think so, try the lostitems command or leave me a message."
    ));
    assert_eq!(bot.machine.current_name(), Some("BotFinishState"));
}

#[test]
fn lostitems_trades_back_what_the_customer_ever_handed_over() {
    let mut game = game();
    let mut bot = running(&mut game);
    bob_near(&mut game);
    game.add_object(owned_vest());
    game.data.insert(
        "Coldeve/Bot/users/Bob.json".to_owned(),
        format!(
            "{{\"PlayerName\": \"Bob\", \"itemDescriptions\": {{\"{VEST}\": \"Leather Vest:0\"}}}}"
        )
        .into_bytes(),
    );
    send_tell(&mut bot, &mut game, "Bob", "lostitems");
    tick(&mut bot, &mut game, 5);
    assert_eq!(count(&game, &Action::TradeOpen(BOB)), 1);
    opened(&mut bot, &mut game);
    tick(&mut bot, &mut game, 12);
    assert_eq!(count(&game, &Action::TradeAdd(VEST)), 1);
}

#[test]
fn rations_open_a_trade_as_a_give_back() {
    let mut game = game();
    let mut bot = running(&mut game);
    bob_near(&mut game);
    let bundle = start_trading(&mut bot, &mut game, CraftMode::InfiniteRations, |_, _| {});
    tick(&mut bot, &mut game, 5);
    opened(&mut bot, &mut game);
    assert_eq!(bundle.borrow().craft_mode(), CraftMode::GiveBackItems);
    tick(&mut bot, &mut game, 2);
    assert_eq!(
        entered(&mut bot, &mut game, "BotTrading_ReturnItemsState"),
        1
    );
}

#[test]
fn the_bots_own_accept_reaches_an_orphaned_awaiting_state_which_then_stays_quiet() {
    let (mut bot, mut game, _) = awaiting(CraftMode::WeaponTinkering);
    send_tell(&mut bot, &mut game, "Bob", "cancel");
    tick(&mut bot, &mut game, 3);
    assert_eq!(bot.shared.orphaned_machines.len(), 1);
    // A later trade: the server echoes the bot's own acceptance (ACE sends
    // AcceptTrade with the accepter's id to both players); the host reports
    // it as the own acceptance.
    game.trade.is_open = true;
    own_accept(&mut bot, &mut game);
    // Decal raised AcceptTrade for it: the orphan counts the trade
    // accepted and ignores the completed trade's reset and close.
    let ends = count(&game, &Action::TradeEnd);
    bot.on_event(&mut game, &BotEvent::TradeReset { trader: ME });
    bot.on_event(&mut game, &BotEvent::TradeEnded { reason: 0 });
    assert!(!common::echoes(&game).contains(&"I am ending the trade.".to_owned()));
    assert_eq!(count(&game, &Action::TradeEnd), ends);
    assert!(!told(
        &bot,
        &game,
        "The trade was cancelled, you will need to send me a command to start again."
    ));
}

#[test]
fn the_bots_own_accept_is_raised_for_each_acceptance_the_server_reports() {
    let (mut bot, mut game, _) = give_back(&[owned_vest()]);
    tick(&mut bot, &mut game, 10);
    bot.on_event(
        &mut game,
        &BotEvent::TradeItemAdded {
            item: VEST,
            side: 1,
        },
    );
    // Two acceptances of the bot's own in the same trade: Decal raised
    // AcceptTrade for each.
    own_accept(&mut bot, &mut game);
    tick(&mut bot, &mut game, 1);
    own_accept(&mut bot, &mut game);
    tick(&mut bot, &mut game, 2);
    host_event(
        &mut bot,
        &mut game,
        &Event::Trade(TradeEvent::PartnerAccepted(to_sdk_id(BOB))),
    );
    let log = debug_log(&mut bot, &mut game);
    assert_eq!(
        log.matches(&format!("Got AcceptTrade: {ME} me: {ME}"))
            .count(),
        2
    );
    assert_eq!(
        log.matches(&format!("Got AcceptTrade: {BOB} me: {ME}"))
            .count(),
        1
    );
    // Own accepts ignored, the partner's answered.
    assert_eq!(count(&game, &Action::TradeAccept), 2);
}

/// What the host reports, through the plugin's own translation.
fn host_event(bot: &mut DoThingsBot, game: &mut FakeGame, event: &Event) {
    for e in HostGame::translate(event) {
        bot.on_event(game, &e);
    }
}

/// The server's echo of the bot's own acceptance.
fn own_accept(bot: &mut DoThingsBot, game: &mut FakeGame) {
    host_event(
        bot,
        game,
        &Event::Trade(TradeEvent::OwnAccepted(to_sdk_id(ME))),
    );
}

#[test]
fn the_servers_close_reason_is_logged_with_the_trades_end() {
    let (mut bot, mut game, _) = give_back(&[owned_vest()]);
    tick(&mut bot, &mut game, 10);
    host_event(
        &mut bot,
        &mut game,
        &Event::Trade(TradeEvent::CloseReason(5)),
    );
    host_event(&mut bot, &mut game, &Event::Trade(TradeEvent::Closed));
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains("Got WorldFilter_EndTrade: 5"), "{log}");
    // A close the server gave no reason for logs 0, not the last reason.
    let (mut bot, mut game, _) = give_back(&[owned_vest()]);
    tick(&mut bot, &mut game, 10);
    host_event(&mut bot, &mut game, &Event::Trade(TradeEvent::Closed));
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains("Got WorldFilter_EndTrade: 0"), "{log}");
}
