//! Slice B3: the portal bot over the fake game (§4.4): the tie spells with
//! their headings, portal gems, the 20 s timeout, and the low-gem warning.

mod common;

use dothingsbot::bot::DoThingsBot;
use dothingsbot::bundle::{CraftMode, ItemBundle};
use dothingsbot::components;
use dothingsbot::fsm::Machine;
use dothingsbot::game::fake::{Action, FakeGame};
use dothingsbot::game::{CombatMode, GameObject, LongKey, ObjectClass};
use dothingsbot::states::summon_portal::BotSummonPortalState;

use common::{ME, game, pending, running, send_tell, tick};

const GEM: i32 = 0x7200_0001;

fn said(bot: &DoThingsBot, game: &FakeGame) -> Vec<String> {
    let mut lines = game.submitted();
    lines.extend(pending(bot));
    lines
}

fn debug_log(bot: &mut DoThingsBot, game: &mut FakeGame) -> String {
    bot.flush(game);
    game.data
        .iter()
        .filter(|(k, _)| k.contains("/logs/debug."))
        .map(|(_, v)| String::from_utf8_lossy(v).into_owned())
        .collect()
}

fn portal_bot(gems: &[&str]) -> (DoThingsBot, FakeGame) {
    let mut game = game();
    let mut bot = running(&mut game);
    let gems: Vec<String> = gems.iter().map(|g| (*g).to_owned()).collect();
    bot.with(&mut game, |_, cx| {
        let dothingsbot::bot::Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.portals.enabled, true);
        config.set(cx.game, log, |v| &mut v.portals.portal_gems, gems);
    });
    (bot, game)
}

fn town_gem(stack: i32) -> GameObject {
    GameObject {
        id: GEM,
        name: "Town Gem".to_owned(),
        object_class: ObjectClass::Gem,
        container: ME,
        is_owned: true,
        ..GameObject::default()
    }
    .with_long(LongKey::StackCount, stack)
    .with_long(LongKey::StackMax, 100)
}

#[test]
fn primary_faces_its_heading_announces_casts_157_and_finishes() {
    let (mut bot, mut game) = portal_bot(&[]);
    send_tell(&mut bot, &mut game, "Bob", "primary");
    tick(&mut bot, &mut game, 8);
    assert_eq!(bot.machine.current_name(), Some("BotSummonPortalState"));
    // Compass degrees, passed through: 315 = north-west.
    assert!(game.actions.contains(&Action::FaceHeading(315.0)));
    let lines = said(&bot, &game);
    assert!(lines.contains(&"/tell Bob, I am summoning a portal to Somewhere.".to_owned()));
    assert!(lines.contains(&"/say I am summoning a portal to Somewhere.".to_owned()));
    // Every 2 s: magic mode first.
    tick(&mut bot, &mut game, 2100 / 60);
    assert!(
        game.actions
            .contains(&Action::SetCombatMode(CombatMode::Magic))
    );
    assert!(!game.actions.iter().any(|a| matches!(a, Action::Cast(..))));
    game.combat_mode = CombatMode::Magic;
    tick(&mut bot, &mut game, 2100 / 60);
    assert!(game.actions.contains(&Action::Cast(157, ME)));
    // Then peace, then the stat and the finish.
    tick(&mut bot, &mut game, 2600 / 60);
    assert!(
        game.actions
            .contains(&Action::SetCombatMode(CombatMode::Peace))
    );
    game.combat_mode = CombatMode::Peace;
    game.clear_actions();
    tick(&mut bot, &mut game, 2100 / 60);
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains("BotSummonPortalState: ChangeState -> BotFinishState"));
    // Leaving faces the default heading again.
    assert!(game.actions.contains(&Action::FaceHeading(0.0)));
    let file = game
        .data_text("Coldeve/Bot/users/Bob.json")
        .unwrap_or_default();
    assert!(file.contains("\"Somewhere\": 1"), "{file}");
    // One cast only.
    assert!(!game.actions.iter().any(|a| matches!(a, Action::Cast(..))));
}

#[test]
fn secondary_casts_2648_facing_45() {
    let (mut bot, mut game) = portal_bot(&[]);
    game.combat_mode = CombatMode::Magic;
    send_tell(&mut bot, &mut game, "Bob", "secondary");
    tick(&mut bot, &mut game, 8 + 2100 / 60);
    assert!(game.actions.contains(&Action::FaceHeading(45.0)));
    assert!(game.actions.contains(&Action::Cast(2648, ME)));
    assert!(
        said(&bot, &game).contains(&"/say I am summoning a portal to Somewhere else.".to_owned())
    );
}

#[test]
fn a_gem_faces_its_heading_waits_while_busy_and_is_used() {
    let (mut bot, mut game) = portal_bot(&["Town|Town Gem|90|1234"]);
    game.add_object(town_gem(3));
    game.busy = true;
    // Commands are lower-cased keys.
    send_tell(&mut bot, &mut game, "Bob", "town");
    tick(&mut bot, &mut game, 6);
    assert_eq!(bot.machine.current_name(), Some("BotSummonPortalState"));
    assert!(game.actions.contains(&Action::FaceHeading(90.0)));
    let lines = said(&bot, &game);
    assert!(lines.contains(&"/tell Bob, I am using a Town Gem.".to_owned()));
    assert!(lines.contains(&"/say I am using a Town Gem.".to_owned()));
    tick(&mut bot, &mut game, 2100 / 60);
    assert!(!game.actions.contains(&Action::UseItem(GEM)));
    game.busy = false;
    tick(&mut bot, &mut game, 2100 / 60);
    assert!(game.actions.contains(&Action::UseItem(GEM)));
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains("BotSummonPortalState: ChangeState -> BotFinishState"));
    let file = game
        .data_text("Coldeve/Bot/users/Bob.json")
        .unwrap_or_default();
    assert!(file.contains("\"Town Gem\": 1"), "{file}");
}

#[test]
fn out_of_gems_says_so_and_finishes() {
    let (mut bot, mut game) = portal_bot(&["town|Town Gem|90|1234"]);
    send_tell(&mut bot, &mut game, "Bob", "town");
    tick(&mut bot, &mut game, 6 + 2100 / 60);
    assert!(said(&bot, &game).contains(&"/tell Bob, Sorry, I am out of Town Gem".to_owned()));
    assert!(!game.actions.contains(&Action::UseItem(GEM)));
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains("BotSummonPortalState: ChangeState -> BotFinishState"));
}

#[test]
fn an_unknown_gem_command_bails() {
    let (mut bot, mut game) = portal_bot(&["town|Town Gem|90|1234"]);
    bot.with(&mut game, |m: &mut Machine, cx| {
        let mut b = ItemBundle::for_player(cx, "Bob");
        b.set_craft_mode(CraftMode::PortalGem);
        b.set_portal_command("nowhere");
        let s = BotSummonPortalState::new(cx, b.into_ref());
        m.change_state(cx, Box::new(s));
    });
    tick(&mut bot, &mut game, 3);
    assert!(
        said(&bot, &game)
            .contains(&"/tell Bob, Invalid portal gem command... something went wrong.".to_owned())
    );
}

#[test]
fn twenty_seconds_without_a_cast_gives_up() {
    let (mut bot, mut game) = portal_bot(&[]);
    // Magic mode never comes.
    send_tell(&mut bot, &mut game, "Bob", "primary");
    tick(&mut bot, &mut game, 8 + 20_000 / 60);
    assert!(said(&bot, &game).contains(
        &"/tell Bob, Something went wrong, I was unable to summon the portal.".to_owned()
    ));
    let log = debug_log(&mut bot, &mut game);
    assert!(log.contains("BotSummonPortalState: ChangeState -> EquipItemsState"));
    assert!(!game.actions.iter().any(|a| matches!(a, Action::Cast(..))));
}

#[test]
fn a_low_gem_count_joins_the_component_warning() {
    let (mut bot, mut game) = portal_bot(&["town|Town Gem|90|1234"]);
    game.add_object(town_gem(3));
    let (low, message) = bot.with(&mut game, |_, cx| {
        (
            components::is_low_on_comps(cx),
            components::low_component_announcement(cx),
        )
    });
    assert!(low);
    assert!(
        message.ends_with(". I am running low on: Town Gems"),
        "{message}"
    );
    game.add_object(town_gem(30));
    let message = bot.with(&mut game, |_, cx| {
        components::low_component_announcement(cx)
    });
    assert!(!message.contains("Town Gem"), "{message}");
}
