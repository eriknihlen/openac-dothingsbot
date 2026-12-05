//! The bot: DoThingsBot's `DoThingsBot` class (start, stop, the think
//! loop, queue dispatch and job resume, §1.1, §3.3) and `PluginCore`'s
//! login and logoff, over the shared state every state reaches through
//! [`Ctx`].

use crate::bundle::{BundleRef, CraftMode, EquipMode, ItemBundle};
use crate::chat::{self, ChatManager, Inbound};
use crate::commands::{self, PlayerCommand};
use crate::config::Config;
use crate::fsm::Machine;
use crate::game::{
    BotEvent, CharacterIdentity, ChatCommand, CombatMode, Confirmation, Game, ObjectId, Root,
    option,
};
use crate::states::idle::BotIdleState;
use crate::states::start::BotStartState;
use crate::stats::{self, Stats};
use crate::storage::{self, Paths};
use crate::util::{self, Log, Stacker};
use crate::{buffs, gifts, lost_items, monster_detector, recipes};

/// What the windows (slice B4) are asked to do by the bot.
#[derive(Debug, Default)]
pub struct UiRequests {
    /// A job started for this owner: show their stats when the stats
    /// window shows its character tab (`BotStartState`).
    pub show_character_stats: Option<String>,
    /// The gifts log changed.
    pub gifts_changed: bool,
    /// The messages log changed.
    pub messages_changed: bool,
}

/// Everything the states and the dispatcher share (DoThingsBot's fields and
/// `Globals`).
#[derive(Debug)]
pub struct Shared {
    /// The settings.
    pub config: Config,
    /// The chat manager.
    pub chat: ChatManager,
    /// The logs.
    pub log: Log,
    /// Session and global stats (`Globals.Stats`).
    pub stats: Stats,
    /// The job queue.
    pub queue: Vec<PlayerCommand>,
    /// The job being worked on.
    pub current_bundle: Option<BundleRef>,
    /// Set by every finished job: the idle state re-equips.
    pub needs_equipment_check: bool,
    /// A trade is open (from the trade events).
    pub has_trade_open: bool,
    /// Its partner.
    pub trade_partner_id: ObjectId,
    /// The bot is running.
    pub is_running: bool,
    /// When it started (UTC ms).
    pub bot_started_at: i64,
    /// A character is logged in.
    pub is_logged_in: bool,
    /// The character.
    pub me: CharacterIdentity,
    /// The character's folder.
    pub paths: Option<Paths>,
    /// Buff and bot profiles (slice B1).
    pub buffs: buffs::Buffs,
    /// Recipes and tools (slice B2).
    pub recipes: recipes::Recipes,
    /// The lost-items scan (slice B3).
    pub lost_items: lost_items::LostItems,
    /// The dangerous-monster check (slice B3).
    pub monster_detector: monster_detector::MonsterDetector,
    /// The stacking helper's state.
    pub stacker: Stacker,
    /// The last yes/no question the server asked, until answered.
    pub pending_confirmation: Option<Confirmation>,
    /// When the combat mode was last requested (`Util.EnsureCombatState`).
    pub last_combat_state_command: Option<i64>,
    /// Requests for the windows.
    pub ui: UiRequests,
    /// Child machines of exited parent states whose current state still
    /// listens: the original stopped a child machine without calling its
    /// state's `Exit`, so that state kept its event handlers until the
    /// plugin unloaded. They hear every event before the live machine.
    pub orphaned_machines: Vec<Machine>,
    /// The character's own trade acceptance as last seen (see
    /// [`DoThingsBot::hear_own_accept`]).
    pub own_trade_accepted: bool,
    last_dequeue: i64,
}

impl Shared {
    /// The state before any login.
    #[must_use]
    pub fn new(now: i64, seed: u64) -> Self {
        Self {
            config: Config::default(),
            chat: ChatManager::new(now, seed),
            log: Log::new(),
            stats: Stats::default(),
            queue: Vec::new(),
            current_bundle: None,
            needs_equipment_check: true,
            has_trade_open: false,
            trade_partner_id: 0,
            is_running: false,
            bot_started_at: 0,
            is_logged_in: false,
            me: CharacterIdentity::default(),
            paths: None,
            buffs: buffs::Buffs::default(),
            recipes: recipes::Recipes::default(),
            lost_items: lost_items::LostItems::default(),
            monster_detector: monster_detector::MonsterDetector::default(),
            stacker: Stacker::default(),
            pending_confirmation: None,
            last_combat_state_command: None,
            ui: UiRequests::default(),
            orphaned_machines: Vec::new(),
            own_trade_accepted: false,
            last_dequeue: now,
        }
    }
}

/// What a state, the dispatcher and the helpers work with: the game, the
/// shared state, and the time of this call (UTC ms).
pub struct Ctx<'a> {
    /// The game.
    pub game: &'a mut dyn Game,
    /// The shared state.
    pub bot: &'a mut Shared,
    /// Now, UTC milliseconds (read once per plugin call).
    pub now: i64,
}

impl std::fmt::Debug for Ctx<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ctx")
            .field("now", &self.now)
            .finish_non_exhaustive()
    }
}

impl Ctx<'_> {
    /// `Util.WriteToChat`.
    pub fn echo(&mut self, message: &str) {
        self.bot.log.echo(self.game, message);
    }

    /// `Util.WriteToDebugLog`.
    pub fn debug(&mut self, message: &str) {
        self.bot.log.debug(self.game, message);
    }

    /// `Util.LogException` for a failure of `what`.
    pub fn exception(&mut self, what: &str, error: &str) {
        self.bot.log.error(self.game, what, error);
    }

    /// `ChatManager.Tell`.
    pub fn tell(&mut self, player: &str, message: &str) {
        self.bot.chat.tell(player, message);
    }

    /// `ChatManager.Say`.
    pub fn say(&mut self, message: &str) {
        self.bot.chat.say(message);
    }

    /// The character's name (`CharacterFilter.Name`).
    #[must_use]
    pub fn my_name(&self) -> String {
        self.bot.me.name.clone()
    }

    /// The character's id (`CharacterFilter.Id`).
    #[must_use]
    pub fn my_id(&self) -> ObjectId {
        self.bot.me.id
    }

    /// The character's folder (`<Server>/<Character>/`); an empty one
    /// before login.
    #[must_use]
    pub fn paths(&self) -> Paths {
        self.bot.paths.clone().unwrap_or_else(|| Paths::new("", ""))
    }

    /// `Util.EnsureCombatState`: true when already in `mode`; otherwise asks
    /// for it at most every 2500 ms and answers false.
    pub fn ensure_combat_state(&mut self, mode: CombatMode) -> bool {
        if self.game.combat_mode() != mode {
            if self
                .bot
                .last_combat_state_command
                .is_none_or(|t| self.now - t > 2500)
            {
                self.bot.last_combat_state_command = Some(self.now);
                self.game.set_combat_mode(mode);
            }
            return false;
        }
        true
    }

    /// `Util.StopMoving`: the stop key, unless the chat input has focus.
    pub fn stop_moving(&mut self) {
        if !self.game.chat_input_active() {
            self.game.stop_moving();
        }
    }

    /// `PostMessageTools.ClickYes`: accept the open question, if any.
    pub fn click_yes(&mut self) {
        self.answer_open_dialog(true);
    }

    /// `PostMessageTools.ClickNo`: decline the open question, if any.
    pub fn click_no(&mut self) {
        self.answer_open_dialog(false);
    }

    fn answer_open_dialog(&mut self, accept: bool) {
        let open = self
            .game
            .open_dialog()
            .or_else(|| self.bot.pending_confirmation.clone());
        if let Some(c) = open {
            self.game.answer_dialog(c.context_id, accept);
        }
        self.bot.pending_confirmation = None;
    }
}

/// The bot: the shared state and the top-level state machine.
#[derive(Debug)]
pub struct DoThingsBot {
    /// The shared state.
    pub shared: Shared,
    /// The top-level machine.
    pub machine: Machine,
}

impl DoThingsBot {
    /// A bot before any login.
    #[must_use]
    pub fn new(now: i64, seed: u64) -> Self {
        Self {
            shared: Shared::new(now, seed),
            machine: Machine::new(),
        }
    }

    /// Runs `f` with a context over this bot's shared state.
    pub fn with<R>(
        &mut self,
        game: &mut dyn Game,
        f: impl FnOnce(&mut Machine, &mut Ctx<'_>) -> R,
    ) -> R {
        let now = game.now_ms();
        let mut cx = Ctx {
            game,
            bot: &mut self.shared,
            now,
        };
        f(&mut self.machine, &mut cx)
    }

    /// `PluginCore.CharacterFilter_LoginComplete` (§1.1).
    pub fn login(&mut self, game: &mut dyn Game) {
        let Some(me) = game.character() else {
            return;
        };
        // The files live under the server's name: wait until the client knows it.
        if me.server.trim().is_empty() {
            return;
        }
        let now = game.now_ms();
        let paths = Paths::new(&me.server, &me.name);
        self.shared.me = me;
        self.shared.paths = Some(paths.clone());
        self.shared.log.set_paths(Some(paths.clone()));
        self.with(game, |machine, cx| {
            let config_key = paths.config();
            let had_data = storage::exists(cx.game, &config_key);
            if let Err(e) = storage::create_data_directories(cx.game, &paths) {
                cx.exception("Util.CreateDataDirectories", &e);
            }
            truncate_log_files(cx, &paths);
            prune_old_logs(cx, &paths);
            cx.debug("LoginComplete");
            let shown = cx
                .game
                .storage_describe()
                .map_or_else(|| config_key.clone(), |root| format!("{root}/{config_key}"));
            cx.echo(&format!("Config file: {shown}"));
            if !had_data {
                print_migration_hint(cx);
            }
            cx.bot.config = Config::load(cx.game, &mut cx.bot.log, &config_key);
            buffs::load_profiles(cx);
            // The main view's log pages create the two logs when missing.
            gifts::ensure_log_files(cx);
            cx.bot.stats = Stats::new(cx);
            // `new DoThingsBot()`: a fresh machine, queue and job state.
            *machine = Machine::new();
            cx.bot.orphaned_machines.clear();
            cx.bot.own_trade_accepted = false;
            cx.bot.chat.on_login(cx.now);
            cx.bot.queue.clear();
            cx.bot.current_bundle = None;
            cx.bot.needs_equipment_check = true;
            cx.bot.has_trade_open = false;
            cx.bot.trade_partner_id = 0;
            cx.bot.is_running = false;
            cx.bot.last_dequeue = now;
            cx.bot.is_logged_in = true;
            if cx.bot.config.enabled() {
                start(machine, cx);
            }
            lost_items::on_login(cx);
        });
        self.shared.log.flush(game, true);
    }

    /// `PluginCore.CharacterFilter_Logoff`.
    pub fn logoff(&mut self, game: &mut dyn Game) {
        self.with(game, |machine, cx| {
            if cx.bot.is_running {
                stop(machine, cx);
            }
            cx.bot.is_logged_in = false;
            machine.stop();
            cx.debug("Logoff");
        });
        self.shared.log.flush(game, true);
    }

    /// `Current_RenderFrame` throttled to 50 ms: the bot's think.
    pub fn think(&mut self, game: &mut dyn Game) {
        if self.shared.is_logged_in {
            self.hear_own_accept(game);
        }
        self.with(game, think);
        self.shared.log.flush(game, false);
    }

    /// Decal raised `AcceptTrade` for the character's own acceptance too
    /// (ACE echoes it to the accepting player with their own id); the host
    /// reports only the partner's. The bot watches the trade's own-accepted
    /// flag (set by that echo) and raises the event when it comes on, on
    /// each think and before each trade event.
    pub fn hear_own_accept(&mut self, game: &mut dyn Game) {
        let accepted = game.trade().my_accepted;
        let rising = accepted && !self.shared.own_trade_accepted;
        self.shared.own_trade_accepted = accepted;
        if rising {
            let me = self.shared.me.id;
            self.with(game, |machine, cx| {
                on_event(machine, cx, &BotEvent::TradeAccepted { target: me });
            });
        }
    }

    /// An event from the game, to every listener in the original's
    /// subscription order: the log pages, the chat manager (and through it
    /// the dispatcher and the states' command listeners), the bot's trade
    /// tracking, then the state machine.
    pub fn on_event(&mut self, game: &mut dyn Game, event: &BotEvent) {
        if self.shared.is_logged_in && is_trade_event(event) {
            self.hear_own_accept(game);
        }
        self.with(game, |machine, cx| on_event(machine, cx, event));
        self.shared.log.flush(game, false);
    }

    /// Writes everything buffered (plugin disable).
    pub fn flush(&mut self, game: &mut dyn Game) {
        self.shared.log.flush(game, true);
    }
}

/// The hint for an operator moving from DoThingsBot: where to copy the old
/// data folder.
fn print_migration_hint(cx: &mut Ctx<'_>) {
    let Some(root) = cx.game.storage_describe() else {
        return;
    };
    cx.echo(&format!(
        "No DoThingsBot data found for this character. To move a DoThingsBot installation over, copy the contents of your old 'Documents\\Decal Plugins\\DoThingsBot' folder (and any edited 'Resources' files) into: {root}"
    ));
}

/// `Util.TruncateLogFiles`: `exceptions.txt` deleted when over 20 MiB.
fn truncate_log_files(cx: &mut Ctx<'_>, paths: &Paths) {
    let key = paths.exceptions();
    if let Some(bytes) = storage::read_bytes(cx.game, Root::Data, &key)
        && bytes.len() > util::MAX_LOG_SIZE
        && let Err(e) = cx.game.storage_delete(&key)
    {
        cx.exception("Util.TruncateLogFile", &e);
    }
}

/// `Util.PruneOldLogs`: `logs/<name>.<date>.txt` older than 14 days deleted.
fn prune_old_logs(cx: &mut Ctx<'_>, paths: &Paths) {
    let folder = paths.logs();
    let today = util::local_time_text(cx.now, cx.game.utc_offset_minutes(), "yyyy-MM-dd");
    let today_days = days_of(&today);
    for name in storage::files_in(cx.game, &folder, ".txt") {
        let Some(date) = log_file_date(&name) else {
            continue;
        };
        let (Some(day), Some(now)) = (days_of(date), today_days) else {
            continue;
        };
        // (DateTime.Now - logDate).TotalDays > 14, logDate at midnight.
        if now - day >= util::MAX_LOG_AGE_DAYS
            && let Err(e) = cx.game.storage_delete(&format!("{folder}{name}"))
        {
            cx.exception("Util.PruneLogDirectory", &e);
        }
    }
}

/// `^\w+\.(?<date>\d+\-\d+\-\d+)\.txt$`: the date of a log file's name.
fn log_file_date(name: &str) -> Option<&str> {
    let stem = name.strip_suffix(".txt")?;
    let (prefix, date) = stem.split_once('.')?;
    let word = !prefix.is_empty() && prefix.chars().all(|c| c.is_alphanumeric() || c == '_');
    let parts: Vec<&str> = date.split('-').collect();
    let digits = parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    (word && digits).then_some(date)
}

/// Days since an epoch of a `yyyy-MM-dd` date (for differences only).
fn days_of(date: &str) -> Option<i64> {
    let mut parts = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Days from civil (proleptic Gregorian).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe)
}

/// `DoThingsBot.CheckSettings`: tinker or craft bot needs the craft
/// success dialog.
fn check_settings(cx: &mut Ctx<'_>) -> bool {
    let v = &cx.bot.config.v;
    if (*v.tinkering.enabled.get() || *v.craft_bot.enabled.get())
        && cx.game.character_option(option::USE_CRAFT_SUCCESS_DIALOG) != Some(true)
    {
        cx.echo("Error: You must enable the UseCraftSuccessDialog setting!");
        return false;
    }
    true
}

/// `DoThingsBot.Start`.
pub fn start(machine: &mut Machine, cx: &mut Ctx<'_>) {
    if !check_settings(cx) {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.bot.enabled, false);
        return;
    }
    commands::load_queue(machine, cx);
    cx.bot.stats = Stats::new(cx);
    recipes::init(cx);
    cx.echo("DoThingsBot Started");
    let heading = f64::from(*cx.bot.config.v.bot.default_heading.get());
    cx.game.face_heading(heading);
    cx.bot.is_running = true;
    cx.bot.bot_started_at = cx.now;
    machine.start();
    let idle = BotIdleState::new(cx);
    machine.change_state(cx, Box::new(idle));
    if *cx.bot.config.v.announcements.enabled.get() {
        let message = cx.bot.config.v.announcements.startup_message.get().clone();
        if !message.is_empty() {
            cx.bot.chat.add_spam_to_chat_box(&message);
        }
    }
    cx.bot.chat.reset_announcement_timer(cx.now);
}

/// `DoThingsBot.Stop`: the queue is forgotten but `queue.xml` is not
/// rewritten, so it comes back at the next start.
pub fn stop(machine: &mut Machine, cx: &mut Ctx<'_>) {
    if !cx.bot.is_running {
        return;
    }
    stats::save_global(cx);
    cx.echo("DoThingsBot stopped");
    machine.stop();
    cx.bot.queue.clear();
    cx.bot.is_running = false;
}

/// `DoThingsBot.Think`.
pub fn think(machine: &mut Machine, cx: &mut Ctx<'_>) {
    if !cx.bot.is_logged_in {
        return;
    }
    let enabled = cx.bot.config.enabled();
    if enabled && !cx.bot.is_running {
        start(machine, cx);
    } else if !enabled && cx.bot.is_running {
        stop(machine, cx);
    }
    if !cx.bot.is_running {
        return;
    }
    monster_detector::think(cx);
    if machine.is_in_state("BotIdleState") && cx.now - cx.bot.last_dequeue > 1000 {
        if cx.bot.queue.is_empty() {
            if has_paused_jobs(cx) {
                try_resume_paused_job(machine, cx);
            }
        } else if !has_paused_jobs(cx) || !try_resume_paused_job(machine, cx) {
            cx.bot.last_dequeue = cx.now;
            let head = cx.bot.queue[0].clone();
            let mut parts = head.command.split(' ');
            let command = parts.next().unwrap_or_default().to_owned();
            let rest: Vec<&str> = parts.collect();
            let arguments = (!rest.is_empty()).then(|| rest.join(" "));
            let e = ChatCommand {
                player_name: head.player_name.clone(),
                command,
                arguments: arguments.or_else(|| Some(String::new())),
                text: head.command.clone(),
            };
            commands::process_command(machine, cx, &e, true);
            if !cx.bot.queue.is_empty() {
                cx.bot.queue.remove(0);
            }
            commands::save_queue(cx);
        }
    }
    chat::think(cx);
    machine.think(cx);
    stats::think(cx);
    lost_items::think(cx);
}

/// `HasPausedJobs`: any `*.json` in `users/resumable/`.
fn has_paused_jobs(cx: &mut Ctx<'_>) -> bool {
    let folder = cx.paths().resumable();
    !storage::files_in(cx.game, &folder, ".json").is_empty()
}

/// `TryResumePausedJob` (§3.3). The original took the newest file first;
/// plugin storage gives no file times, so the files are taken in listing
/// order.
fn try_resume_paused_job(machine: &mut Machine, cx: &mut Ctx<'_>) -> bool {
    let folder = cx.paths().resumable();
    let files = storage::files_in(cx.game, &folder, ".json");
    for file in files {
        let player = file.replace(".json", "");
        let bundle = ItemBundle::for_player(cx, &player);
        if !bundle.did_load {
            cx.echo(&format!("Unable to resume job for: {player}. Skipping."));
            let _ = cx.game.storage_delete(&format!("{folder}{file}"));
            continue;
        }
        let job_type = bundle.job_type();
        if job_type == "craft"
            && *cx.bot.config.v.craft_bot.pause_session_for_other_jobs.get()
            && !cx.bot.queue.is_empty()
        {
            continue;
        }
        cx.echo(&format!(
            "Attempting to resume job type '{job_type}' for player {player}"
        ));
        let modes = match job_type.as_str() {
            "craft" => Some((CraftMode::Crafting, EquipMode::Craft)),
            "tinker" => Some((CraftMode::WeaponTinkering, EquipMode::Tinker)),
            "buff" => Some((CraftMode::Buff, EquipMode::Buff)),
            _ => None,
        };
        let mut bundle = bundle;
        match modes {
            Some((craft, equip)) => {
                bundle.set_craft_mode(craft);
                bundle.set_equip_mode(equip);
                let bundle = bundle.into_ref();
                cx.bot.current_bundle = Some(bundle.clone());
                let start = BotStartState::new(cx, bundle);
                machine.change_state(cx, Box::new(start));
                return true;
            }
            None => {
                cx.echo(&format!(
                    "I don't know how to resume job type '{job_type}' for player {player}"
                ));
                bundle.unpause(cx);
            }
        }
    }
    false
}

/// The listeners of one event, in the original's order.
pub fn on_event(machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
    match event {
        BotEvent::Chat { text, .. } => {
            // The Gifts page subscribed first (the main view), then the
            // chat manager.
            gifts::on_chat_line(cx, text);
            if cx.bot.config.enabled() {
                match chat::parse_inbound(text) {
                    Some(Inbound::Command(command)) => {
                        cx.debug(&chat::clean_message(text));
                        raise_command(machine, cx, &command);
                    }
                    Some(Inbound::WhereTo { player, arguments }) => {
                        commands::respond_to_where_to(cx, &player, &arguments);
                    }
                    None => {}
                }
            }
        }
        BotEvent::ServerConfirmation(c) => {
            cx.bot.pending_confirmation = Some(c.clone());
        }
        BotEvent::TradeOpened { trader, tradee } => {
            cx.bot.has_trade_open = true;
            cx.bot.trade_partner_id = if *tradee == cx.my_id() {
                *trader
            } else {
                *tradee
            };
        }
        BotEvent::TradeEnded { .. } => {
            cx.bot.has_trade_open = false;
            cx.bot.trade_partner_id = 0;
        }
        _ => {}
    }
    deliver_to_orphans(cx, event);
    machine.deliver(cx, event);
}

/// One of the secure trade's events.
fn is_trade_event(event: &BotEvent) -> bool {
    matches!(
        event,
        BotEvent::TradeOpened { .. }
            | BotEvent::TradeEnded { .. }
            | BotEvent::TradeItemAdded { .. }
            | BotEvent::TradeAccepted { .. }
            | BotEvent::TradeReset { .. }
            | BotEvent::TradeItemRemoved { .. }
            | BotEvent::TradeAcceptanceWithdrawn { .. }
            | BotEvent::TradeAcceptancesCleared
            | BotEvent::TradeItemRefused { .. }
            | BotEvent::TradeCompleted
    )
}

/// Hands an event to the orphaned child machines (see
/// [`Shared::orphaned_machines`]), oldest first.
fn deliver_to_orphans(cx: &mut Ctx<'_>, event: &BotEvent) {
    if cx.bot.orphaned_machines.is_empty() {
        return;
    }
    let mut orphans = std::mem::take(&mut cx.bot.orphaned_machines);
    for orphan in &mut orphans {
        orphan.deliver(cx, event);
    }
    orphans.append(&mut cx.bot.orphaned_machines);
    cx.bot.orphaned_machines = orphans;
}

/// `ChatManager.RaiseChatCommandEvent`: the Messages page, the dispatcher
/// (while the bot runs), then the states listening for commands.
pub fn raise_command(machine: &mut Machine, cx: &mut Ctx<'_>, command: &ChatCommand) {
    gifts::on_command(cx, command);
    if cx.bot.is_running && cx.bot.is_logged_in {
        commands::process_command(machine, cx, command, false);
    }
    let event = BotEvent::Command(command.clone());
    deliver_to_orphans(cx, &event);
    machine.deliver(cx, &event);
}
