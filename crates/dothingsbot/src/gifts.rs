//! Gifts and messages (§4.13): what the Logs pages of the main window did
//! besides showing the logs. A gift (`X gives you Y.`) is thanked, counted
//! as a donation and logged in `gifts.txt`; `message …` is logged in
//! `messages.txt`. Both only while `Config/Bot/Enabled` is on.

use std::sync::LazyLock;

use openac_plugin_compat::number::{NumberStyles, parse_i32};
use openac_plugin_compat::regex::{DotNetRegex, RegexOptions};

use crate::bot::Ctx;
use crate::game::{ChatCommand, Root, StringKey};
use crate::storage;
use crate::{stats, util};

/// `^(?<player>[^"]+) gives you (?<amount>(\d|,)*) ?(?<item>[^"]+)\.$`.
static GIVES_YOU: LazyLock<Option<DotNetRegex>> = LazyLock::new(|| {
    DotNetRegex::new(
        r#"^(?<player>[^"]+) gives you (?<amount>(\d|,)*) ?(?<item>[^"]+)\.$"#,
        RegexOptions::NONE,
    )
    .ok()
});

/// The log pages create `gifts.txt` and `messages.txt` when missing.
pub fn ensure_log_files(cx: &mut Ctx<'_>) {
    let paths = cx.paths();
    for key in [paths.gifts(), paths.messages()] {
        if !storage::exists(cx.game, &key)
            && let Err(e) = cx.game.storage_write(&key, b"")
        {
            cx.exception("File.Create", &e);
        }
    }
}

/// `LogsGiftsPage.Current_ChatBoxMessage`.
pub fn on_chat_line(cx: &mut Ctx<'_>, text: &str) {
    if !cx.bot.config.enabled() {
        return;
    }
    let Some(re) = GIVES_YOU.as_ref() else {
        return;
    };
    let Ok(Some(m)) = re.find(text) else {
        return;
    };
    let player = m.group("player").value.to_owned();
    let mut item = m.group("item").value.to_owned();
    let amount_text = m.group("amount").value.replace(',', "");
    // Int32.TryParse leaves 0 behind when it fails.
    let amount = if amount_text.is_empty() {
        1
    } else {
        parse_i32(&amount_text, NumberStyles::INTEGER).unwrap_or(0)
    };
    let found = cx.game.inventory().into_iter().find(|o| {
        (amount == 1 && o.name == item)
            || (amount > 1 && o.string(StringKey::SecondaryName, "") == item)
    });
    if let Some(o) = found {
        item = o.name;
    }
    stats::add_player_donation(cx, &player, &item, amount);
    if amount > 1 {
        cx.tell(&player, &format!("Thank you for the {item} x{amount}!"));
    } else {
        cx.tell(&player, &format!("Thank you for the {item}!"));
    }
    util::write_gift_to_log(cx.game, &mut cx.bot.log, &player, &item);
    cx.bot.ui.gifts_changed = true;
}

/// `LogsMessagesPage.ChatManager_ChatCommand`.
pub fn on_command(cx: &mut Ctx<'_>, e: &ChatCommand) {
    if !cx.bot.config.enabled() || e.command != "message" {
        return;
    }
    let text = e.arguments.clone().unwrap_or_default();
    if text.trim().is_empty() {
        let me = cx.my_name();
        cx.tell(
            &e.player_name,
            &format!(
                "You should specify a message after that command.  eg: /t {me}, message hello!"
            ),
        );
        return;
    }
    util::write_message_to_log(cx.game, &mut cx.bot.log, &e.player_name, &text);
    cx.tell(&e.player_name, "I got your message, thanks!");
    cx.bot.ui.messages_changed = true;
}

/// A log file as its page lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogRows {
    /// `(time, player, text)` for each line of exactly three `|`-separated
    /// parts, newest first.
    pub rows: Vec<(String, String, String)>,
    /// The file has no lines at all: the page shows its "No … received"
    /// row (the original counted the raw lines, not the rows shown).
    pub no_lines: bool,
}

/// The lines of a log file, for the windows, read as `StreamReader.ReadLine`
/// splits them (at `\r\n`, `\r` or `\n`; no empty line after a final
/// break).
pub fn read_log(cx: &mut Ctx<'_>, messages: bool) -> LogRows {
    let paths = cx.paths();
    let key = if messages {
        paths.messages()
    } else {
        paths.gifts()
    };
    let text = storage::read_text(cx.game, Root::Data, &key)
        .ok()
        .flatten()
        .unwrap_or_default();
    let lines = read_lines(&text);
    let mut rows: Vec<(String, String, String)> = lines
        .iter()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('|').collect();
            (parts.len() == 3).then(|| {
                (
                    parts[0].to_owned(),
                    parts[1].to_owned(),
                    parts[2].to_owned(),
                )
            })
        })
        .collect();
    rows.reverse();
    LogRows {
        rows,
        no_lines: lines.is_empty(),
    }
}

/// `StreamReader.ReadLine` until it returns null.
fn read_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
        lines.push(&rest[..end]);
        rest = &rest[end..];
        rest = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix('\r'))
            .or_else(|| rest.strip_prefix('\n'))
            .unwrap_or(rest);
    }
    lines
}
