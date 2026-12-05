//! Slice B1, the states: self-buffing (`BotBuffingState`,
//! `BotBuffing_EnsureBuffedState`, `Finished`, §3.4) and buffing a
//! customer (`BotBuffState`, §4.1.7), over the fake game, replies verbatim.

mod common;
#[path = "b1_fixtures.rs"]
mod fixtures;

use dothingsbot::bot::{DoThingsBot, Shared};
use dothingsbot::bundle::ItemBundle;
use dothingsbot::fsm::Machine;
use dothingsbot::game::fake::{Action, FakeGame};
use dothingsbot::game::{BotEvent, CombatMode, Enchantment, GameObject, Vitals};
use dothingsbot::player_data::PlayerData;
use dothingsbot::states::start::BotStartState;
use dothingsbot::storage::Paths;

use common::{send_tell, tick};
use fixtures::{CUST, ME, id};

const TWO: &str = "<profile><spell family=\"STRENGTH\" /><spell family=\"FOCUS\" /></profile>";

/// A buffer with the shipped profiles, its four bot profiles strength and
/// focus, in magic mode.
fn setup() -> FakeGame {
    let mut game = common::game();
    fixtures::make_buffer(&mut game);
    fixtures::ship_profiles(&mut game);
    for p in ["idle", "buff", "tinker", "crafting"] {
        fixtures::data_profile(&mut game, &format!("BotProfiles/{p}.xml"), TWO);
    }
    game.combat_mode = CombatMode::Magic;
    game
}

/// Long-lasting self buffs: nothing to refresh.
fn buffed(game: &mut FakeGame) {
    game.enchantments = [id::STRENGTH_SELF_VII, id::FOCUS_SELF_VII]
        .iter()
        .map(|&spell_id| Enchantment {
            spell_id,
            seconds_remaining: 3000.0,
            duration: 3600.0,
            caster_id: ME,
        })
        .collect();
}

fn running(game: &mut FakeGame) -> DoThingsBot {
    let mut bot = common::running(game);
    bot.with(game, |_, cx| {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.buff_bot.enabled, true);
    });
    bot
}

fn chat(bot: &mut DoThingsBot, game: &mut FakeGame, text: &str) {
    bot.on_event(
        game,
        &BotEvent::Chat {
            text: text.to_owned(),
            color: 7,
        },
    );
}

/// Every tell sent or waiting, oldest first.
fn told(bot: &DoThingsBot, game: &FakeGame) -> Vec<String> {
    let mut all: Vec<String> = game
        .submitted()
        .into_iter()
        .filter(|s| s.starts_with("/tell "))
        .collect();
    all.extend(common::pending(bot));
    all
}

fn casts(game: &FakeGame) -> Vec<(i32, i32)> {
    game.actions
        .iter()
        .filter_map(|a| match a {
            Action::Cast(s, t) => Some((*s, *t)),
            _ => None,
        })
        .collect()
}

/// Ticks until the machine is in `state` (at most `max` ticks).
fn until(bot: &mut DoThingsBot, game: &mut FakeGame, state: &str, max: usize) {
    for _ in 0..max {
        if bot.machine.is_in_state(state) {
            return;
        }
        tick(bot, game, 1);
    }
    panic!("never reached {state}; in {:?}", bot.machine.current_name());
}

/// Ticks until a new cast or `max` ticks.
fn until_cast(bot: &mut DoThingsBot, game: &mut FakeGame, max: usize) -> Option<(i32, i32)> {
    let before = casts(game).len();
    for _ in 0..max {
        tick(bot, game, 1);
        let all = casts(game);
        if all.len() > before {
            return all.last().copied();
        }
    }
    None
}

// ---- Self-buffing. ----

#[test]
fn idle_self_buffs_each_spell_once_then_re_equips_idle() {
    let mut game = setup();
    let mut bot = running(&mut game);
    game.clear_actions();
    // The idle check finds both spells missing.
    until(&mut bot, &mut game, "BotBuffingState", 20);
    assert_eq!(
        until_cast(&mut bot, &mut game, 20),
        Some((id::STRENGTH_SELF_VII, ME))
    );
    // Not ready until the server's use-done (or 2 s): no second cast.
    assert_eq!(until_cast(&mut bot, &mut game, 10), None);
    chat(
        &mut bot,
        &mut game,
        "You cast Strength Self VII on yourself",
    );
    bot.on_event(&mut game, &BotEvent::UseDone);
    assert_eq!(
        until_cast(&mut bot, &mut game, 10),
        Some((id::FOCUS_SELF_VII, ME))
    );
    chat(&mut bot, &mut game, "Your spell fizzled.");
    chat(&mut bot, &mut game, "You cast Focus Self VII on yourself");
    bot.on_event(&mut game, &BotEvent::UseDone);
    // Done: peace mode first (not a customer's buff job).
    tick(&mut bot, &mut game, 20);
    assert!(bot.machine.is_in_state("BotBuffingState"));
    assert!(
        game.actions
            .contains(&Action::SetCombatMode(CombatMode::Peace))
    );
    game.combat_mode = CombatMode::Peace;
    until(&mut bot, &mut game, "BotIdleState", 40);
    assert_eq!(casts(&game).len(), 2);
    assert_eq!(bot.shared.stats.self_buffs_casted, 2);
    assert_eq!(bot.shared.stats.fizzles, 1);
}

#[test]
fn a_cast_without_use_done_is_retried_after_2_s_and_fast_cast_taps_stop() {
    let mut game = setup();
    let mut bot = running(&mut game);
    bot.with(&mut game, |_, cx| {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.bot.fast_cast_self_buffs, true);
    });
    until(&mut bot, &mut game, "BotBuffingState", 20);
    assert_eq!(
        until_cast(&mut bot, &mut game, 20),
        Some((id::STRENGTH_SELF_VII, ME))
    );
    game.clear_actions();
    // No cast line, no use-done: the stop key every think, then the same
    // spell again after 2 s.
    assert_eq!(
        until_cast(&mut bot, &mut game, 60),
        Some((id::STRENGTH_SELF_VII, ME))
    );
    let stops = game
        .actions
        .iter()
        .filter(|a| **a == Action::StopMoving)
        .count();
    assert!(stops >= 5, "{stops}");
}

#[test]
fn fresh_spells_are_left_alone_and_low_stamina_is_restored_first() {
    let mut game = setup();
    // Strength has 10 minutes left (refresh at 5): only focus is cast.
    game.enchantments = vec![Enchantment {
        spell_id: id::STRENGTH_SELF_VII,
        seconds_remaining: 600.0,
        duration: 3600.0,
        caster_id: ME,
    }];
    game.vitals = Vitals {
        stamina: 10,
        max_stamina: 100,
        mana: 100,
        max_mana: 100,
    };
    let mut bot = running(&mut game);
    until(&mut bot, &mut game, "BotBuffingState", 20);
    assert_eq!(
        until_cast(&mut bot, &mut game, 20),
        Some((id::REVITALIZE_SELF_VI, ME))
    );
    game.vitals.stamina = 100;
    bot.on_event(&mut game, &BotEvent::UseDone);
    assert_eq!(
        until_cast(&mut bot, &mut game, 60),
        Some((id::FOCUS_SELF_VII, ME))
    );
}

#[test]
fn a_force_buff_recasts_every_wanted_spell() {
    let mut game = setup();
    buffed(&mut game);
    let mut bot = running(&mut game);
    tick(&mut bot, &mut game, 3);
    let mut bundle = ItemBundle::new();
    bundle.set_force_buff_mode(true);
    let bundle = bundle.into_ref();
    bot.with(&mut game, |m: &mut Machine, cx| {
        let s = BotStartState::new(cx, bundle.clone());
        m.change_state(cx, Box::new(s));
    });
    until(&mut bot, &mut game, "BotBuffingState", 20);
    assert_eq!(
        until_cast(&mut bot, &mut game, 20),
        Some((id::STRENGTH_SELF_VII, ME))
    );
    chat(
        &mut bot,
        &mut game,
        "You cast Strength Self VII on yourself",
    );
    bot.on_event(&mut game, &BotEvent::UseDone);
    assert_eq!(
        until_cast(&mut bot, &mut game, 20),
        Some((id::FOCUS_SELF_VII, ME))
    );
    chat(&mut bot, &mut game, "You cast Focus Self VII on yourself");
    bot.on_event(&mut game, &BotEvent::UseDone);
    // The four profiles name the same two spells: nothing more.
    assert_eq!(until_cast(&mut bot, &mut game, 30), None);
}

#[test]
fn a_family_without_a_spell_is_echoed_once() {
    let mut game = setup();
    fixtures::data_profile(
        &mut game,
        "BotProfiles/idle.xml",
        "<profile><spell family=\"WAR_MAGIC_MASTERY\" /><spell family=\"STRENGTH\" /></profile>",
    );
    let mut bot = running(&mut game);
    game.clear_actions();
    until(&mut bot, &mut game, "BotBuffingState", 20);
    assert_eq!(
        until_cast(&mut bot, &mut game, 20),
        Some((id::STRENGTH_SELF_VII, ME))
    );
    tick(&mut bot, &mut game, 20);
    let echoes = common::echoes(&game);
    let unknown: Vec<&String> = echoes.iter().filter(|e| e.contains("WAR_MAGIC")).collect();
    assert_eq!(
        unknown,
        ["I don't know any spell for family: WAR_MAGIC_MASTERY"]
    );
    // Enter's refresh probe of the family's missing spell (null in the
    // original).
    assert!(echoes.contains(&"I don't know this spell:  (0)".to_owned()));
}

// ---- Buffing a customer. ----

/// A running, self-buffed buff bot with the customer in reach.
fn customer_setup() -> (FakeGame, DoThingsBot) {
    let mut game = setup();
    buffed(&mut game);
    fixtures::add_customer(&mut game);
    let bot = running(&mut game);
    (game, bot)
}

fn start_buffs(bot: &mut DoThingsBot, game: &mut FakeGame, message: &str) {
    send_tell(bot, game, "Cust", message);
    until(bot, game, "BotBuffState", 40);
}

#[test]
fn a_customer_is_buffed_and_told_the_summary() {
    let (mut game, mut bot) = customer_setup();
    start_buffs(&mut bot, &mut game, "strength nope focus strength");
    assert!(
        told(&bot, &game)
            .contains(&"/tell Cust, The following profiles were invalid: nope".to_owned())
    );
    assert!(
        told(&bot, &game)
            .contains(&"/tell Cust, Casting 2 buffs on you (strength, focus)".to_owned())
    );
    // The first cast waits a second from the state's start.
    assert_eq!(
        until_cast(&mut bot, &mut game, 30),
        Some((id::STRENGTH_OTHER_VII, CUST))
    );
    chat(&mut bot, &mut game, "Your spell fizzled.");
    chat(
        &mut bot,
        &mut game,
        "The spell consumed the following components: Prismatic Taper, Platinum Scarab",
    );
    chat(&mut bot, &mut game, "You cast Strength Other VII on Cust");
    // The next one at once after a cast.
    assert_eq!(
        until_cast(&mut bot, &mut game, 6),
        Some((id::FOCUS_OTHER_VII, CUST))
    );
    chat(&mut bot, &mut game, "You cast Focus Other VII on Cust");
    tick(&mut bot, &mut game, 10);
    assert!(bot.machine.is_in_state("BotBuffState"));
    game.combat_mode = CombatMode::Peace;
    until(&mut bot, &mut game, "BotFinishState", 20);
    let summary = told(&bot, &game)
        .into_iter()
        .find(|t| t.starts_with("/tell Cust, This session took "))
        .expect("summary");
    let rest = summary
        .strip_prefix("/tell Cust, This session took ")
        .unwrap();
    let (time, rest) = rest.split_once(" to cast 2 buffs,").unwrap();
    assert_eq!(
        rest,
        format!(
            " I fizzled 1 time and  and burned: Prismatic Taper *1, Platinum Scarab *1. Your overall stats: Buffs: 2, Time: {time}"
        )
    );
    assert!(time.ends_with('s'));
    assert_eq!(
        bot.shared.stats.player_fizzles.get(&"Cust".to_owned()),
        Some(&1)
    );
    assert_eq!(casts(&game).len(), 2);
}

#[test]
fn the_owner_can_cancel_and_nothing_cast_tells_no_summary() {
    let (mut game, mut bot) = customer_setup();
    start_buffs(&mut bot, &mut game, "strength");
    // Someone else's cancel is not the owner's.
    send_tell(&mut bot, &mut game, "Other", "cancel");
    tick(&mut bot, &mut game, 3);
    assert!(
        !told(&bot, &game)
            .contains(&"/tell Other, Ok, cancelling your current buff queue.".to_owned())
    );
    send_tell(&mut bot, &mut game, "Cust", "cancel");
    game.combat_mode = CombatMode::Peace;
    until(&mut bot, &mut game, "BotFinishState", 20);
    let t = told(&bot, &game);
    assert!(t.contains(&"/tell Cust, Ok, cancelling your current buff queue.".to_owned()));
    assert!(!t.iter().any(|l| l.contains("This session took")));
}

#[test]
fn a_customer_who_walks_off_is_dropped() {
    let (mut game, mut bot) = customer_setup();
    start_buffs(&mut bot, &mut game, "strength");
    game.distances = vec![((ME, CUST), 30.5)];
    tick(&mut bot, &mut game, 10);
    assert!(
        told(&bot, &game)
            .contains(&"/tell Cust, You moved too far away, cancelling your buffs.".to_owned())
    );
    assert!(casts(&game).is_empty());
}

#[test]
fn a_missing_customer_ends_the_job_at_once() {
    let (mut game, mut bot) = customer_setup();
    send_tell(&mut bot, &mut game, "Cust", "strength");
    game.remove_object(CUST);
    until(&mut bot, &mut game, "BotFinishState", 40);
    assert!(casts(&game).is_empty());
}

#[test]
fn banes_need_a_shield_and_are_retried_once() {
    let (mut game, mut bot) = customer_setup();
    game.clear_actions();
    start_buffs(&mut bot, &mut game, "banes");
    // Only Acid Bane is known; the other families are echoed.
    let echoes = common::echoes(&game);
    assert!(echoes.contains(&"I dont know any spell for: BLUDGEON_BANE".to_owned()));
    assert!(told(&bot, &game).contains(&"/tell Cust, Casting 1 buffs on you (banes)".to_owned()));
    tick(&mut bot, &mut game, 40);
    let warning = "/tell Cust, I cannot cast banes on you since you do not have a shield equipped.";
    assert_eq!(
        told(&bot, &game).iter().filter(|t| *t == warning).count(),
        1
    );
    assert!(casts(&game).is_empty());
    game.combat_mode = CombatMode::Peace;
    until(&mut bot, &mut game, "BotFinishState", 20);

    // With a shield held, the bane is cast.
    let (mut game, mut bot) = customer_setup();
    game.add_object(GameObject {
        id: 0x7100_0000,
        name: "Kite Shield".to_owned(),
        container: CUST,
        ..GameObject::default()
    });
    start_buffs(&mut bot, &mut game, "bane");
    assert_eq!(
        until_cast(&mut bot, &mut game, 30),
        Some((id::ACID_BANE_VII, CUST))
    );
}

#[test]
fn a_spell_that_never_lands_is_given_up_after_16_tries() {
    let (mut game, mut bot) = customer_setup();
    start_buffs(&mut bot, &mut game, "strength");
    // 16 casts a second apart, then it counts as cast and the job ends.
    tick(&mut bot, &mut game, 20 * 1000 / 60);
    assert_eq!(casts(&game).len(), 16);
    game.combat_mode = CombatMode::Peace;
    until(&mut bot, &mut game, "BotFinishState", 20);
    let summary = told(&bot, &game)
        .into_iter()
        .find(|t| t.contains("This session took"))
        .expect("summary");
    assert!(
        summary.contains(" to cast 1 buff. Your overall stats: Buffs: 0, Time: "),
        "{summary}"
    );
}

/// A TreeStats page: healing trained, no shield, no weapon.
const PAGE: &str = r#"{"updated_at": "2024-08-01T12:34:56.000Z", "skills": {"healing": {"name": "healing", "training": "Trained"}}}"#;

#[test]
fn treestats_buffs_from_the_customers_page() {
    let (mut game, mut bot) = customer_setup();
    start_buffs(&mut bot, &mut game, "buff");
    let url = game
        .actions
        .iter()
        .find_map(|a| match a {
            Action::HttpGet(u) => Some(u.clone()),
            _ => None,
        })
        .expect("a GET");
    assert!(
        url.starts_with("http://treestats.net/Coldeve/Cust.json?t="),
        "{url}"
    );
    assert!(url.ends_with("&client=DoThingsBot"));
    tick(&mut bot, &mut game, 10);
    assert!(casts(&game).is_empty());
    let handle = game.next_http;
    bot.on_event(
        &mut game,
        &BotEvent::HttpCompleted {
            handle,
            status: 200,
            body: PAGE.as_bytes().to_vec(),
            error: None,
        },
    );
    tick(&mut bot, &mut game, 6);
    // Strength, focus and regeneration of the fixed list have spells.
    assert!(told(&bot, &game).contains(
        &"/tell Cust, Casting 3 buffs on you, based on your treestats character profile (last updated 2024-08-01T12:34:56.000Z).".to_owned()
    ));
    assert_eq!(
        until_cast(&mut bot, &mut game, 30),
        Some((id::STRENGTH_OTHER_VII, CUST))
    );
}

#[test]
fn treestats_failures_and_timeouts_are_told() {
    let unable = "/tell Cust, I was unable to load your profile from treestats. Try telling me 'profiles' to see what I can buff you with.";
    // An error status.
    let (mut game, mut bot) = customer_setup();
    start_buffs(&mut bot, &mut game, "buff");
    let handle = game.next_http;
    bot.on_event(
        &mut game,
        &BotEvent::HttpCompleted {
            handle,
            status: 404,
            body: PAGE.as_bytes().to_vec(),
            error: None,
        },
    );
    game.combat_mode = CombatMode::Peace;
    until(&mut bot, &mut game, "BotFinishState", 20);
    assert!(told(&bot, &game).contains(&unable.to_owned()));
    // No answer within 5 s.
    let (mut game, mut bot) = customer_setup();
    start_buffs(&mut bot, &mut game, "buff");
    tick(&mut bot, &mut game, 4500 / 60);
    assert!(!told(&bot, &game).contains(&unable.to_owned()));
    tick(&mut bot, &mut game, 1500 / 60);
    assert!(told(&bot, &game).contains(&unable.to_owned()));
}

#[test]
fn a_crashed_buff_job_resumes_with_the_spells_left() {
    let mut game = setup();
    buffed(&mut game);
    fixtures::add_customer(&mut game);
    let paths = Paths::new("Coldeve", "Bot");
    let mut data = PlayerData::new("Cust");
    data.job_type = "buff".to_owned();
    data.buff_ids = vec![id::FOCUS_OTHER_VII, id::REGEN_OTHER_VII];
    let json = data.to_json();
    game.data
        .insert(paths.user("Cust"), json.as_bytes().to_vec());
    game.data
        .insert(paths.resumable_user("Cust"), json.as_bytes().to_vec());
    let mut bot = running(&mut game);
    until(&mut bot, &mut game, "BotBuffState", 80);
    assert!(told(&bot, &game).contains(
        &"/tell Cust, I am resuming your buffing session, I still have 2 buffs left to cast on you".to_owned()
    ));
    assert!(
        !told(&bot, &game)
            .iter()
            .any(|t| t.contains("One moment please"))
    );
    assert_eq!(
        until_cast(&mut bot, &mut game, 30),
        Some((id::FOCUS_OTHER_VII, CUST))
    );
    chat(&mut bot, &mut game, "You cast Focus Other VII on Cust");
    // What is left is saved, for the next crash.
    let saved = game
        .data_text(&paths.resumable_user("Cust"))
        .unwrap_or_default()
        + &game.data_text(&paths.user("Cust")).unwrap_or_default();
    assert!(saved.contains(&format!("{}", id::REGEN_OTHER_VII)));
    assert_eq!(
        until_cast(&mut bot, &mut game, 10),
        Some((id::REGEN_OTHER_VII, CUST))
    );
}
