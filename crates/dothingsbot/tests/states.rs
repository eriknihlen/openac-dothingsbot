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

/// The client as the sticky walk sees it, moved on before every tick: a
/// face-heading turns the character on the spot over 600 ms; a walk plans
/// for 180 ms, then walks 0.25 m a tick straight at its place, facing it,
/// and arrives once within the distance it was asked for; a stop ends it
/// where it stands. `block` makes every walk end blocked where it starts.
#[derive(Default)]
struct Client {
    seen: usize,
    turn: Option<(f64, i64)>,
    walk: Option<(Position, f32, i64)>,
    block: bool,
}

/// Metres per map unit.
const METRES_PER_UNIT: f64 = 240.0;

impl Client {
    fn step(&mut self, game: &mut FakeGame) {
        use dothingsbot::game::GoToState;
        if self.seen > game.actions.len() {
            self.seen = 0;
        }
        for action in &game.actions[self.seen..] {
            match action {
                Action::FaceHeading(d) => self.turn = Some((*d, game.now_ms + 600)),
                Action::GoToPlace(place, arrival) => {
                    self.walk = Some((*place, *arrival, game.now_ms));
                }
                Action::StopGoTo | Action::StopMoving => self.walk = None,
                _ => {}
            }
        }
        self.seen = game.actions.len();
        let mut here = game.position.expect("placed");
        if let Some((d, at)) = self.turn
            && game.now_ms >= at
        {
            here.heading = d;
            self.turn = None;
        }
        if let Some((place, arrival, started)) = self.walk {
            match game.walk.state {
                GoToState::Planning if self.block => {
                    game.walk.state = GoToState::Blocked;
                    self.walk = None;
                }
                GoToState::Planning if game.now_ms - started >= 180 => {
                    game.walk.state = GoToState::Walking;
                }
                GoToState::Walking => {
                    let d_ew = place.east_west - here.east_west;
                    let d_ns = place.north_south - here.north_south;
                    let left = d_ew.hypot(d_ns) * METRES_PER_UNIT;
                    if left <= f64::from(arrival) {
                        game.walk.state = GoToState::Arrived;
                        self.walk = None;
                    } else {
                        let step = (0.25 / left).min(1.0);
                        here = position_at(
                            here.east_west + d_ew * step,
                            here.north_south + d_ns * step,
                        );
                        here.heading = d_ew.atan2(d_ns).to_degrees().rem_euclid(360.0);
                    }
                }
                _ => {}
            }
        }
        game.position = Some(here);
    }
}

fn run_with_client(
    bot: &mut dothingsbot::bot::DoThingsBot,
    game: &mut FakeGame,
    client: &mut Client,
    ticks: usize,
) -> Vec<&'static str> {
    let mut seen = Vec::new();
    for _ in 0..ticks {
        client.step(game);
        tick(bot, game, 1);
        if let Some(name) = bot.machine.current_name()
            && seen.last() != Some(&name)
        {
            seen.push(name);
        }
    }
    seen
}

fn sticky_spot_at_10e_20n(bot: &mut dothingsbot::bot::DoThingsBot, game: &mut FakeGame) {
    bot.with(game, |_, cx| {
        let dothingsbot::bot::Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.bot.sticky_spot_ew, 10.0);
        config.set(cx.game, log, |v| &mut v.bot.sticky_spot_ns, 20.0);
    });
}

fn count(game: &FakeGame, f: impl Fn(&Action) -> bool) -> usize {
    game.actions.iter().filter(|a| f(a)).count()
}

#[test]
fn idle_turns_to_the_sticky_spot_walks_back_once_and_stops_there() {
    let mut game = game();
    let mut bot = running(&mut game);
    sticky_spot_at_10e_20n(&mut bot, &mut game);
    // 6 m east of the spot, facing north.
    game.position = Some(position_at(10.025, 20.0));
    let mut client = Client::default();
    let seen = run_with_client(&mut bot, &mut game, &mut client, 100);
    assert_eq!(seen, vec!["BotIdleState", "BotStickyState", "BotIdleState"]);
    assert!(
        common::echoes(&game)
            .iter()
            .any(|e| e.starts_with("Bot has wandered 6"))
    );
    // First the turn toward the spot (due west), then one walk.
    let turn = game
        .actions
        .iter()
        .position(|a| matches!(a, Action::FaceHeading(d) if (d - 270.0).abs() < 0.01))
        .expect("turned west");
    let walk = game
        .actions
        .iter()
        .position(|a| matches!(a, Action::GoToPlace(..)))
        .expect("walked");
    assert!(turn < walk);
    assert_eq!(count(&game, |a| matches!(a, Action::GoToPlace(..))), 1);
    // The client arrives inside the bot's own distance check.
    let Action::GoToPlace(_, arrival) = game.actions[walk] else {
        unreachable!()
    };
    assert!(arrival > 0.0 && f64::from(arrival) < 1.0, "{arrival}");
    // One stop, when the bot is back within its distance.
    assert_eq!(count(&game, |a| *a == Action::StopMoving), 1);
    let d = bot.with(&mut game, |_, cx| sticky::distance_to_sticky_spot(cx));
    assert!(d <= 1.0, "{d}");
}

#[test]
fn a_blocked_walk_is_tried_again_after_a_second_not_every_tick() {
    let mut game = game();
    let mut bot = running(&mut game);
    sticky_spot_at_10e_20n(&mut bot, &mut game);
    game.position = Some(position_at(10.025, 20.0));
    let mut client = Client {
        block: true,
        ..Client::default()
    };
    // Into the sticky state and through the turn.
    let seen = run_with_client(&mut bot, &mut game, &mut client, 20);
    assert_eq!(seen.last(), Some(&"BotStickyState"));
    game.clear_actions();
    // Three seconds stuck in place.
    let seen = run_with_client(&mut bot, &mut game, &mut client, 50);
    assert_eq!(seen, vec!["BotStickyState"]);
    let walks = count(&game, |a| matches!(a, Action::GoToPlace(..)));
    assert!((2..=4).contains(&walks), "{walks}");
    assert_eq!(count(&game, |a| *a == Action::StopMoving), 0);
}

#[test]
fn only_a_question_still_on_screen_is_answered() {
    let mut game = game();
    let mut bot = running(&mut game);
    // The server asked, and the popup has gone since (answered elsewhere,
    // timed out): nothing is clicked.
    let question = dothingsbot::game::Confirmation {
        context_id: 7,
        kind: 5,
        text: "You have a 50% chance".to_owned(),
    };
    bot.on_event(&mut game, &BotEvent::ServerConfirmation(question));
    game.dialog = None;
    bot.with(&mut game, |_, cx| {
        cx.click_yes();
        cx.click_no();
    });
    assert!(
        !game
            .actions
            .iter()
            .any(|a| matches!(a, Action::AnswerDialog(..)))
    );
}

#[test]
fn the_distance_between_objects_is_flat_as_decals_distance_2d() {
    let at = |ew: f64, ns: f64, elevation: f64| openac_plugin::world::Position {
        east_west: ew,
        north_south: ns,
        elevation,
        ..Default::default()
    };
    // 0.025 map units east: 6 m, whatever the height difference.
    let d = dothingsbot::game::distance_2d_meters(&at(10.0, 20.0, 0.0), &at(10.025, 20.0, 40.0));
    assert!((d - 6.0).abs() < 1e-9, "{d}");
}

/// What the bot hears for an object change the client reports.
fn heard(
    kind: openac_plugin::world::ObjectChangeKind,
    current: Option<openac_plugin::world::WorldObject>,
) -> Vec<dothingsbot::game::BotEvent> {
    dothingsbot::game::HostGame::translate(&openac_plugin::Event::ObjectChanged(
        openac_plugin::world::ObjectChange {
            object_id: 7,
            kind,
            revision: 1,
            changed_fields: kind.fields(),
            current,
        },
    ))
}

#[test]
fn only_an_item_put_in_a_pack_or_wielded_is_a_storage_change() {
    use dothingsbot::game::{BotEvent, ObjectChange};
    use openac_plugin::world::{ObjectChangeKind, WorldObject};
    let storage = vec![BotEvent::ObjectChanged {
        id: 7,
        change: ObjectChange::StorageChange,
    }];
    let other = vec![BotEvent::ObjectChanged {
        id: 7,
        change: ObjectChange::Other,
    }];
    let in_pack = WorldObject {
        object_id: 7,
        container_id: 0x5000_000A,
        is_owned: true,
        ..Default::default()
    };
    let wielded = WorldObject {
        object_id: 7,
        wielder_id: 0x5000_0B00,
        ..Default::default()
    };
    let walking = WorldObject {
        object_id: 7,
        ..Default::default()
    };
    assert_eq!(
        heard(ObjectChangeKind::Moved, Some(in_pack.clone())),
        storage
    );
    assert_eq!(heard(ObjectChangeKind::Moved, Some(wielded)), storage);
    // A creature crossing into another cell.
    assert_eq!(heard(ObjectChangeKind::Moved, Some(walking)), other);
    // A description or property update (a stack's count, say).
    assert_eq!(heard(ObjectChangeKind::Updated, Some(in_pack)), other);
}
