//! DoThingsBot's `Util` class: the logs (echo, debug log, exceptions),
//! the gift and message logs, durations as text, .NET number text, item
//! names, item counts and the stacking helper; plus an insertion-ordered
//! map for the C# `Dictionary`s whose order the files keep.

use openac_plugin_compat::datetime::DateTime;
use openac_plugin_compat::number;

use crate::game::{DoubleKey, Game, GameObject, LongKey, ObjectClass, ObjectId, Root};
use crate::salvage;
use crate::storage::{self, Paths};

/// The plugin's name, as DoThingsBot's `Globals.PluginName` (the prefix of
/// every echo and the data folder's name).
pub const PLUGIN_NAME: &str = "DoThingsBot";

/// The chat colour of an echo (`AddChatText(text, 5)`).
pub const ECHO_COLOR: u32 = 5;

/// `exceptions.txt` is deleted at login when larger than this (20 MiB).
pub const MAX_LOG_SIZE: usize = 1024 * 1024 * 20;

/// Debug logs older than this many days are deleted at login.
pub const MAX_LOG_AGE_DAYS: i64 = 14;

/// At most this many exceptions are logged per plugin load (after the
/// 51st, nothing).
pub const MAX_LOG_EXCEPTION: u32 = 50;

/// How often buffered debug-log lines are written out, milliseconds.
const DEBUG_FLUSH_MS: i64 = 2000;

// ---------------------------------------------------------------------
// An insertion-ordered map (a C# Dictionary that is only ever added to).
// ---------------------------------------------------------------------

/// A map that keeps insertion order, as a C# `Dictionary` enumerates when
/// nothing is ever removed from it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OrderedMap<K, V> {
    entries: Vec<(K, V)>,
}

impl<K: PartialEq, V> OrderedMap<K, V> {
    /// An empty map.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// The value under `key`.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// The value under `key`, mutably.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.entries
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    /// Whether `key` is present.
    pub fn contains_key(&self, key: &K) -> bool {
        self.get(key).is_some()
    }

    /// `dict[key] = value`: replaces in place, or appends.
    pub fn insert(&mut self, key: K, value: V) {
        if let Some(v) = self.get_mut(&key) {
            *v = value;
        } else {
            self.entries.push((key, value));
        }
    }

    /// The entries in order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }

    /// The keys in order.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.iter().map(|(k, _)| k)
    }

    /// The number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<K: PartialEq> OrderedMap<K, i32> {
    /// DoThingsBot's `IncDictionaryKey`: adds `amount` (a missing key starts
    /// at 0), wrapping as C# `int` arithmetic does.
    pub fn inc(&mut self, key: K, amount: i32) {
        if let Some(v) = self.get_mut(&key) {
            *v = v.wrapping_add(amount);
        } else {
            self.entries.push((key, amount));
        }
    }

    /// The sum of the values (C# `int` arithmetic).
    #[must_use]
    pub fn total(&self) -> i32 {
        self.entries
            .iter()
            .fold(0i32, |sum, (_, v)| sum.wrapping_add(*v))
    }
}

// ---------------------------------------------------------------------
// .NET text of numbers and times.
// ---------------------------------------------------------------------

thread_local! {
    /// The machine culture's decimal separator is a comma (as `config.xml`
    /// shows it, [`crate::settings_file::SettingsFile`]).
    static DECIMAL_COMMA: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Sets the culture's decimal separator: a comma, or a point.
pub fn set_decimal_comma(comma: bool) {
    DECIMAL_COMMA.with(|c| c.set(comma));
}

/// The culture's decimal separator is a comma.
#[must_use]
pub fn decimal_comma() -> bool {
    DECIMAL_COMMA.with(std::cell::Cell::get)
}

/// Number text written invariantly (`.` decimal point), as the culture
/// writes it.
#[must_use]
pub fn in_culture(text: String) -> String {
    if decimal_comma() {
        text.replace('.', ",")
    } else {
        text
    }
}

/// `double.TryParse(text)` in the culture: float style with thousands
/// separators; with a decimal comma, `.` is the thousands separator.
#[must_use]
pub fn parse_double_in_culture(text: &str) -> Option<f64> {
    let invariant: String = if decimal_comma() {
        text.chars()
            .map(|c| match c {
                '.' => ',',
                ',' => '.',
                c => c,
            })
            .collect()
    } else {
        text.to_owned()
    };
    number::parse_f64(
        &invariant,
        number::NumberStyles::FLOAT.union(number::NumberStyles::ALLOW_THOUSANDS),
    )
}

/// .NET Framework `double.ToString()` (`"G"`, fifteen significant digits),
/// as `string.Format("{0}", d)` prints a double, in the culture
/// ([`decimal_comma`]).
#[must_use]
pub fn double_g(value: f64) -> String {
    in_culture(double_g_invariant(value))
}

/// `double.ToString(CultureInfo.InvariantCulture)`.
#[must_use]
pub fn double_g_invariant(value: f64) -> String {
    let value = if value == 0.0 { 0.0 } else { value };
    number::format_f64(value, "G15").unwrap_or_else(|_| number::to_string_f64(value))
}

/// .NET Framework `double.ToString("R")` (what `TypeConverter` writes into
/// `config.xml` and Newtonsoft writes into JSON); invariant culture.
#[must_use]
pub fn double_r(value: f64) -> String {
    number::framework::round_trip_f64(value)
}

/// `Math.Round(value)` (half to even).
#[must_use]
pub fn round_half_even(value: f64) -> f64 {
    number::round(value)
}

/// `Math.Round(value, digits)` (half to even).
#[must_use]
pub fn round_digits(value: f64, digits: u32) -> f64 {
    number::round_digits(value, digits, number::MidpointRounding::ToEven)
}

/// `Util.GetFriendlyTimeDifference(span, skipSeconds)` for a span in
/// milliseconds (a `TimeSpan`'s components, truncated toward zero).
#[must_use]
pub fn friendly_time_ms(span_ms: i64, skip_seconds: bool) -> String {
    let total_seconds = span_ms / 1000;
    let days = total_seconds / 86_400;
    let hours = (total_seconds / 3600) % 24;
    let minutes = (total_seconds / 60) % 60;
    let seconds = total_seconds % 60;
    let mut output = String::new();
    if days > 0 {
        output.push_str(&format!("{days}d "));
    }
    if days > 0 || hours > 0 {
        output.push_str(&format!("{hours}h "));
    }
    if days > 0 || hours > 0 || minutes > 0 {
        output.push_str(&format!("{minutes}m "));
    }
    if days == 0 && (hours > 0 || minutes > 0 || seconds > 0) && !skip_seconds {
        output.push_str(&format!("{seconds}s "));
    }
    if output.is_empty() && skip_seconds && seconds > 0 {
        output = format!("{seconds}s");
    }
    if output.is_empty() {
        output = if skip_seconds { "0m" } else { "0s" }.to_owned();
    }
    output.trim().to_owned()
}

/// `Util.GetFriendlyTimeDifference(ulong seconds, skipSeconds)`.
#[must_use]
pub fn friendly_time_secs(seconds: u64, skip_seconds: bool) -> String {
    friendly_time_ms(
        i64::try_from(seconds)
            .unwrap_or(i64::MAX / 1000)
            .saturating_mul(1000),
        skip_seconds,
    )
}

/// `DateTime.Now.ToString(format)` (invariant separators: `/` and `:`).
#[must_use]
pub fn local_time_text(now_ms: i64, offset_minutes: i32, format: &str) -> String {
    DateTime::local_from_unix_millis(now_ms, offset_minutes)
        .format(format)
        .unwrap_or_default()
}

// ---------------------------------------------------------------------
// The logs.
// ---------------------------------------------------------------------

/// The echo, the debug log and the exception log (`Util.WriteToChat`,
/// `WriteToDebugLog`, `LogException`).
#[derive(Debug, Default)]
pub struct Log {
    /// The character folder's key prefix (`<Server>/<Character>/`), none
    /// before login: lines are then dropped.
    paths: Option<Paths>,
    /// Lines not yet written: (file key, line with its line break).
    pending: Vec<(String, String)>,
    /// The day file last written and its content, so a flush need not read
    /// it again.
    cache: Option<(String, Vec<u8>)>,
    last_flush: i64,
    exception_count: u32,
}

impl Log {
    /// A log with no character yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets (or clears) the character folder.
    pub fn set_paths(&mut self, paths: Option<Paths>) {
        self.paths = paths;
        self.cache = None;
    }

    /// The character folder, when logged in.
    #[must_use]
    pub fn paths(&self) -> Option<&Paths> {
        self.paths.as_ref()
    }

    /// `Util.WriteToChat(message)`: `[DoThingsBot] {message}` in the chat
    /// window (colour 5), and the message in the debug log.
    pub fn echo(&mut self, game: &mut dyn Game, message: &str) {
        game.echo(&format!("[{PLUGIN_NAME}] {message}"), ECHO_COLOR);
        self.debug(game, message);
    }

    /// `Util.WriteToChat(message, true)`: no prefix.
    pub fn echo_raw(&mut self, game: &mut dyn Game, message: &str) {
        game.echo(message, ECHO_COLOR);
        self.debug(game, message);
    }

    /// `Util.WriteToDebugLog(message)`: appended to
    /// `logs/debug.<yyyy-MM-dd>.txt` as `{yy/MM/dd H:mm:ss} {message}`.
    pub fn debug(&mut self, game: &mut dyn Game, message: &str) {
        let Some(paths) = &self.paths else {
            return;
        };
        let now = game.now_ms();
        let offset = game.utc_offset_minutes();
        let day = local_time_text(now, offset, "yyyy-MM-dd");
        let key = paths.debug_log(&day);
        let line = format!(
            "{} {}\r\n",
            local_time_text(now, offset, "yy/MM/dd H:mm:ss"),
            message
        );
        self.pending.push((key, line));
    }

    /// `Util.WriteToLogFile(logName, message)`, without a timestamp.
    pub fn write_log_file(&mut self, game: &mut dyn Game, log_name: &str, message: &str) {
        let Some(paths) = &self.paths else {
            return;
        };
        let day = local_time_text(game.now_ms(), game.utc_offset_minutes(), "yyyy-MM-dd");
        let key = format!("{}logs/{log_name}.{day}.txt", paths.character());
        self.pending.push((key, format!("{message}\r\n")));
    }

    /// Writes buffered lines when [`DEBUG_FLUSH_MS`] has passed (or `force`).
    pub fn flush(&mut self, game: &mut dyn Game, force: bool) {
        if self.pending.is_empty() {
            return;
        }
        let now = game.now_ms();
        if !force && now - self.last_flush < DEBUG_FLUSH_MS {
            return;
        }
        self.last_flush = now;
        let pending = std::mem::take(&mut self.pending);
        let mut index = 0;
        while index < pending.len() {
            let key = pending[index].0.clone();
            let mut content = match self.cache.take() {
                Some((k, c)) if k == key => c,
                _ => storage::read_bytes(game, Root::Data, &key).unwrap_or_default(),
            };
            while index < pending.len() && pending[index].0 == key {
                content.extend_from_slice(pending[index].1.as_bytes());
                index += 1;
            }
            // A log that cannot be written is dropped, as File.AppendAllText's
            // failure was swallowed by the caller's handler.
            let _ = game.storage_write(&key, &content);
            self.cache = Some((key, content));
        }
    }

    /// `Util.LogException`: a block in `exceptions.txt` and the error in
    /// chat, at most [`MAX_LOG_EXCEPTION`] + 1 times per plugin load.
    /// `source` and `stack` stand in for .NET's `Source` and `StackTrace`.
    pub fn exception(&mut self, game: &mut dyn Game, message: &str, source: &str, stack: &str) {
        if self.exception_count > MAX_LOG_EXCEPTION {
            return;
        }
        self.exception_count += 1;
        let Some(paths) = self.paths.clone() else {
            return;
        };
        let rule = "=".repeat(76);
        let now = local_time_text(
            game.now_ms(),
            game.utc_offset_minutes(),
            "M/d/yyyy h:mm:ss tt",
        );
        let block = format!(
            "{rule}\r\n{now}\r\nError: {message}\r\nSource: {source}\r\nStack: {stack}\r\n{rule}\r\n\r\n"
        );
        let key = paths.exceptions();
        let mut content = storage::read_bytes(game, Root::Data, &key).unwrap_or_default();
        content.extend_from_slice(block.as_bytes());
        if game.storage_write(&key, &content).is_err() {
            return;
        }
        self.echo(game, &format!("Error: {message}"));
        self.echo(game, &format!("Source: {source}"));
        self.echo(game, &format!("Stack: {stack}"));
    }

    /// An error from a host call, logged as an exception (the C# caught the
    /// equivalent .NET exception and logged it).
    pub fn error(&mut self, game: &mut dyn Game, what: &str, error: &str) {
        self.exception(game, error, PLUGIN_NAME, what);
    }
}

/// `Util.WriteGiftToLog`: `{yy/MM/dd H:mm}|{player}|{item}` appended to
/// `gifts.txt`.
pub fn write_gift_to_log(game: &mut dyn Game, log: &mut Log, player: &str, item: &str) {
    append_line(game, log, false, player, item);
}

/// `Util.WriteMessageToLog`: `{yy/MM/dd H:mm}|{player}|{message}` appended
/// to `messages.txt`.
pub fn write_message_to_log(game: &mut dyn Game, log: &mut Log, player: &str, message: &str) {
    append_line(game, log, true, player, message);
}

fn append_line(game: &mut dyn Game, log: &mut Log, messages: bool, player: &str, text: &str) {
    let Some(paths) = log.paths().cloned() else {
        return;
    };
    let key = if messages {
        paths.messages()
    } else {
        paths.gifts()
    };
    let line = format!(
        "{}|{player}|{text}\r\n",
        local_time_text(game.now_ms(), game.utc_offset_minutes(), "yy/MM/dd H:mm")
    );
    let mut content = storage::read_bytes(game, Root::Data, &key).unwrap_or_default();
    content.extend_from_slice(line.as_bytes());
    if let Err(e) = game.storage_write(&key, &content) {
        log.error(game, "File.AppendAllText", &e);
    }
}

// ---------------------------------------------------------------------
// Items.
// ---------------------------------------------------------------------

/// `Util.IsRare`: the rare backdrop under its icon.
#[must_use]
pub fn is_rare(object: Option<&GameObject>) -> bool {
    object.is_some_and(|o| o.long(LongKey::IconUnderlay, 0) == 23308)
}

/// `Util.IsCombatPet`.
#[must_use]
pub fn is_combat_pet(object: Option<&GameObject>) -> bool {
    object.is_some_and(|o| {
        o.object_class == ObjectClass::Monster
            && o.long(LongKey::Behavior, 0) & crate::game::BEHAVIOR_COMBAT_PET > 0
    })
}

/// `Util.GetItemCount`: the stack sizes of every inventory object named
/// exactly `name`.
pub fn get_item_count(game: &mut dyn Game, name: &str) -> i32 {
    game.inventory()
        .iter()
        .filter(|o| o.name == name)
        .fold(0i32, |n, o| n.wrapping_add(o.long(LongKey::StackCount, 1)))
}

/// `Util.HasItem`: an object named `name` in the main pack or one side
/// pack deep.
pub fn has_item(game: &mut dyn Game, me: ObjectId, name: &str) -> bool {
    let named: Vec<GameObject> = game
        .objects()
        .into_iter()
        .filter(|o| o.name == name)
        .collect();
    for item in named {
        if item.container == me {
            return true;
        }
        if game
            .object(item.container)
            .is_some_and(|c| c.container == me)
        {
            return true;
        }
    }
    false
}

/// `Util.GetInventoryItemByName`.
pub fn get_inventory_item_by_name(game: &mut dyn Game, name: &str) -> Option<GameObject> {
    game.inventory().into_iter().find(|o| o.name == name)
}

/// `Util.FindPlayerWorldObjectByName`: the first Player object so named.
pub fn find_player_by_name(game: &mut dyn Game, name: &str) -> Option<GameObject> {
    game.objects()
        .into_iter()
        .find(|o| o.name == name && o.object_class == ObjectClass::Player)
}

/// `Math.Round(wk * 100) / 100` printed as .NET prints a double.
fn workmanship_text(workmanship: f64) -> String {
    double_g(round_half_even(workmanship * 100.0) / 100.0)
}

/// `Util.GetGameItemDisplayName`: `{Material} {Name}` trimmed when it has
/// a material, else the name.
#[must_use]
pub fn display_name(object: &GameObject) -> String {
    if object.long(LongKey::Material, 0) > 0 {
        format!("{} {}", salvage::material_name(object), object.name)
            .trim_matches(' ')
            .to_owned()
    } else {
        object.name.clone()
    }
}

/// `Util.GetFullLootName`: `{display name}:{Value}`.
#[must_use]
pub fn full_loot_name(object: &GameObject) -> String {
    format!(
        "{}:{}",
        display_name(object),
        object.long(LongKey::Value, 0)
    )
}

/// `Util.GetItemName`.
#[must_use]
pub fn item_name(object: &GameObject) -> String {
    if object.object_class == ObjectClass::Salvage {
        format!(
            "{} {} [w{}]",
            salvage::material_name(object),
            object.name,
            workmanship_text(object.double(DoubleKey::SalvageWorkmanship, 0.0))
        )
    } else if object.long(LongKey::Material, 0) > 0 {
        format!(
            "{} {} [w{}]",
            salvage::material_name(object),
            object.name,
            object.long(LongKey::Workmanship, 0)
        )
    } else {
        object.name.clone()
    }
}

/// `Util.GetItemShortName`.
#[must_use]
pub fn item_short_name(object: Option<&GameObject>) -> String {
    match object {
        None => "Unknown".to_owned(),
        Some(o) if o.object_class == ObjectClass::Salvage => format!(
            "{}[w{}]",
            salvage::material_name(o),
            workmanship_text(o.double(DoubleKey::SalvageWorkmanship, 0.0))
        ),
        Some(o) => o.name.clone(),
    }
}

/// `Util.FriendlyDyeColor`.
#[must_use]
pub fn friendly_dye_color(color: &str) -> &'static str {
    match color.to_lowercase().as_str() {
        "argenory" => "white",
        "berimphur" => "yellow",
        "botched" => "botched",
        "colban" => "darkblue",
        "hennacin" => "red",
        "lapyan" => "blue",
        "minalim" => "green",
        "relanim" => "purple",
        "thananim" => "black",
        "verdalim" => "darkgreen",
        _ => "badcolor",
    }
}

/// `Util.GetObjectName`: `{material} {name}` or `{name}`, `<id>` when
/// unknown.
pub fn object_name(game: &mut dyn Game, id: ObjectId) -> String {
    match game.object(id) {
        None => format!("<{id}>"),
        Some(o) if o.long(LongKey::Material, 0) > 0 => {
            format!("{} {}", salvage::material_name(&o), o.name)
        }
        Some(o) => o.name,
    }
}

/// The state of `Util.TryStackItemTo` (its statics).
#[derive(Debug, Default)]
pub struct Stacker {
    try_count: i32,
    blacklisted: Vec<(ObjectId, i64)>,
    /// The item last moved.
    pub moving_object_id: ObjectId,
}

impl Stacker {
    /// `Util.TryStackItemTo(wo, stackThis, slot)`: moves `stack_this` onto
    /// `target` when both stack, share a name and `target` has room; true
    /// when a move was sent. After more than 10 tries the item is
    /// blacklisted and false returned.
    pub fn try_stack_item_to(
        &mut self,
        game: &mut dyn Game,
        log: &mut Log,
        target: &GameObject,
        stack_this: &GameObject,
        slot: i32,
    ) -> bool {
        let _ = slot;
        let target_count = target.long(LongKey::StackCount, 1);
        let target_max = target.long(LongKey::StackMax, 1);
        let this_count = stack_this.long(LongKey::StackCount, 1);
        if target_max <= 1 || stack_this.long(LongKey::StackMax, 1) <= 1 {
            return false;
        }
        if target.name == stack_this.name && target.id != stack_this.id && this_count < target_max {
            if self.try_count > 10 {
                self.try_count = 0;
                if !self.blacklisted.iter().any(|(id, _)| *id == stack_this.id) {
                    self.blacklisted.push((stack_this.id, game.now_ms()));
                }
                return false;
            }
            if target_count.wrapping_add(this_count) <= target_max {
                let line = format!(
                    "InventoryManager::AutoStack stack {}({}) on {}({})",
                    object_name(game, stack_this.id),
                    this_count,
                    object_name(game, target.id),
                    target_count
                );
                log.echo(game, &line);
                // Decal selected the stack and moved it onto the target's slot
                // with stacking on: a merge.
                game.merge_items(stack_this.id, target.id, 0);
            } else if target_max - target_count == 0 {
                return false;
            } else {
                let room = target_max - target_count;
                let line = format!(
                    "InventoryManager::AutoStack stack {}({}/{}) on {}({})",
                    object_name(game, stack_this.id),
                    room,
                    this_count,
                    object_name(game, target.id),
                    target_count
                );
                log.echo(game, &line);
                game.merge_items(stack_this.id, target.id, u32::try_from(room).unwrap_or(0));
            }
            self.try_count += 1;
            self.moving_object_id = stack_this.id;
            return true;
        }
        false
    }
}
