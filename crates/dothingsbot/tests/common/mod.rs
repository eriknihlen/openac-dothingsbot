//! Shared test helpers: a fake game with a character, a logged-in bot, and
//! chat lines as the client prints them.
#![allow(dead_code)]

use dothingsbot::bot::DoThingsBot;
use dothingsbot::game::fake::FakeGame;
use dothingsbot::game::{BotEvent, option};

/// The bot's id.
pub const ME: i32 = 0x5000_000A;

/// A golden file's bytes.
pub fn golden(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A golden file's text.
pub fn golden_text(name: &str) -> String {
    String::from_utf8(golden(name)).expect("utf-8")
}

/// A fake game with the bot `Bot` on `Coldeve`, the craft dialog on.
pub fn game() -> FakeGame {
    let mut game = FakeGame::with_character(ME, "Bot", "Coldeve");
    game.options
        .insert(option::USE_CRAFT_SUCCESS_DIALOG.to_owned(), true);
    game
}

/// A bot logged in on `game` (its `config.xml` fresh).
pub fn logged_in(game: &mut FakeGame) -> DoThingsBot {
    let mut bot = DoThingsBot::new(game.now_ms, 1);
    bot.login(game);
    bot
}

/// A bot logged in and started (`Config/Bot/Enabled` on), its machine in
/// the idle state.
pub fn running(game: &mut FakeGame) -> DoThingsBot {
    let mut bot = logged_in(game);
    bot.with(game, |_, cx| {
        let dothingsbot::bot::Shared { config, log, .. } = &mut *cx.bot;
        // No startup announcement in the way of the tests' replies.
        config.set(
            cx.game,
            log,
            |v| &mut v.announcements.startup_message,
            String::new(),
        );
        config.set(cx.game, log, |v| &mut v.bot.enabled, true);
    });
    tick(&mut bot, game, 1);
    assert!(bot.shared.is_running);
    bot
}

/// `n` bot ticks, 60 ms apart.
pub fn tick(bot: &mut DoThingsBot, game: &mut FakeGame, n: usize) {
    for _ in 0..n {
        game.advance(60);
        bot.think(game);
    }
}

/// A tell from `player` as the chat window prints it.
pub fn tell(player: &str, message: &str) -> String {
    format!("<Tell:IIDString:1343111160:{player}>{player}<\\Tell> tells you, \"{message}\"")
}

/// Sends a tell to the bot.
pub fn send_tell(bot: &mut DoThingsBot, game: &mut FakeGame, player: &str, message: &str) {
    bot.on_event(
        game,
        &BotEvent::Chat {
            text: tell(player, message),
            color: 4,
        },
    );
}

/// The chat lines waiting to go out.
pub fn pending(bot: &DoThingsBot) -> Vec<String> {
    bot.shared.chat.pending_messages()
}

/// The echoes since the last clear, without the `[DoThingsBot] ` prefix.
pub fn echoes(game: &FakeGame) -> Vec<String> {
    game.echoes()
        .into_iter()
        .map(|e| {
            e.strip_prefix("[DoThingsBot] ")
                .map(str::to_owned)
                .unwrap_or(e)
        })
        .collect()
}
