//! DoThingsBot's `ChatManager` (§2.1, §2.6): customer tells parsed into
//! commands, local `whereto`, and the outbound queue (throttled to one chat
//! line per 500 ms and eight per 9 s, duplicates dropped within a window,
//! non-chat commands first, announcements injected).

use std::collections::VecDeque;
use std::sync::LazyLock;

use openac_plugin_compat::DotNetRandom;
use openac_plugin_compat::regex::{DotNetRegex, RegexOptions};

use crate::bot::Ctx;
use crate::game::ChatCommand;
use crate::{announcements, components};

/// `ChatManager.ChatCommandDelay`: milliseconds between two chat lines.
pub const CHAT_COMMAND_DELAY_MS: i64 = 500;

fn regex(pattern: &str) -> Option<DotNetRegex> {
    DotNetRegex::new(pattern, RegexOptions::NONE).ok()
}

/// `<Tell:IIDString:id:Name>Name<\Tell> tells you, "msg"`.
static PLAYER_TELLS_YOU: LazyLock<Option<DotNetRegex>> = LazyLock::new(|| {
    regex(
        r#"^<Tell:IIDString:[0-9]+:(?<name>[\w\s'-]+)>[\w\s'-]+<\\Tell> tells you, "(?<msg>.*)"$"#,
    )
});
/// `<Tell:IIDString:id:Name>Name<\Tell> says, "msg"`.
static PLAYER_SAYS_LOCAL: LazyLock<Option<DotNetRegex>> = LazyLock::new(|| {
    regex(r#"^<Tell:IIDString:[0-9]+:(?<name>[\w\s'-]+)>[\w\s'-]+<\\Tell> says, "(?<msg>.*)"$"#)
});
/// `[Channel] <Tell:…>Name<\Tell> says, "msg"`.
static PLAYER_SAYS_CHANNEL: LazyLock<Option<DotNetRegex>> = LazyLock::new(|| {
    regex(
        r#"^\[(?<channel>.+)]+ <Tell:IIDString:[0-9]+:(?<name>[\w\s'-]+)>[\w\s'-]+<\\Tell> says, "(?<msg>.*)"$"#,
    )
});
/// `Name says, "msg"` (an NPC).
static NPC_SAYS: LazyLock<Option<DotNetRegex>> =
    LazyLock::new(|| regex(r#"^(?<name>[\w\s'-]+) says, "(?<msg>.*)"$"#));
/// `Name tells you, "msg"` (an NPC).
static NPC_TELLS_YOU: LazyLock<Option<DotNetRegex>> =
    LazyLock::new(|| regex(r#"^(?<name>[\w\s'-]+) tells you, "(?<msg>.*)"$"#));
/// Public chat (`PublicChatMessageRegex`), on lower-cased text.
static PUBLIC_CHAT: LazyLock<Option<DotNetRegex>> =
    LazyLock::new(|| regex(r"^([\/@](cg|ct|s|a|e) |:|^(?![:\/@\*])).*$"));
/// Private chat (`PrivateChatMessageRegex`), on lower-cased text.
static PRIVATE_CHAT: LazyLock<Option<DotNetRegex>> =
    LazyLock::new(|| regex(r"^([\/@](tell|reply|rt|r|t) ).*$"));

fn is_match(re: &LazyLock<Option<DotNetRegex>>, text: &str) -> bool {
    re.as_ref()
        .and_then(|r| r.is_match(text).ok())
        .unwrap_or(false)
}

fn group(re: &LazyLock<Option<DotNetRegex>>, text: &str, name: &str) -> Option<String> {
    let r = re.as_ref()?;
    let m = r.find(text).ok()??;
    Some(m.group(name).value.to_owned())
}

/// `Util.IsChat(text, PlayerTellsYou)`.
#[must_use]
pub fn is_player_tell(text: &str) -> bool {
    is_match(&PLAYER_TELLS_YOU, text)
}

/// `Util.IsChat(text, PlayerSaysLocal)`.
#[must_use]
pub fn is_player_says_local(text: &str) -> bool {
    is_match(&PLAYER_SAYS_LOCAL, text)
}

/// `Util.GetSourceOfChat`: the speaker, without the tell link markup.
#[must_use]
pub fn source_of_chat(text: &str) -> String {
    let mut is_says = is_match(&NPC_SAYS, text)
        || is_match(&PLAYER_SAYS_CHANNEL, text)
        || is_match(&PLAYER_SAYS_LOCAL, text);
    let mut is_tell = is_match(&NPC_TELLS_YOU, text) || is_match(&PLAYER_TELLS_YOU, text);
    let says_at = text.find(" says, \"");
    let tell_at = text.find(" tells you");
    if is_says && is_tell {
        if says_at <= tell_at {
            is_tell = false;
        } else {
            is_says = false;
        }
    }
    let source = if is_says {
        says_at.map_or("", |i| &text[..i])
    } else if is_tell {
        tell_at.map_or("", |i| &text[..i])
    } else {
        return String::new();
    };
    let mut source = source.trim().to_owned();
    if source.contains('>') && source.contains('<') {
        if let Some(gt) = source.find('>') {
            source = source[gt + 1..].to_owned();
        }
        if let Some(lt) = source.find('<') {
            source.truncate(lt);
        }
    }
    source
}

/// `Util.GetMessageFromChat`: the quoted words of a tell or a local say.
#[must_use]
pub fn message_from_chat(text: &str) -> Option<String> {
    if is_player_tell(text) {
        group(&PLAYER_TELLS_YOU, text, "msg")
    } else if is_player_says_local(text) {
        group(&PLAYER_SAYS_LOCAL, text, "msg")
    } else {
        None
    }
}

/// `Util.CleanMessage`: the tell link markup removed (twice at most).
#[must_use]
pub fn clean_message(text: &str) -> String {
    let mut output = text.to_owned();
    for _ in 0..2 {
        let lt = output.find('<');
        let gt = output.find('>');
        let comma = output.find(',');
        if let (Some(lt), Some(gt), Some(comma)) = (lt, gt, comma)
            && lt < gt
            && gt < comma
        {
            output = format!("{}{}", &output[..lt], &output[gt + 1..]);
        }
    }
    output
}

/// What a chat-window line means to the chat manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inbound {
    /// A customer command (from a tell).
    Command(ChatCommand),
    /// `whereto` said in local chat, with what followed `whereto `.
    WhereTo {
        /// Who said it.
        player: String,
        /// The argument (empty for none).
        arguments: String,
    },
}

/// `ChatManager.Current_ChatBoxMessage`'s parse: a tell becomes a command
/// (first word lower-cased; the rest re-joined, case kept); a local
/// `whereto` becomes [`Inbound::WhereTo`].
#[must_use]
pub fn parse_inbound(text: &str) -> Option<Inbound> {
    if is_player_tell(text) {
        let player = source_of_chat(text);
        let message = message_from_chat(text)?;
        let words: Vec<&str> = message.split(' ').collect();
        let command = words.first().map(|w| w.to_lowercase()).unwrap_or_default();
        let arguments = (words.len() > 1).then(|| words[1..].join(" "));
        return Some(Inbound::Command(ChatCommand {
            player_name: player,
            command,
            arguments,
            text: text.to_owned(),
        }));
    }
    if is_player_says_local(text) {
        let message = message_from_chat(text)?;
        let player = source_of_chat(text);
        if message == "whereto" {
            return Some(Inbound::WhereTo {
                player,
                arguments: String::new(),
            });
        }
        if message.starts_with("whereto ") {
            return Some(Inbound::WhereTo {
                player,
                arguments: message.replace("whereto ", ""),
            });
        }
    }
    None
}

/// `ChatManager.IsChatCommand`: public or private chat.
#[must_use]
pub fn is_chat_command(command: &str) -> bool {
    let lower = command.to_lowercase();
    is_match(&PUBLIC_CHAT, &lower) || is_match(&PRIVATE_CHAT, &lower)
}

/// The outbound queues and their clocks (`ChatManager`'s statics; the
/// queues are new at each login, the clocks live for the plugin's load).
#[derive(Debug)]
pub struct ChatManager {
    message_queue: VecDeque<String>,
    command_queue: VecDeque<String>,
    last_chat_command_sent_at: Option<i64>,
    last_announcement_time: i64,
    chat_message_times: Vec<i64>,
    first_thought: i64,
    last_message: String,
    last_message_was_comps_warning: bool,
    rng: DotNetRandom,
    created: bool,
}

impl ChatManager {
    /// The chat manager the first login creates.
    #[must_use]
    pub fn new(now: i64, seed: u64) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        let seed = seed as i32;
        Self {
            message_queue: VecDeque::new(),
            command_queue: VecDeque::new(),
            last_chat_command_sent_at: None,
            last_announcement_time: now,
            chat_message_times: Vec::new(),
            first_thought: now,
            last_message: String::new(),
            last_message_was_comps_warning: false,
            rng: DotNetRandom::new(seed),
            created: false,
        }
    }

    /// A login's `new ChatManager()`: fresh queues. The statics (the clocks,
    /// the last message) live for the plugin's load; the first login starts
    /// the 3 s quiet period.
    pub fn on_login(&mut self, now: i64) {
        if !self.created {
            self.created = true;
            self.first_thought = now;
            self.last_announcement_time = now;
        }
        self.message_queue.clear();
        self.command_queue.clear();
    }

    /// `ChatManager.ResetAnnouncementTimer`.
    pub fn reset_announcement_timer(&mut self, now: i64) {
        self.last_announcement_time = now;
    }

    /// `ChatManager.Tell`: `/tell {player}, {message}`.
    pub fn tell(&mut self, player: &str, message: &str) {
        self.message_queue
            .push_back(format!("/tell {player}, {message}"));
    }

    /// `ChatManager.Say`: `/say {message}`.
    pub fn say(&mut self, message: &str) {
        self.message_queue.push_back(format!("/say {message}"));
    }

    /// `ChatManager.AddToChatBox`: chat to the message queue, anything else
    /// to the command queue.
    pub fn add_to_chat_box(&mut self, command: &str) {
        if is_chat_command(command) {
            self.message_queue.push_back(command.to_owned());
        } else {
            self.command_queue.push_back(command.to_owned());
        }
    }

    /// `ChatManager.AddSpamToChatBox`: announcements as an emote ending in
    /// `-b-` (so chat filters can hide bot spam).
    pub fn add_spam_to_chat_box(&mut self, message: &str) {
        let lower = message.to_lowercase();
        let mut message = message.to_owned();
        if !message.starts_with('*')
            && (is_match(&PUBLIC_CHAT, &lower) || !message.starts_with('/'))
        {
            if message.starts_with("/s ")
                || (!message.starts_with('/') && !message.starts_with(':'))
            {
                message = format!("/e says, \"{}\" -b-", message.replace("/s ", ""));
            } else {
                message = format!("{message} -b-");
            }
        }
        self.add_to_chat_box(&message);
    }

    /// The lines waiting to be sent (chat queue), oldest first.
    #[must_use]
    pub fn pending_messages(&self) -> Vec<String> {
        self.message_queue.iter().cloned().collect()
    }

    /// The commands waiting to be sent, oldest first.
    #[must_use]
    pub fn pending_commands(&self) -> Vec<String> {
        self.command_queue.iter().cloned().collect()
    }

    fn can_send_chat_message(&mut self, now: i64) -> bool {
        self.chat_message_times.retain(|t| now - t <= 9000);
        self.chat_message_times.len() < 8
    }
}

/// `ChatManager.Think`, every bot tick.
pub fn think(cx: &mut Ctx<'_>) {
    let now = cx.now;
    if now - cx.bot.chat.first_thought < 3000 {
        return;
    }
    let window = i64::from(
        *cx.bot
            .config
            .v
            .bot
            .dont_resend_duplicate_messages_window
            .get(),
    ) * 1000;
    if cx
        .bot
        .chat
        .last_chat_command_sent_at
        .is_none_or(|t| now - t > window)
    {
        cx.bot.chat.last_message.clear();
    }

    // Announcements.
    let interval = i64::from(*cx.bot.config.v.announcements.spam_interval.get()) * 60_000;
    if now - cx.bot.chat.last_announcement_time > interval
        && cx.bot.config.enabled()
        && *cx.bot.config.v.announcements.enabled.get()
    {
        cx.bot.chat.last_announcement_time = now;
        let mut candidates: Vec<String> = cx.bot.config.v.announcements.messages.get().clone();
        if *cx.bot.config.v.announcements.enable_stat_spam.get()
            && let Some(stat) = announcements::random(cx)
            && !stat.is_empty()
        {
            candidates.push(format!("/s {stat}"));
        }
        if !cx.bot.chat.last_message_was_comps_warning
            && components::is_low_on_comps(cx)
            && *cx.bot.config.v.bot.announce_low_components.get()
        {
            let warning = components::low_component_announcement(cx);
            cx.bot.chat.add_spam_to_chat_box(&format!("/s {warning}"));
            cx.bot.chat.last_message_was_comps_warning = true;
        } else if !candidates.is_empty() {
            let count = i32::try_from(candidates.len()).unwrap_or(i32::MAX);
            let r = usize::try_from(cx.bot.chat.rng.next_max(count)).unwrap_or(0);
            let message = candidates[r.min(candidates.len() - 1)].clone();
            cx.bot.chat.add_spam_to_chat_box(&message);
            cx.bot.chat.last_message_was_comps_warning = false;
        }
    }

    // Commands: one per tick, no throttle, and no chat this tick.
    if let Some(command) = cx.bot.chat.command_queue.pop_front() {
        cx.game.chat_submit(&command);
        cx.bot.log.debug(cx.game, &command);
        return;
    }

    // Chat.
    let last = cx.bot.chat.last_chat_command_sent_at;
    if last.is_none_or(|t| now - t > CHAT_COMMAND_DELAY_MS)
        && !cx.bot.chat.message_queue.is_empty()
        && cx.bot.chat.can_send_chat_message(now)
    {
        let Some(command) = cx.bot.chat.message_queue.pop_front() else {
            return;
        };
        if cx.bot.chat.last_message == command {
            cx.bot.log.debug(
                cx.game,
                &format!("Skipping command because it's a dupe: {command}"),
            );
            return;
        }
        cx.bot.chat.last_message.clone_from(&command);
        cx.bot.chat.last_chat_command_sent_at = Some(now);
        cx.bot.chat.chat_message_times.push(now);
        let mut prefix = String::new();
        for part in command.split('\n') {
            if part.is_empty() {
                continue;
            }
            let mut message = part.to_owned();
            if is_match(&PRIVATE_CHAT, &part.to_lowercase()) {
                prefix = part.split(',').next().unwrap_or_default().to_owned();
            } else if !prefix.is_empty() {
                message = format!("{prefix}, {part}");
            }
            cx.game.chat_submit(&message);
            cx.bot.log.debug(cx.game, &message);
        }
    }
}
