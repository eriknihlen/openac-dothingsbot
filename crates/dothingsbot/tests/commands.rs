//! The dispatcher (§2.2–§2.5): gates, the queue and its replies, help,
//! the operator's `/dtb` commands, and the queue replayed on the tick.

mod common;

use dothingsbot::commands;
use dothingsbot::game::{GameObject, ObjectClass};

use common::{ME, game, pending, running, send_tell, tick};

#[test]
fn every_command_is_echoed_and_help_answers_in_two_tells() {
    let mut game = game();
    let mut bot = running(&mut game);
    game.clear_actions();
    send_tell(&mut bot, &mut game, "Bob", "help");
    assert!(common::echoes(&game).contains(&"cnd:help p:Bob a:".to_owned()));
    assert_eq!(
        pending(&bot),
        vec![
            "/tell Bob, I'm a DoThingsBot. Tell me 'tinker', 'craft', or 'profiles'. Other commands: buff, lostitems, whereto, message, about, stats, comps, recipes, recipe, tool, reset.  You can also try 'help [command]' to get more information about a specific command.",
            // The infinites line goes out even when empty.
            "/tell Bob, ",
        ]
    );
}

#[test]
fn help_topics_are_matched_exactly() {
    let mut game = game();
    let mut bot = running(&mut game);
    send_tell(&mut bot, &mut game, "Bob", "help message");
    send_tell(&mut bot, &mut game, "Al", "help Message");
    let p = pending(&bot);
    assert_eq!(
        p[0],
        "/tell Bob, message - Leave me a message. eg: /tell Bot, message I think your bot is broken."
    );
    assert!(p[1].starts_with("/tell Al, I'm a DoThingsBot."));
}

#[test]
fn gates_answer_when_a_bot_is_off() {
    let mut game = game();
    let mut bot = running(&mut game);
    send_tell(&mut bot, &mut game, "Bob", "craft");
    send_tell(&mut bot, &mut game, "Bob", "primary");
    send_tell(&mut bot, &mut game, "Bob", "reset");
    send_tell(&mut bot, &mut game, "Bob", "dye");
    assert_eq!(
        pending(&bot),
        vec![
            "/tell Bob, My crafting bot functionality is currently disabled, sorry!",
            "/tell Bob, My portal bot functionality is currently disabled, sorry!",
            "/tell Bob, My reset command is disabled, sorry!",
            "/tell Bob, Sorry, I don't have any infinite leather.",
        ]
    );
}

#[test]
fn unknown_commands_are_answered_except_from_the_running_jobs_owner() {
    let mut game = game();
    let mut bot = running(&mut game);
    send_tell(&mut bot, &mut game, "Bob", "xyzzy");
    assert_eq!(
        pending(&bot),
        vec![
            "/tell Bob, Sorry, I'm a bot and do not understand that command.  Please tell me \"help\" for a list of available commands."
        ]
    );
}

#[test]
fn remove_never_removes_and_says_so() {
    let mut game = game();
    let mut bot = running(&mut game);
    send_tell(&mut bot, &mut game, "Bob", "remove");
    assert_eq!(pending(&bot), vec!["/tell Bob, You aren't in line!"]);
}

#[test]
fn a_job_while_busy_is_queued_once_per_player_and_saved() {
    let mut game = game();
    let mut bot = running(&mut game);
    send_tell(&mut bot, &mut game, "Bob", "skills");
    // Until the machine leaves the idle state a new command replaces the
    // job (IsOrWillBeInState accepts the current state); two ticks later
    // Bob's job runs: a second job from Bob is refused, Al queues.
    tick(&mut bot, &mut game, 2);
    send_tell(&mut bot, &mut game, "Bob", "tinker");
    send_tell(&mut bot, &mut game, "Al", "tinker");
    send_tell(&mut bot, &mut game, "Al", "skills");
    send_tell(&mut bot, &mut game, "Cy", "skills");
    assert_eq!(
        pending(&bot),
        vec![
            "/tell Bob, I am already helping you.  Please wait until you are finished before issuing more commands.",
            "/tell Al, I am currently helping someone else, but you have been added to the queue.  There are currently 1 people ahead of you.",
            "/tell Al, You are already in line!",
            "/tell Cy, I am currently helping someone else, but you have been added to the queue.  There are currently 2 people ahead of you.",
        ]
    );
    let queue = game.data["Coldeve/Bot/queue.xml"].clone();
    let text = openac_plugin_compat::text::read_all_text(&queue);
    let entries = commands::parse_queue_xml(&text).expect("xml");
    assert_eq!(
        entries,
        vec![
            commands::PlayerCommand::new("Al", "tinker"),
            commands::PlayerCommand::new("Cy", "skills"),
        ]
    );
    assert!(common::echoes(&game).contains(&"Queue count: 2".to_owned()));
}

#[test]
fn the_skills_job_runs_and_the_queue_is_replayed_when_idle() {
    let mut game = game();
    game.skills
        .insert(dothingsbot::game::skill::WEAPON_TINKERING, 400);
    let mut bot = running(&mut game);
    send_tell(&mut bot, &mut game, "Bob", "skills");
    tick(&mut bot, &mut game, 2);
    send_tell(&mut bot, &mut game, "Al", "skills");
    tick(&mut bot, &mut game, 40);
    let told: Vec<String> = game
        .submitted()
        .into_iter()
        .chain(pending(&bot))
        .filter(|l| l.contains("tinkering skills"))
        .collect();
    assert_eq!(
        told,
        vec![
            "/tell Bob, My current (buffed) tinkering skills: Weapon: 400, MagicItem: 0, Armor: 0, Item: 0",
            "/tell Al, My current (buffed) tinkering skills: Weapon: 400, MagicItem: 0, Armor: 0, Item: 0",
        ]
    );
    assert!(bot.shared.queue.is_empty());
    assert!(bot.machine.is_in_state("BotIdleState"));
    // Both players' command counts were saved with their jobs.
    let bob = game
        .data_text("Coldeve/Bot/users/Bob.json")
        .expect("Bob's file");
    assert!(bob.contains("\"skills\": 1"), "{bob}");
    // The job's file went to resumable/ while it ran and came back.
    assert!(
        !game
            .data
            .contains_key("Coldeve/Bot/users/resumable/Bob.json")
    );
}

#[test]
fn the_queue_file_comes_back_at_the_next_start() {
    let mut game = game();
    game.data.insert(
        "Coldeve/Bot/queue.xml".to_owned(),
        commands::queue_xml(&[
            commands::PlayerCommand::new("Al", "skills"),
            commands::PlayerCommand::new("Al", "tinker"),
            commands::PlayerCommand::new("Cy", "heavy banes"),
        ]),
    );
    let bot = running(&mut game);
    // Al's second entry collapses into the first.
    assert_eq!(
        bot.shared.queue,
        vec![
            commands::PlayerCommand::new("Al", "skills"),
            commands::PlayerCommand::new("Cy", "heavy banes"),
        ]
    );
}

#[test]
fn operator_commands_start_stop_and_queue_buffs() {
    let mut game = game();
    let mut bot = common::logged_in(&mut game);
    let run = |bot: &mut dothingsbot::bot::DoThingsBot,
               game: &mut dothingsbot::game::fake::FakeGame,
               line: &str| {
        bot.with(game, |m, cx| commands::operator_command(m, cx, line));
    };
    run(&mut bot, &mut game, "/dtb forcebuff");
    run(&mut bot, &mut game, "/dtb buff Bob");
    run(&mut bot, &mut game, "/dtb start");
    assert!(bot.shared.config.enabled());
    tick(&mut bot, &mut game, 1);
    assert!(bot.shared.is_running);
    run(&mut bot, &mut game, "/dtb buff Bob with heavy banes");
    run(&mut bot, &mut game, "/dtb buff");
    game.add_object(GameObject {
        id: 7,
        name: "Cy".to_owned(),
        object_class: ObjectClass::Player,
        ..GameObject::default()
    });
    game.selection = Some(7);
    run(&mut bot, &mut game, "/dtb buff");
    run(&mut bot, &mut game, "/dtb buff Dee");
    run(&mut bot, &mut game, "/dtb stop");
    let echoes = common::echoes(&game);
    for line in [
        "Bot is not running, won't forcebuff.",
        "Bot is not running, won't add buffs to queue.",
        "Config/Bot/Enabled = True",
        "Adding Bob to the buff queue with profiles: ",
        "You must have a player selected to use this command.",
        "Adding Cy to the buff queue using treestats profile buffs",
        "Adding Dee to the buff queue using treestats profile buffs",
        "Config/Bot/Enabled = False",
    ] {
        assert!(echoes.contains(&line.to_owned()), "{line}: {echoes:?}");
    }
    assert_eq!(
        bot.shared.queue,
        vec![
            commands::PlayerCommand::new("Bob", "heavy banes"),
            commands::PlayerCommand::new("Cy", "buff"),
            commands::PlayerCommand::new("Dee", "buff"),
        ]
    );
    tick(&mut bot, &mut game, 1);
    assert!(!bot.shared.is_running);
    // The queue is forgotten at stop.
    assert!(bot.shared.queue.is_empty());
    let _ = ME;
}

#[test]
fn whereto_names_the_ties_and_the_secondary_command_names_the_primary() {
    let mut game = game();
    let mut bot = running(&mut game);
    bot.with(&mut game, |_, cx| {
        let dothingsbot::bot::Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.portals.enabled, true);
        config.set(
            cx.game,
            log,
            |v| &mut v.portals.secondary_portal_extra_command,
            "tf".to_owned(),
        );
        config.set(
            cx.game,
            log,
            |v| &mut v.portals.portal_gems,
            vec![
                "aerlinthe|Aerlinthe Portal Gem|90|10236".to_owned(),
                "bad|entry".to_owned(),
            ],
        );
    });
    send_tell(&mut bot, &mut game, "Bob", "whereto");
    send_tell(&mut bot, &mut game, "Bob", "whereto tf");
    send_tell(&mut bot, &mut game, "Bob", "whereto aerlinthe");
    send_tell(&mut bot, &mut game, "Bob", "whereto nowhere");
    assert_eq!(
        pending(&bot),
        vec![
            "/tell Bob, I am currently tied to Somewhere and Somewhere else. '/t Bot, primary' for Somewhere. '/t Bot, secondary' for Somewhere else",
            "/tell Bob, I can also summon: aerlinthe",
            "/tell Bob, If you '/t Bot, tf' I will summon Somewhere",
            "/tell Bob, If you '/t Bot, aerlinthe' I will summon Aerlinthe Portal Gem",
            "/tell Bob, I don't know how to summon 'nowhere'",
        ]
    );
}

#[test]
fn messages_and_gifts_are_logged_and_thanked() {
    let mut game = game();
    let mut bot = running(&mut game);
    send_tell(&mut bot, &mut game, "Bob", "message");
    send_tell(&mut bot, &mut game, "Bob", "message the bot is great");
    bot.on_event(
        &mut game,
        &dothingsbot::game::BotEvent::Chat {
            text: "Bob gives you 1,000 Pyreals.".to_owned(),
            color: 0,
        },
    );
    assert_eq!(
        pending(&bot),
        vec![
            "/tell Bob, You should specify a message after that command.  eg: /t Bot, message hello!",
            "/tell Bob, I got your message, thanks!",
            "/tell Bob, Thank you for the Pyreals x1000!",
        ]
    );
    let messages = game
        .data_text("Coldeve/Bot/messages.txt")
        .expect("messages");
    assert!(
        messages.ends_with("|Bob|the bot is great\r\n"),
        "{messages}"
    );
    let gifts = game.data_text("Coldeve/Bot/gifts.txt").expect("gifts");
    assert!(gifts.ends_with("|Bob|Pyreals\r\n"), "{gifts}");
    let stats = bot
        .shared
        .stats
        .global
        .donations
        .get(&"Pyreals".to_owned())
        .copied();
    assert_eq!(stats, Some(1000));
}

#[test]
fn a_queued_job_whose_dispatch_throws_stays_at_the_head_and_is_retried() {
    const SAME_KEY: &str = "Error: An item with the same key has already been added.";
    let mut game = game();
    let mut bot = running(&mut game);
    // Two portal gem commands differing only in case: PortalGemCommands()
    // threw for every command that reached it.
    bot.with(&mut game, |_, cx| {
        let dothingsbot::bot::Shared { config, log, .. } = &mut *cx.bot;
        config.set(
            cx.game,
            log,
            |v| &mut v.portals.portal_gems,
            vec![
                "town|Town Gem|0|1".to_owned(),
                "Town|Other Gem|0|1".to_owned(),
            ],
        );
    });
    bot.shared
        .queue
        .push(commands::PlayerCommand::new("Al", "town"));
    game.clear_actions();
    tick(&mut bot, &mut game, 3100 / 60);
    let thrown = common::echoes(&game)
        .iter()
        .filter(|e| *e == SAME_KEY)
        .count();
    // Once a second, the entry never removed.
    assert_eq!(thrown, 3);
    assert_eq!(
        bot.shared.queue,
        vec![commands::PlayerCommand::new("Al", "town")]
    );
    assert!(bot.machine.is_in_state("BotIdleState"));
}

#[test]
fn paused_jobs_resume_newest_first_by_whole_seconds() {
    use dothingsbot::player_data::PlayerData;
    use dothingsbot::storage::Paths;
    let mut game = game();
    let paths = Paths::new("Coldeve", "Bot");
    let now = game.now_ms;
    // Al's file is the oldest; Bob's and Cy's newer (Cy's by 0.9 s more,
    // which the original's whole-second comparison counted as equal: .NET's
    // quicksort then put Cy first).
    for (name, written) in [
        ("Al", now - 60_000),
        ("Bob", now - 2_000),
        ("Cy", now - 1_100),
    ] {
        let mut data = PlayerData::new(name);
        data.job_type = "odd".to_owned();
        let key = paths.resumable_user(name);
        game.data.insert(key.clone(), data.to_json().into_bytes());
        game.modified.insert(key, written);
    }
    let mut bot = running(&mut game);
    tick(&mut bot, &mut game, 25);
    let tried: Vec<String> = common::echoes(&game)
        .into_iter()
        .filter(|e| e.starts_with("Attempting to resume"))
        .collect();
    assert_eq!(
        tried,
        [
            "Attempting to resume job type 'odd' for player Cy",
            "Attempting to resume job type 'odd' for player Bob",
            "Attempting to resume job type 'odd' for player Al",
        ]
    );
}

#[test]
fn logs_are_appended_once_per_file_per_tick() {
    let mut game = game();
    let gifts = "Coldeve/Bot/gifts.txt";
    game.data
        .insert(gifts.to_owned(), b"24/01/01 1:00|Al|Pyreal\r\n".to_vec());
    let mut bot = running(&mut game);
    game.appends.clear();
    bot.with(&mut game, |_, cx| {
        cx.echo("one");
        cx.echo("two");
        dothingsbot::util::write_gift_to_log(cx.game, &mut cx.bot.log, "Bob", "Taper");
        cx.exception("Test", "boom");
    });
    tick(&mut bot, &mut game, 1);
    // The gift is appended at once, the exception block too; the debug
    // lines of the tick in one append.
    let debug = game
        .appends
        .iter()
        .filter(|k| k.contains("/logs/debug."))
        .count();
    assert_eq!(debug, 1);
    assert_eq!(game.appends.iter().filter(|k| *k == gifts).count(), 1);
    assert_eq!(
        game.appends
            .iter()
            .filter(|k| k.ends_with("exceptions.txt"))
            .count(),
        1
    );
    let text = game.data_text(gifts).unwrap();
    assert!(text.starts_with("24/01/01 1:00|Al|Pyreal\r\n"));
    assert!(text.ends_with("|Bob|Taper\r\n"));
    let debug_text = game
        .data
        .iter()
        .find(|(k, _)| k.contains("/logs/debug."))
        .map(|(_, v)| String::from_utf8_lossy(v).into_owned())
        .unwrap();
    assert!(debug_text.contains(" one\r\n") && debug_text.contains(" two\r\n"));
    // The next tick's lines go out with that tick, not two seconds later.
    bot.with(&mut game, |_, cx| cx.echo("three"));
    tick(&mut bot, &mut game, 1);
    let debug_text = game
        .data
        .iter()
        .find(|(k, _)| k.contains("/logs/debug."))
        .map(|(_, v)| String::from_utf8_lossy(v).into_owned())
        .unwrap();
    assert!(debug_text.contains(" three\r\n"));
}

#[test]
fn about_and_version_credit_trevis_and_link_nowhere() {
    let mut game = game();
    let mut bot = running(&mut game);
    send_tell(&mut bot, &mut game, "Bob", "about");
    send_tell(&mut bot, &mut game, "Al", "version");
    let v = env!("CARGO_PKG_VERSION");
    assert_eq!(
        pending(&bot),
        vec![
            format!("/tell Bob, I'm a Bot running DoThingsBot v{v} by trevis, on OpenAC."),
            format!("/tell Al, I'm a Bot running DoThingsBot v{v} by trevis, on OpenAC."),
        ]
    );
}
