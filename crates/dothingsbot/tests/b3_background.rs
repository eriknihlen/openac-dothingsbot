//! Slice B3: the background checks over the fake game: the lost-items scan
//! (§4.6) and the dangerous-monster logoff (§4.14).

mod common;

use dothingsbot::game::fake::{Action, FakeGame};
use dothingsbot::game::{BEHAVIOR_COMBAT_PET, GameObject, LongKey, ObjectClass};
use dothingsbot::lost_items::{self, LostItemRow};

use common::{ME, game, logged_in, pending, running, tick};

const VEST: i32 = 0x7000_0001;

fn monster(id: i32, name: &str, wcid: i32) -> GameObject {
    GameObject {
        id,
        name: name.to_owned(),
        object_class: ObjectClass::Monster,
        weenie_class_id: wcid,
        ..GameObject::default()
    }
}

fn user_file(game: &mut FakeGame, name: &str, json: &str) {
    game.data.insert(
        format!("Coldeve/Bot/users/{name}.json"),
        json.as_bytes().to_vec(),
    );
}

#[test]
fn the_first_tick_scans_every_player_file_for_lost_items() {
    let mut game = game();
    game.add_object(GameObject {
        id: VEST,
        name: "Leather Vest".to_owned(),
        object_class: ObjectClass::Armor,
        icon: 0x1234,
        container: ME,
        is_owned: true,
        ..GameObject::default()
    });
    user_file(
        &mut game,
        "Bob",
        &format!(
            "{{\"PlayerName\": \"Bob\", \"itemDescriptions\": {{\"{VEST}\": \"Leather Vest:0\"}}}}"
        ),
    );
    user_file(&mut game, "Ann", "{\"PlayerName\": \"Ann\"}");
    // A resumable file is not in `users/` itself.
    game.data.insert(
        "Coldeve/Bot/users/resumable/Cal.json".to_owned(),
        b"{\"PlayerName\": \"Cal\"}".to_vec(),
    );
    let mut bot = running(&mut game);
    assert!(common::echoes(&game).contains(
        &"Scanning 2 player data files for lost items, this will take about 0s".to_owned()
    ));
    tick(&mut bot, &mut game, 2);
    assert_eq!(
        bot.shared.lost_items.rows,
        vec![LostItemRow {
            player: "Bob".to_owned(),
            icon: 0x0600_1234,
            name: "Leather Vest".to_owned(),
        }]
    );
    assert!(
        !common::echoes(&game)
            .iter()
            .any(|e| e.starts_with("Done scanning"))
    );
    tick(&mut bot, &mut game, 2);
    assert!(
        common::echoes(&game)
            .contains(&"Done scanning, found 1 lost items from 1 players.".to_owned())
    );
    // Once per load: no second scan.
    let scans = |game: &FakeGame| {
        common::echoes(game)
            .iter()
            .filter(|e| e.starts_with("Scanning "))
            .count()
    };
    tick(&mut bot, &mut game, 20);
    assert_eq!(scans(&game), 1);
    // The window's button scans again.
    bot.with(&mut game, |_, cx| lost_items::scan_all(cx));
    assert_eq!(scans(&game), 2);
    assert!(bot.shared.lost_items.rows.is_empty());
}

/// The original keeps the scan's state in static fields: logging out to
/// character selection and in again does not scan by itself again.
#[test]
fn a_second_login_in_the_same_session_does_not_scan_again() {
    let mut game = game();
    user_file(&mut game, "Ann", "{\"PlayerName\": \"Ann\"}");
    let mut bot = running(&mut game);
    tick(&mut bot, &mut game, 4);
    let scans = |game: &FakeGame| {
        common::echoes(game)
            .iter()
            .filter(|e| e.starts_with("Scanning "))
            .count()
    };
    assert_eq!(scans(&game), 1);
    bot.logoff(&mut game);
    bot.login(&mut game);
    bot.with(&mut game, |_, cx| {
        let dothingsbot::bot::Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.bot.enabled, true);
    });
    tick(&mut bot, &mut game, 20);
    assert!(bot.shared.is_running);
    assert_eq!(scans(&game), 1);
}

#[test]
fn the_scan_estimate_counts_ten_players_per_100_ms() {
    let mut game = game();
    for n in 0..150 {
        user_file(&mut game, &format!("P{n}"), "{}");
    }
    let mut bot = running(&mut game);
    assert!(common::echoes(&game).contains(
        &"Scanning 150 player data files for lost items, this will take about 1s".to_owned()
    ));
    // Fifteen batches, then the summary.
    tick(&mut bot, &mut game, 40);
    assert!(
        common::echoes(&game)
            .contains(&"Done scanning, found 0 lost items from 0 players.".to_owned())
    );
}

#[test]
fn the_scan_waits_for_the_bot_to_run() {
    let mut game = game();
    let mut bot = logged_in(&mut game);
    tick(&mut bot, &mut game, 5);
    assert!(
        !common::echoes(&game)
            .iter()
            .any(|e| e.starts_with("Scanning "))
    );
}

#[test]
fn a_dangerous_monster_makes_the_bot_say_why_and_log_out() {
    let mut game = game();
    let mut bot = running(&mut game);
    // A pet, a harmless one (Config.cs's default list starts with it), one
    // too far, and two in range: the nearest is named.
    let mut pet = monster(1, "Pet", 7);
    pet.set_long(LongKey::Behavior, BEHAVIOR_COMBAT_PET);
    let harmless_wcid = bot.shared.config.v.bot.harmless_monster_weenies.get()[0];
    for (o, d) in [
        (pet, 1.0),
        (monster(2, "Cow", harmless_wcid), 1.0),
        (monster(3, "Far Drudge", 9), 25.0),
        (monster(4, "Drudge", 9), 12.0),
        (monster(5, "Mosswart", 9), 3.456),
    ] {
        game.distances.push(((ME, o.id), d));
        game.add_object(o);
    }
    // The clock starts at the first think; the first look is 5 s later.
    tick(&mut bot, &mut game, 4800 / 60);
    assert!(!game.actions.contains(&Action::Logout));
    tick(&mut bot, &mut game, 400 / 60);
    assert!(game.actions.contains(&Action::Logout));
    // The say is only queued when the logout goes (§9 27); the fake game
    // stays in the world, so here it goes out.
    let mut said = game.submitted();
    said.extend(pending(&bot));
    assert!(
        said.contains(
            &"/say I'm logging off because a dangerous Mosswart is 3.46m away! -b-".to_owned()
        ),
        "{said:?}"
    );
}

#[test]
fn distance_zero_only_catches_a_monster_at_zero() {
    let mut game = game();
    let mut bot = running(&mut game);
    bot.with(&mut game, |_, cx| {
        let dothingsbot::bot::Shared { config, log, .. } = &mut *cx.bot;
        config.set(
            cx.game,
            log,
            |v| &mut v.bot.dangerous_monster_logoff_distance,
            0,
        );
    });
    game.add_object(monster(4, "Drudge", 9));
    game.distances.push(((ME, 4), 0.5));
    tick(&mut bot, &mut game, 12_000 / 60);
    assert!(!game.actions.contains(&Action::Logout));
}
