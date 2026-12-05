//! The chat manager (§2.1, §2.6): tells parsed into commands, the outbound
//! queue's throttle and duplicate window, spam formatting.

mod common;

use dothingsbot::chat::{
    self, Inbound, clean_message, is_chat_command, parse_inbound, source_of_chat,
};
use dothingsbot::game::ChatCommand;

use common::{game, tell};

#[test]
fn a_tell_becomes_a_command_with_the_first_word_lower_cased() {
    let line = tell("Bob O'Neil", "HEAVY Banes  prots");
    assert_eq!(
        parse_inbound(&line),
        Some(Inbound::Command(ChatCommand {
            player_name: "Bob O'Neil".to_owned(),
            command: "heavy".to_owned(),
            arguments: Some("Banes  prots".to_owned()),
            text: line.clone(),
        }))
    );
    let one = tell("Bob", "help");
    let Some(Inbound::Command(c)) = parse_inbound(&one) else {
        panic!("a command");
    };
    assert_eq!(c.arguments, None);
}

#[test]
fn names_outside_the_tell_pattern_are_not_commands() {
    // A '+' (an admin) is not in [\w\s'-].
    assert_eq!(parse_inbound(&tell("+Admin", "help")), None);
    // An NPC's tell has no link.
    assert_eq!(parse_inbound("Master Arbitrator tells you, \"hi\""), None);
}

#[test]
fn whereto_in_local_chat_is_answered() {
    let say = "<Tell:IIDString:5:Bob>Bob<\\Tell> says, \"whereto\"";
    assert_eq!(
        parse_inbound(say),
        Some(Inbound::WhereTo {
            player: "Bob".to_owned(),
            arguments: String::new()
        })
    );
    let say = "<Tell:IIDString:5:Bob>Bob<\\Tell> says, \"whereto tn\"";
    assert_eq!(
        parse_inbound(say),
        Some(Inbound::WhereTo {
            player: "Bob".to_owned(),
            arguments: "tn".to_owned()
        })
    );
    // Case-sensitive.
    assert_eq!(
        parse_inbound("<Tell:IIDString:5:Bob>Bob<\\Tell> says, \"Whereto\""),
        None
    );
}

#[test]
fn the_source_and_the_clean_message_drop_the_link() {
    let line = tell("Bob", "hi");
    assert_eq!(source_of_chat(&line), "Bob");
    assert_eq!(clean_message(&line), "Bob tells you, \"hi\"");
}

#[test]
fn chat_and_commands_are_told_apart() {
    assert!(is_chat_command("/tell Bob, hi"));
    assert!(is_chat_command("/T Bob, hi"));
    assert!(is_chat_command("/s hello"));
    assert!(is_chat_command("hello"));
    assert!(is_chat_command(":waves"));
    assert!(!is_chat_command("/dtb start"));
    assert!(!is_chat_command("*waves*"));
    assert!(!is_chat_command("@vt start"));
}

#[test]
fn spam_becomes_an_emote_marked_b() {
    let mut game = game();
    let mut bot = common::logged_in(&mut game);
    bot.shared
        .chat
        .add_spam_to_chat_box("/s I am out of: Lead Scarabs");
    bot.shared.chat.add_spam_to_chat_box("I'm a DoThingsBot.");
    bot.shared.chat.add_spam_to_chat_box("/e waves");
    bot.shared.chat.add_spam_to_chat_box(":waves");
    bot.shared.chat.add_spam_to_chat_box("/vt start");
    assert_eq!(
        bot.shared.chat.pending_messages(),
        vec![
            "/e says, \"I am out of: Lead Scarabs\" -b-",
            "/e says, \"I'm a DoThingsBot.\" -b-",
            "/e waves -b-",
            ":waves -b-",
        ]
    );
    assert_eq!(bot.shared.chat.pending_commands(), vec!["/vt start"]);
}

#[test]
fn the_outbound_queue_waits_3_s_then_sends_one_line_per_500_ms_and_8_per_9_s() {
    let mut game = game();
    let mut bot = common::logged_in(&mut game);
    for i in 0..10 {
        bot.shared.chat.tell("Bob", &format!("line {i}"));
    }
    let think = |bot: &mut dothingsbot::bot::DoThingsBot,
                 game: &mut dothingsbot::game::fake::FakeGame| {
        bot.with(game, |_, cx| chat::think(cx));
    };
    think(&mut bot, &mut game);
    assert!(game.submitted().is_empty(), "quiet for 3 s");
    game.advance(3001);
    for _ in 0..180 {
        think(&mut bot, &mut game);
        game.advance(50);
    }
    // 9 s: eight lines, 550 ms apart; the ninth waits for the first to
    // leave the 9-s window.
    let sent = game.submitted();
    assert_eq!(sent.len(), 8, "{sent:?}");
    assert_eq!(sent[0], "/tell Bob, line 0");
    for _ in 0..20 {
        think(&mut bot, &mut game);
        game.advance(50);
    }
    assert_eq!(game.submitted().len(), 10);
}

#[test]
fn a_duplicate_within_the_window_is_dropped() {
    let mut game = game();
    let mut bot = common::logged_in(&mut game);
    game.advance(3001);
    bot.shared.chat.tell("Bob", "same");
    bot.shared.chat.tell("Bob", "same");
    for _ in 0..40 {
        bot.with(&mut game, |_, cx| chat::think(cx));
        game.advance(100);
    }
    assert_eq!(game.submitted(), vec!["/tell Bob, same"]);
}

#[test]
fn a_line_break_in_a_tell_becomes_a_second_tell() {
    let mut game = game();
    let mut bot = common::logged_in(&mut game);
    game.advance(3001);
    bot.shared.chat.tell("Bob", "first\nsecond");
    bot.with(&mut game, |_, cx| chat::think(cx));
    assert_eq!(
        game.submitted(),
        vec!["/tell Bob, first", "/tell Bob, second"]
    );
}

#[test]
fn a_command_goes_out_first_one_per_tick_and_holds_chat_that_tick() {
    let mut game = game();
    let mut bot = common::logged_in(&mut game);
    game.advance(3001);
    bot.shared.chat.tell("Bob", "hi");
    bot.shared.chat.add_to_chat_box("/vt start");
    bot.with(&mut game, |_, cx| chat::think(cx));
    assert_eq!(game.submitted(), vec!["/vt start"]);
    bot.with(&mut game, |_, cx| chat::think(cx));
    assert_eq!(game.submitted(), vec!["/vt start", "/tell Bob, hi"]);
}
