//! The core states over the fake game (§3.4, §4.8): idle, start, equip,
//! check skills, finish, sticky, and the stolen-items check.

mod common;

use dothingsbot::bundle::{CraftMode, EquipMode, ItemBundle};
use dothingsbot::fsm::Machine;
use dothingsbot::game::fake::{Action, FakeGame};
use dothingsbot::game::{BotEvent, GameObject, LongKey, ObjectChange, ObjectClass, Position};
use dothingsbot::states::equip::BotEquipItemsState;
use dothingsbot::states::finish::BotFinishState;
use dothingsbot::states::start::BotStartState;
use dothingsbot::states::sticky::{self, landblock_from_coordinates};

use common::{ME, game, running, send_tell, tick};

fn item(id: i32, name: &str, slot: i32) -> GameObject {
    GameObject {
        id,
        name: name.to_owned(),
        object_class: ObjectClass::Armor,
        container: ME,
        is_owned: true,
        ..GameObject::default()
    }
    .with_long(LongKey::Slot, slot)
}

fn states_seen(
    bot: &mut dothingsbot::bot::DoThingsBot,
    game: &mut FakeGame,
    ticks: usize,
) -> Vec<&'static str> {
    let mut seen = Vec::new();
    for _ in 0..ticks {
        tick(bot, game, 1);
        if let Some(name) = bot.machine.current_name()
            && seen.last() != Some(&name)
        {
            seen.push(name);
        }
    }
    seen
}

#[test]
fn idle_re_equips_after_the_keep_delay_then_faces_the_heading() {
    let mut game = game();
    let mut bot = running(&mut game);
    assert!(bot.machine.is_in_state("BotIdleState"));
    // Keep-equipment delay 30 s (tinker setting), the check flag set at login.
    let seen = states_seen(&mut bot, &mut game, 30_000 / 60 + 10);
    assert_eq!(
        seen,
        vec!["BotIdleState", "EquipItemsState", "BotIdleState"]
    );
    assert!(!bot.shared.needs_equipment_check);
    assert!(game.actions.contains(&Action::FaceHeading(0.0)));
}

#[test]
fn equip_unwields_everything_else_then_wields_the_set() {
    let mut game = game();
    let mut bot = running(&mut game);
    game.add_object(item(100, "Old Shield", -1));
    game.add_object(item(200, "Tinker Hat", 3));
    bot.with(&mut game, |_, cx| {
        let dothingsbot::bot::Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.equipment.idle, vec![200]);
    });
    let mut bundle = ItemBundle::new();
    bundle.set_equip_mode(EquipMode::Idle);
    let bundle = bundle.into_ref();
    bot.with(&mut game, |m: &mut Machine, cx| {
        let s = BotEquipItemsState::new(cx, bundle.clone());
        m.change_state(cx, Box::new(s));
    });
    tick(&mut bot, &mut game, 3);
    assert!(bot.machine.is_in_state("EquipItemsState"));
    assert!(game.actions.contains(&Action::MoveItem(100, ME, 0, 0)));
    assert!(game.actions.contains(&Action::RequestId(100)));
    // The shield lands in the pack.
    game.add_object(item(100, "Old Shield", 5));
    bot.on_event(
        &mut game,
        &BotEvent::ObjectChanged {
            id: 100,
            change: ObjectChange::StorageChange,
        },
    );
    tick(&mut bot, &mut game, 8);
    assert!(game.actions.contains(&Action::UseItem(200)));
    // The hat is worn.
    game.add_object(item(200, "Tinker Hat", -1));
    bot.on_event(
        &mut game,
        &BotEvent::ObjectChanged {
            id: 200,
            change: ObjectChange::StorageChange,
        },
    );
    let seen = states_seen(&mut bot, &mut game, 10);
    assert_eq!(seen.last(), Some(&"BotIdleState"));
}

#[test]
fn an_empty_set_goes_on_at_once_without_unwielding() {
    let mut game = game();
    let mut bot = running(&mut game);
    game.add_object(item(100, "Old Shield", -1));
    let mut bundle = ItemBundle::new();
    bundle.set_equip_mode(EquipMode::Idle);
    let bundle = bundle.into_ref();
    bot.with(&mut game, |m: &mut Machine, cx| {
        let s = BotEquipItemsState::new(cx, bundle.clone());
        m.change_state(cx, Box::new(s));
    });
    let seen = states_seen(&mut bot, &mut game, 6);
    assert_eq!(
        seen,
        vec!["BotIdleState", "EquipItemsState", "BotIdleState"]
    );
    assert!(
        !game
            .actions
            .iter()
            .any(|a| matches!(a, Action::MoveItem(..)))
    );
}

#[test]
fn start_routes_each_job_kind() {
    let cases = [
        (
            CraftMode::PortalGem,
            EquipMode::Idle,
            "BotSummonPortalState",
        ),
        (
            CraftMode::PrimaryPortal,
            EquipMode::SummonPortal,
            "EquipItemsState",
        ),
        (
            CraftMode::InfiniteRations,
            EquipMode::Idle,
            "BotTrading_ReturnItemsState",
        ),
        (
            CraftMode::InfiniteLeather,
            EquipMode::Idle,
            "BotTradingState",
        ),
        (
            CraftMode::InfiniteDye,
            EquipMode::Idle,
            "BotInfinites_ChooseDyeState",
        ),
        (
            CraftMode::WeaponTinkering,
            EquipMode::None,
            "BotTradingState",
        ),
        (CraftMode::Buff, EquipMode::Buff, "EquipItemsState"),
    ];
    for (craft, equip, expected) in cases {
        let mut game = game();
        let mut bot = running(&mut game);
        // Bob stands next to the bot, which has a Cooking Pot (else the
        // rations job finishes at once and the job file goes back).
        game.add_object(GameObject {
            id: 0x5000_0B0B,
            name: "Bob".to_owned(),
            object_class: ObjectClass::Player,
            ..GameObject::default()
        });
        game.distances.push(((ME, 0x5000_0B0B), 1.0));
        game.add_object(item(300, "Cooking Pot", 4));
        bot.with(&mut game, |m: &mut Machine, cx| {
            let mut bundle = ItemBundle::for_player(cx, "Bob");
            bundle.set_craft_mode(craft);
            bundle.set_equip_mode(equip);
            let bundle = bundle.into_ref();
            cx.bot.current_bundle = Some(bundle.clone());
            let s = BotStartState::new(cx, bundle);
            m.change_state(cx, Box::new(s));
        });
        let seen = states_seen(&mut bot, &mut game, 6);
        assert_eq!(
            seen[..3],
            ["BotIdleState", "BotStartState", expected],
            "{craft:?}"
        );
        // The job is active: its file is copied to resumable/.
        assert!(
            game.data
                .contains_key("Coldeve/Bot/users/resumable/Bob.json"),
            "{craft:?}"
        );
    }
}

#[test]
fn an_ownerless_job_buffs_first() {
    let mut game = game();
    let mut bot = running(&mut game);
    bot.with(&mut game, |m: &mut Machine, cx| {
        let mut bundle = ItemBundle::new();
        bundle.set_force_buff_mode(true);
        let s = BotStartState::new(cx, bundle.into_ref());
        m.change_state(cx, Box::new(s));
    });
    let seen = states_seen(&mut bot, &mut game, 8);
    assert_eq!(
        seen,
        vec![
            "BotIdleState",
            "BotStartState",
            "EquipItemsState",
            "BotBuffingState"
        ]
    );
}

#[test]
fn finish_saves_unpauses_and_closes_the_trade() {
    let mut game = game();
    let mut bot = running(&mut game);
    game.dialog = Some(dothingsbot::game::Confirmation {
        context_id: 9,
        kind: 5,
        text: "You have a 33% chance".to_owned(),
    });
    bot.with(&mut game, |m: &mut Machine, cx| {
        let mut bundle = ItemBundle::for_player(cx, "Bob");
        bundle.set_job_type("tinker");
        let bundle = bundle.into_ref();
        bundle.borrow_mut().mark_as_active(cx);
        cx.bot.current_bundle = Some(bundle.clone());
        let s = BotFinishState::new(cx, bundle);
        m.change_state(cx, Box::new(s));
    });
    assert!(bot.shared.current_bundle.is_none());
    assert!(bot.shared.needs_equipment_check);
    assert!(game.actions.contains(&Action::AnswerDialog(9, false)));
    assert!(game.actions.contains(&Action::TradeEnd));
    assert!(game.data.contains_key("Coldeve/Bot/users/Bob.json"));
    assert!(
        !game
            .data
            .contains_key("Coldeve/Bot/users/resumable/Bob.json")
    );
    assert!(game.data.contains_key("Coldeve/Bot/stats.json"));
    // A tinker job with a keep delay goes straight to idle.
    let seen = states_seen(&mut bot, &mut game, 6);
    assert_eq!(seen, vec!["BotIdleState", "BotFinishState", "BotIdleState"]);
    let echoes = common::echoes(&game);
    assert!(
        echoes
            .iter()
            .any(|e| e.starts_with("IsLowOnComps? True and afterJob True")),
        "{echoes:?}"
    );
    assert!(echoes.contains(&"LowMessage: I am out of: Prismatic Tapers, Mana Scarabs, Platinum Scarabs, Pyreal Scarabs, Gold Scarabs, Silver Scarabs, Copper Scarabs".to_owned()));
}

#[test]
fn the_owner_of_a_running_job_is_not_told_unknown_command() {
    let mut game = game();
    let mut bot = running(&mut game);
    send_tell(&mut bot, &mut game, "Bob", "tinker");
    tick(&mut bot, &mut game, 6);
    assert!(bot.machine.is_in_state("BotTradingState"));
    send_tell(&mut bot, &mut game, "Bob", "xyzzy");
    let told: Vec<String> = common::pending(&bot);
    assert!(
        !told.iter().any(|l| l.contains("do not understand")),
        "{told:?}"
    );
}

#[test]
fn lost_items_with_nothing_to_return_says_so() {
    let mut game = game();
    let mut bot = running(&mut game);
    send_tell(&mut bot, &mut game, "Bob", "lostitems");
    assert_eq!(
        common::pending(&bot),
        vec![
            "/tell Bob, I don't think I have any of your items.  If you think this is an error, leave me a message."
        ]
    );
}

fn position_at(ew: f64, ns: f64) -> Position {
    let cell = landblock_from_coordinates(ew, ns);
    let p = openac_plugin::world::Position {
        cell_id: cell,
        east_west: ew,
        north_south: ns,
        ..Default::default()
    };
    let local = p.landblock_local();
    Position {
        cell_id: cell,
        east_west: ew,
        north_south: ns,
        local: (local[0], local[1]),
        ..Position::default()
    }
}

#[test]
fn the_sticky_distance_is_metres_inside_a_landblock() {
    let mut game = game();
    let mut bot = running(&mut game);
    bot.with(&mut game, |_, cx| {
        let dothingsbot::bot::Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.bot.sticky_spot_ew, 10.0);
        config.set(cx.game, log, |v| &mut v.bot.sticky_spot_ns, 20.0);
    });
    game.position = Some(position_at(10.0, 20.0));
    let d = bot.with(&mut game, |_, cx| sticky::distance_to_sticky_spot(cx));
    assert!(d < 0.01, "{d}");
    // 6 m east (0.025 map units).
    game.position = Some(position_at(10.025, 20.0));
    let d = bot.with(&mut game, |_, cx| sticky::distance_to_sticky_spot(cx));
    assert!((d - 6.0).abs() < 0.01, "{d}");
}

#[test]
fn idle_walks_back_to_the_sticky_spot_and_stops_there() {
    let mut game = game();
    let mut bot = running(&mut game);
    bot.with(&mut game, |_, cx| {
        let dothingsbot::bot::Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.bot.sticky_spot_ew, 10.0);
        config.set(cx.game, log, |v| &mut v.bot.sticky_spot_ns, 20.0);
    });
    game.position = Some(position_at(10.025, 20.0));
    let seen = states_seen(&mut bot, &mut game, 6);
    assert_eq!(seen, vec!["BotIdleState", "BotStickyState"]);
    assert!(
        game.actions
            .iter()
            .any(|a| matches!(a, Action::GoToPlace(..)))
    );
    assert!(
        common::echoes(&game)
            .iter()
            .any(|e| e.starts_with("Bot has wandered 6"))
    );
    game.position = Some(position_at(10.0, 20.0));
    let seen = states_seen(&mut bot, &mut game, 4);
    assert_eq!(seen.last(), Some(&"BotIdleState"));
    assert!(game.actions.contains(&Action::StopGoTo));
}
