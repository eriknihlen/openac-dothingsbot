//! `BotCraftingState` over the fake game (§4.3.5, §4.3.6): recipe found or
//! chosen, steps applied, craft questions asked or answered, products
//! captured, missing tools, cancel, timeouts, pause and time limit, resume.

mod b2_common;
mod common;

use dothingsbot::bot::DoThingsBot;
use dothingsbot::bundle::{BundleRef, CraftMode};
use dothingsbot::commands::PlayerCommand;
use dothingsbot::game::fake::{Action, FakeGame};
use dothingsbot::game::{BotEvent, GameObject, LongKey, ObjectClass};
use dothingsbot::recipes::{Recipe, RecipeStep};
use dothingsbot::states::crafting::BotCraftingState;

use b2_common::{ask, chat, configure, game, job, owned, running, start_in, tick_until, told_bob};
use common::{send_tell, tick};

const AQUA_SUCCESS: &str = "The pyreal dissolves in the aqua incanta enhancing the magic.";

fn stack(id: i32, name: &str, count: i32) -> GameObject {
    owned(id, name, ObjectClass::Misc)
        .with_long(LongKey::StackCount, count)
        .with_long(LongKey::StackMax, 100)
}

fn aqua_items() -> Vec<GameObject> {
    vec![
        stack(401, "Concentrated Aqua Incanta", 1),
        stack(402, "Pyreal Mote", 1),
    ]
}

/// Bob's craft started in the crafting state, after `setup`.
fn craft(
    items: &[GameObject],
    setup: impl FnOnce(&mut DoThingsBot, &mut FakeGame),
) -> (FakeGame, DoThingsBot, BundleRef) {
    let mut game = game();
    let mut bot = running(&mut game);
    setup(&mut bot, &mut game);
    let bundle = job(&mut bot, &mut game, CraftMode::Crafting, items);
    let b = bundle.clone();
    start_in(&mut bot, &mut game, |cx| {
        Box::new(BotCraftingState::new(cx, b))
    });
    tick(&mut bot, &mut game, 3);
    assert!(bot.machine.is_in_state("BotCraftingState"));
    (game, bot, bundle)
}

fn skip_at_100(on: bool) -> impl FnOnce(&mut DoThingsBot, &mut FakeGame) {
    move |bot, game| {
        configure(bot, game, |c, g, l| {
            c.set(g, l, |v| &mut v.craft_bot.skip_max_success_confirmation, on);
        });
    }
}

#[test]
fn a_single_recipe_is_crafted_and_the_product_goes_back() {
    let (mut game, mut bot, bundle) = craft(&aqua_items(), skip_at_100(true));
    assert_eq!(bundle.borrow().job_type(), "craft");
    assert!(common::echoes(&game).contains(
        &"Finding recipes for ingredients: Concentrated Aqua Incanta, Pyreal Mote".to_owned()
    ));
    tick(&mut bot, &mut game, 8);
    assert!(
        told_bob(&bot, &game)
            .contains(&"I will craft the following recipe: Aqua Vitae (15)".to_owned())
    );
    assert!(game.actions.contains(&Action::ApplyItem(401, 402)));
    let text = "You determine that you have a 100 percent chance to succeed.";
    ask(&mut bot, &mut game, 5, text);
    assert!(common::echoes(&game).contains(&format!("I got: {text}")));
    tick(&mut bot, &mut game, 3);
    assert!(game.actions.contains(&Action::AnswerDialog(5, true)));
    chat(&mut bot, &mut game, AQUA_SUCCESS, 0);
    assert_eq!(
        bundle.borrow().recipe_ingredients.summary(),
        "Aqua Vitae x15"
    );
    // The product appears; the ingredients are gone.
    game.remove_object(401);
    game.remove_object(402);
    game.add_object(stack(403, "Aqua Vitae", 15));
    bot.on_event(&mut game, &BotEvent::ObjectCreated { id: 403 });
    assert!(bundle.borrow().items().contains(&403));
    tick_until(&mut bot, &mut game, "BotTradingState", 80);
    let told = told_bob(&bot, &game);
    assert!(
        told.iter()
            .any(|t| t.starts_with("Your craft session has finished, I crafted 1 items in ")),
        "{told:?}"
    );
    assert_eq!(bundle.borrow().craft_mode(), CraftMode::GiveBackItems);
    let data = bundle.borrow().player_data.clone().unwrap();
    assert_eq!(data.recipe, "Aqua Vitae (15)");
}

#[test]
fn the_customer_is_asked_unless_they_said_always() {
    let (mut game, mut bot, _) = craft(&aqua_items(), skip_at_100(false));
    tick(&mut bot, &mut game, 8);
    let text = "You determine that you have a 100 percent chance to succeed.";
    ask(&mut bot, &mut game, 5, text);
    assert_eq!(
        told_bob(&bot, &game).last().map(String::as_str),
        Some("I have a 100 percent chance to succeed.'. Respond with 'go', 'always', or 'cancel'.")
    );
    tick(&mut bot, &mut game, 3);
    assert!(!game.actions.contains(&Action::AnswerDialog(5, true)));
    send_tell(&mut bot, &mut game, "Bob", "go");
    assert!(game.actions.contains(&Action::AnswerDialog(5, true)));
    ask(&mut bot, &mut game, 6, text);
    send_tell(&mut bot, &mut game, "Bob", "always");
    assert!(game.actions.contains(&Action::AnswerDialog(6, true)));
    let asked = told_bob(&bot, &game).len();
    ask(&mut bot, &mut game, 7, text);
    assert_eq!(told_bob(&bot, &game).len(), asked);
    tick(&mut bot, &mut game, 3);
    assert!(game.actions.contains(&Action::AnswerDialog(7, true)));
    // Another question is only echoed.
    ask(&mut bot, &mut game, 8, "Sell it?");
    assert!(common::echoes(&game).contains(&"Did not match: Sell it?".to_owned()));
}

fn simple_recipe(name: &str) -> Recipe {
    Recipe::new(
        name,
        vec![RecipeStep {
            use_: "A".to_owned(),
            on: "B".to_owned(),
            result: "C".to_owned(),
            success_message: "You make C".to_owned(),
            fail_message: "You fail".to_owned(),
            success_amount: 1,
            success_destroy_source_amount: 1,
            success_destroy_target_amount: 1,
            fail_destroy_source_amount: 1,
            fail_destroy_target_amount: 1,
            ..RecipeStep::default()
        }],
    )
}

#[test]
fn several_recipes_are_offered_by_number() {
    let items = [
        owned(1, "A", ObjectClass::Misc),
        owned(2, "B", ObjectClass::Misc),
    ];
    let (mut game, mut bot, bundle) = craft(&items, |bot, game| {
        b2_common::shared(bot, game, |s| {
            s.recipes.recipes = vec![simple_recipe("First"), simple_recipe("Second")];
        });
    });
    send_tell(&mut bot, &mut game, "Bob", "pie");
    send_tell(&mut bot, &mut game, "Bob", "3");
    send_tell(&mut bot, &mut game, "Bob", "2");
    tick(&mut bot, &mut game, 8);
    assert_eq!(
        told_bob(&bot, &game),
        [
            "I am able to make multiple recipes with those ingredients.  Please respond with a number from the following list of recipes to make: ",
            "1) First 2) Second",
            "Invalid choice, please respond with a number from this list: eg '/tell Bot, 1'",
            "1) First 2) Second",
            "Invalid choice, please respond with a number from this list: eg '/tell Bot, 1'",
            "1) First 2) Second",
            "I will craft the following recipe: Second",
        ]
    );
    assert_eq!(
        bundle.borrow().player_data.as_ref().unwrap().recipe,
        "Second"
    );
    assert!(game.actions.contains(&Action::ApplyItem(1, 2)));
    // A failed step reports the tally.
    chat(&mut bot, &mut game, "You fail to make it", 0);
    assert_eq!(
        told_bob(&bot, &game).last().map(String::as_str),
        Some("RecipeIngredients now: ")
    );
}

#[test]
fn a_missing_tool_is_named_with_where_to_get_it() {
    let items = [
        owned(1, "Wedding Cake Figures", ObjectClass::Misc),
        owned(2, "Cake Batter", ObjectClass::Misc),
    ];
    let (mut game, mut bot, _) = craft(&items, |_, _| {});
    tick_until(&mut bot, &mut game, "BotTradingState", 20);
    assert_eq!(
        told_bob(&bot, &game).last().map(String::as_str),
        Some(
            "I am missing the tools 'Baking Pan' in order to craft 'Wedding Cake'.  can be purchased from Grocer Riku Ryu at 61.8S, 81.8E in Mayoi"
        )
    );
}

#[test]
fn cancel_declines_and_gives_back() {
    let (mut game, mut bot, bundle) = craft(&aqua_items(), skip_at_100(false));
    tick(&mut bot, &mut game, 8);
    ask(&mut bot, &mut game, 5, "You have a 50% chance of x.");
    send_tell(&mut bot, &mut game, "Eve", "cancel");
    assert!(told_bob(&bot, &game).contains(&"I am cancelling this crafting session.".to_owned()));
    assert!(game.actions.contains(&Action::AnswerDialog(5, false)));
    tick_until(&mut bot, &mut game, "BotTradingState", 4);
    assert_eq!(bundle.borrow().craft_mode(), CraftMode::GiveBackItems);
}

#[test]
fn fifteen_quiet_seconds_time_the_session_out() {
    let (mut game, mut bot, _) = craft(&aqua_items(), skip_at_100(false));
    tick(&mut bot, &mut game, 15_400 / 60);
    assert!(told_bob(&bot, &game).contains(&"The crafting request timed out.".to_owned()));
    tick_until(&mut bot, &mut game, "BotTradingState", 4);
}

#[test]
fn a_tinker_in_the_queue_pauses_the_craft_and_keeps_the_job_resumable() {
    let (mut game, mut bot, bundle) = craft(&aqua_items(), |bot, game| {
        configure(bot, game, |c, g, l| {
            c.set(
                g,
                l,
                |v| &mut v.craft_bot.pause_session_for_other_jobs,
                true,
            );
        });
        b2_common::shared(bot, game, |s| {
            s.queue.push(PlayerCommand::new("Eve", "tinker"));
        });
    });
    tick(&mut bot, &mut game, 8);
    chat(&mut bot, &mut game, AQUA_SUCCESS, 0);
    tick_until(&mut bot, &mut game, "BotFinishState", 30);
    assert!(told_bob(&bot, &game).contains(
        &"I am pausing your crafting job for a higher priority job, I'll message you when your job is finished.".to_owned()
    ));
    assert!(bundle.borrow().is_paused);
    assert!(
        game.data
            .contains_key("Coldeve/Bot/users/resumable/Bob.json")
    );
}

#[test]
fn the_time_limit_message_shows_the_limit_a_thousand_times_too_long() {
    let (mut game, mut bot, _) = craft(&aqua_items(), |bot, game| {
        configure(bot, game, |c, g, l| {
            c.set(
                g,
                l,
                |v| &mut v.craft_bot.limit_crafting_sessions_to_seconds,
                1,
            );
        });
    });
    tick(&mut bot, &mut game, 25);
    chat(&mut bot, &mut game, AQUA_SUCCESS, 0);
    tick_until(&mut bot, &mut game, "BotTradingState", 30);
    assert!(
        common::echoes(&game)
            .contains(&"Crafting session has hit its time limit of 16m 40s".to_owned())
    );
    assert!(told_bob(&bot, &game).contains(
        &"Your crafting session has hit the session time limit of 16m 40s, please come pick up your items.".to_owned()
    ));
}

#[test]
fn every_new_object_but_a_tool_is_taken_as_the_customers() {
    let (mut game, mut bot, bundle) = craft(&aqua_items(), skip_at_100(true));
    game.add_object(owned(600, "Gift Rock", ObjectClass::Misc));
    bot.on_event(&mut game, &BotEvent::ObjectCreated { id: 600 });
    game.add_object(owned(601, "Baking Pan", ObjectClass::Misc));
    bot.on_event(&mut game, &BotEvent::ObjectCreated { id: 601 });
    let items = bundle.borrow().items();
    assert!(items.contains(&600));
    assert!(!items.contains(&601));
}

#[test]
fn a_resumed_craft_takes_its_saved_recipe_without_announcing_it() {
    let (mut game, mut bot, _) = craft(&aqua_items(), |bot, game| {
        // Bob's job was paused with its recipe saved.
        bot.with(game, |_, cx| {
            let mut b = dothingsbot::bundle::ItemBundle::for_player(cx, "Bob");
            b.player_data.as_mut().unwrap().recipe = "Aqua Vitae (15)".to_owned();
            b.save_player_data(cx);
            b.mark_as_active(cx);
        });
    });
    tick(&mut bot, &mut game, 8);
    assert!(game.actions.contains(&Action::ApplyItem(401, 402)));
    assert!(
        !told_bob(&bot, &game)
            .iter()
            .any(|t| t.starts_with("I will craft"))
    );
    assert!(
        !common::echoes(&game)
            .iter()
            .any(|e| e.starts_with("Finding recipes"))
    );
}
