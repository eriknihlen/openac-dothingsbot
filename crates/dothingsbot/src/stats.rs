//! Session, global and per-player stats (`Stats/Stats.cs`,
//! `Stats/GlobalStats.cs`, §4.11.1–§4.11.3, §6.7).
//!
//! The per-player half of each call goes to the current job's bundle when
//! the player owns it, else to a bundle freshly loaded from disk that is
//! saved only by the portal and donation calls (the other updates to a
//! player who is not the current owner are lost, as in the original).

use openac_plugin_compat::json::{JsonValue, newtonsoft};

use crate::bot::Ctx;
use crate::bundle::{BundleRef, ItemBundle};
use crate::game::{LongKey, Root};
use crate::lenient_json;
use crate::player_data::{
    JSON_OPTIONS, PlayerData, counts_value, f64_value, i32_value, imbue_percentage, read_counts,
    read_f64, read_i32, read_string, read_u64, u64_value,
};
use crate::storage;
use crate::util::{self, OrderedMap, round_half_even};

/// `GlobalStats`'s fields, as its JSON contract names them.
const GLOBAL_FIELDS: &[&str] = &[
    "salvageBagsUsed",
    "nonImbuesFailed",
    "imbuesLandedBySalvageType",
    "imbuesFailedBySalvageType",
    "commandsIssued",
    "donations",
    "mostRecentDonation",
    "lowestSuccessfulTinkerChance",
    "lowestSuccessfulTinkerChanceDescription",
    "highestFailedTinkerChance",
    "highestFailedTinkerChanceDescription",
    "highestPlayerImbueLandedStreak",
    "highestPlayerImbueLandedStreakName",
    "highestPlayerImbueFailedStreak",
    "highestPlayerImbueFailedStreakName",
    "currentImbueLandedStreak",
    "highestImbueLandedStreak",
    "currentImbueFailedStreak",
    "highestImbueFailedStreak",
    "portalsSummoned",
    "selfBuffsCasted",
    "playerBuffsCasted",
    "buffProfilesCasted",
    "fizzles",
    "burnedComponents",
    "operatingCost",
    "operatingRevenue",
    "timeSpentBuffing",
    "timeSpentSelfBuffing",
    "uptime",
    "startingUptime",
];

/// `stats.json` (`GlobalStats`).
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct GlobalStats {
    pub salvage_bags_used: OrderedMap<String, i32>,
    pub non_imbues_failed: OrderedMap<String, i32>,
    pub imbues_landed_by_salvage_type: OrderedMap<String, i32>,
    pub imbues_failed_by_salvage_type: OrderedMap<String, i32>,
    pub commands_issued: OrderedMap<String, i32>,
    pub donations: OrderedMap<String, i32>,
    pub most_recent_donation: String,
    pub lowest_successful_tinker_chance: f64,
    pub lowest_successful_tinker_chance_description: String,
    pub highest_failed_tinker_chance: f64,
    pub highest_failed_tinker_chance_description: String,
    pub highest_player_imbue_landed_streak: i32,
    pub highest_player_imbue_landed_streak_name: String,
    pub highest_player_imbue_failed_streak: i32,
    pub highest_player_imbue_failed_streak_name: String,
    pub current_imbue_landed_streak: i32,
    pub highest_imbue_landed_streak: i32,
    pub current_imbue_failed_streak: i32,
    pub highest_imbue_failed_streak: i32,
    pub portals_summoned: OrderedMap<String, i32>,
    pub self_buffs_casted: i32,
    pub player_buffs_casted: i32,
    pub buff_profiles_casted: i32,
    pub fizzles: i32,
    pub burned_components: OrderedMap<String, i32>,
    pub operating_cost: u64,
    pub operating_revenue: u64,
    pub time_spent_buffing: u64,
    pub time_spent_self_buffing: u64,
    pub uptime: u64,
    pub starting_uptime: u64,
}

impl Default for GlobalStats {
    fn default() -> Self {
        Self {
            salvage_bags_used: OrderedMap::new(),
            non_imbues_failed: OrderedMap::new(),
            imbues_landed_by_salvage_type: OrderedMap::new(),
            imbues_failed_by_salvage_type: OrderedMap::new(),
            commands_issued: OrderedMap::new(),
            donations: OrderedMap::new(),
            most_recent_donation: String::new(),
            lowest_successful_tinker_chance: 100.0,
            lowest_successful_tinker_chance_description: String::new(),
            highest_failed_tinker_chance: 0.0,
            highest_failed_tinker_chance_description: String::new(),
            highest_player_imbue_landed_streak: 0,
            highest_player_imbue_landed_streak_name: String::new(),
            highest_player_imbue_failed_streak: 0,
            highest_player_imbue_failed_streak_name: String::new(),
            current_imbue_landed_streak: 0,
            highest_imbue_landed_streak: 0,
            current_imbue_failed_streak: 0,
            highest_imbue_failed_streak: 0,
            portals_summoned: OrderedMap::new(),
            self_buffs_casted: 0,
            player_buffs_casted: 0,
            buff_profiles_casted: 0,
            fizzles: 0,
            burned_components: OrderedMap::new(),
            operating_cost: 0,
            operating_revenue: 0,
            time_spent_buffing: 0,
            time_spent_self_buffing: 0,
            uptime: 0,
            starting_uptime: 0,
        }
    }
}

impl GlobalStats {
    /// `JsonConvert.SerializeObject(this, Formatting.Indented)`.
    #[must_use]
    pub fn to_json(&self) -> String {
        let doc = JsonValue::Object(vec![
            (
                "salvageBagsUsed".to_owned(),
                counts_value(&self.salvage_bags_used),
            ),
            (
                "nonImbuesFailed".to_owned(),
                counts_value(&self.non_imbues_failed),
            ),
            (
                "imbuesLandedBySalvageType".to_owned(),
                counts_value(&self.imbues_landed_by_salvage_type),
            ),
            (
                "imbuesFailedBySalvageType".to_owned(),
                counts_value(&self.imbues_failed_by_salvage_type),
            ),
            (
                "commandsIssued".to_owned(),
                counts_value(&self.commands_issued),
            ),
            ("donations".to_owned(), counts_value(&self.donations)),
            (
                "mostRecentDonation".to_owned(),
                JsonValue::String(self.most_recent_donation.clone()),
            ),
            (
                "lowestSuccessfulTinkerChance".to_owned(),
                f64_value(self.lowest_successful_tinker_chance),
            ),
            (
                "lowestSuccessfulTinkerChanceDescription".to_owned(),
                JsonValue::String(self.lowest_successful_tinker_chance_description.clone()),
            ),
            (
                "highestFailedTinkerChance".to_owned(),
                f64_value(self.highest_failed_tinker_chance),
            ),
            (
                "highestFailedTinkerChanceDescription".to_owned(),
                JsonValue::String(self.highest_failed_tinker_chance_description.clone()),
            ),
            (
                "highestPlayerImbueLandedStreak".to_owned(),
                i32_value(self.highest_player_imbue_landed_streak),
            ),
            (
                "highestPlayerImbueLandedStreakName".to_owned(),
                JsonValue::String(self.highest_player_imbue_landed_streak_name.clone()),
            ),
            (
                "highestPlayerImbueFailedStreak".to_owned(),
                i32_value(self.highest_player_imbue_failed_streak),
            ),
            (
                "highestPlayerImbueFailedStreakName".to_owned(),
                JsonValue::String(self.highest_player_imbue_failed_streak_name.clone()),
            ),
            (
                "currentImbueLandedStreak".to_owned(),
                i32_value(self.current_imbue_landed_streak),
            ),
            (
                "highestImbueLandedStreak".to_owned(),
                i32_value(self.highest_imbue_landed_streak),
            ),
            (
                "currentImbueFailedStreak".to_owned(),
                i32_value(self.current_imbue_failed_streak),
            ),
            (
                "highestImbueFailedStreak".to_owned(),
                i32_value(self.highest_imbue_failed_streak),
            ),
            (
                "portalsSummoned".to_owned(),
                counts_value(&self.portals_summoned),
            ),
            (
                "selfBuffsCasted".to_owned(),
                i32_value(self.self_buffs_casted),
            ),
            (
                "playerBuffsCasted".to_owned(),
                i32_value(self.player_buffs_casted),
            ),
            (
                "buffProfilesCasted".to_owned(),
                i32_value(self.buff_profiles_casted),
            ),
            ("fizzles".to_owned(), i32_value(self.fizzles)),
            (
                "burnedComponents".to_owned(),
                counts_value(&self.burned_components),
            ),
            ("operatingCost".to_owned(), u64_value(self.operating_cost)),
            (
                "operatingRevenue".to_owned(),
                u64_value(self.operating_revenue),
            ),
            (
                "timeSpentBuffing".to_owned(),
                u64_value(self.time_spent_buffing),
            ),
            (
                "timeSpentSelfBuffing".to_owned(),
                u64_value(self.time_spent_self_buffing),
            ),
            ("uptime".to_owned(), u64_value(self.uptime)),
            ("startingUptime".to_owned(), u64_value(self.starting_uptime)),
        ]);
        newtonsoft::to_string(&doc, &JSON_OPTIONS)
    }

    /// `JsonConvert.DeserializeObject<GlobalStats>(json)` with Newtonsoft's
    /// leniency ([`lenient_json`]); members bound by name, exactly, then
    /// ignoring case.
    ///
    /// # Errors
    /// Not JSON, not an object (a `null` or empty document, from which the
    /// original got no stats at all), or a member of the wrong type.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let JsonValue::Object(members) = lenient_json::parse(text)? else {
            return Err("Unexpected JSON token when reading GlobalStats.".to_owned());
        };
        let mut s = Self::default();
        for (name, v) in &members {
            let Some(field) = lenient_json::member_name(name, GLOBAL_FIELDS) else {
                continue;
            };
            match field {
                "salvageBagsUsed" => read_counts(v, &mut s.salvage_bags_used)?,
                "nonImbuesFailed" => read_counts(v, &mut s.non_imbues_failed)?,
                "imbuesLandedBySalvageType" => {
                    read_counts(v, &mut s.imbues_landed_by_salvage_type)?
                }
                "imbuesFailedBySalvageType" => {
                    read_counts(v, &mut s.imbues_failed_by_salvage_type)?
                }
                "commandsIssued" => read_counts(v, &mut s.commands_issued)?,
                "donations" => read_counts(v, &mut s.donations)?,
                "mostRecentDonation" => s.most_recent_donation = read_string(v)?,
                "lowestSuccessfulTinkerChance" => s.lowest_successful_tinker_chance = read_f64(v)?,
                "lowestSuccessfulTinkerChanceDescription" => {
                    s.lowest_successful_tinker_chance_description = read_string(v)?;
                }
                "highestFailedTinkerChance" => s.highest_failed_tinker_chance = read_f64(v)?,
                "highestFailedTinkerChanceDescription" => {
                    s.highest_failed_tinker_chance_description = read_string(v)?;
                }
                "highestPlayerImbueLandedStreak" => {
                    s.highest_player_imbue_landed_streak = read_i32(v)?
                }
                "highestPlayerImbueLandedStreakName" => {
                    s.highest_player_imbue_landed_streak_name = read_string(v)?;
                }
                "highestPlayerImbueFailedStreak" => {
                    s.highest_player_imbue_failed_streak = read_i32(v)?
                }
                "highestPlayerImbueFailedStreakName" => {
                    s.highest_player_imbue_failed_streak_name = read_string(v)?;
                }
                "currentImbueLandedStreak" => s.current_imbue_landed_streak = read_i32(v)?,
                "highestImbueLandedStreak" => s.highest_imbue_landed_streak = read_i32(v)?,
                "currentImbueFailedStreak" => s.current_imbue_failed_streak = read_i32(v)?,
                "highestImbueFailedStreak" => s.highest_imbue_failed_streak = read_i32(v)?,
                "portalsSummoned" => read_counts(v, &mut s.portals_summoned)?,
                "selfBuffsCasted" => s.self_buffs_casted = read_i32(v)?,
                "playerBuffsCasted" => s.player_buffs_casted = read_i32(v)?,
                "buffProfilesCasted" => s.buff_profiles_casted = read_i32(v)?,
                "fizzles" => s.fizzles = read_i32(v)?,
                "burnedComponents" => read_counts(v, &mut s.burned_components)?,
                "operatingCost" => s.operating_cost = read_u64(v)?,
                "operatingRevenue" => s.operating_revenue = read_u64(v)?,
                "timeSpentBuffing" => s.time_spent_buffing = read_u64(v)?,
                "timeSpentSelfBuffing" => s.time_spent_self_buffing = read_u64(v)?,
                "uptime" => s.uptime = read_u64(v)?,
                "startingUptime" => s.starting_uptime = read_u64(v)?,
                _ => {}
            }
        }
        Ok(s)
    }

    /// `GetOverallImbuePercentage`.
    #[must_use]
    pub fn overall_imbue_percentage(&self) -> f64 {
        imbue_percentage(
            self.imbues_landed_by_salvage_type.total(),
            self.imbues_failed_by_salvage_type.total(),
        )
    }

    /// `GetTotalImbueAttempts`.
    #[must_use]
    pub fn total_imbue_attempts(&self) -> i32 {
        self.imbues_failed_by_salvage_type
            .total()
            .wrapping_add(self.imbues_landed_by_salvage_type.total())
    }
}

/// The session stats (`Stats`), and the global stats it carries.
#[derive(Debug, Clone, Default)]
#[allow(missing_docs)]
pub struct Stats {
    pub player_salvage_bags_used: OrderedMap<String, OrderedMap<String, i32>>,
    pub player_imbues_landed: OrderedMap<String, OrderedMap<String, i32>>,
    pub player_imbues_failed: OrderedMap<String, OrderedMap<String, i32>>,
    pub player_non_imbues_failed: OrderedMap<String, OrderedMap<String, i32>>,
    pub player_portals_summoned: OrderedMap<String, OrderedMap<String, i32>>,
    pub lowest_successful_tinker_chance: f64,
    pub lowest_successful_tinker_chance_description: String,
    pub highest_failed_tinker_chance: f64,
    pub highest_failed_tinker_chance_description: String,
    pub highest_player_imbue_landed_streak: i32,
    pub highest_player_imbue_landed_streak_name: String,
    pub highest_player_imbue_failed_streak: i32,
    pub highest_player_imbue_failed_streak_name: String,
    pub current_imbue_landed_streak: i32,
    pub highest_imbue_landed_streak: i32,
    pub current_imbue_failed_streak: i32,
    pub highest_imbue_failed_streak: i32,
    pub player_profiles_casted: OrderedMap<String, i32>,
    pub player_buffs_casted: OrderedMap<String, i32>,
    pub player_time_spent_buffing: OrderedMap<String, i32>,
    pub player_fizzles: OrderedMap<String, i32>,
    pub fizzles: i32,
    pub player_burned_components: OrderedMap<String, OrderedMap<String, i32>>,
    pub player_donations: OrderedMap<String, OrderedMap<String, i32>>,
    pub player_commands_issued: OrderedMap<String, OrderedMap<String, i32>>,
    pub burned_components: OrderedMap<String, i32>,
    pub operating_cost: u64,
    pub operating_revenue: u64,
    pub most_recent_donation: String,
    pub self_buffs_casted: i32,
    pub time_spent_self_buffing: u64,
    /// The global stats (`stats.json`).
    pub global: GlobalStats,
    /// When the global stats were last saved (UTC ms).
    pub last_global_stats_save: i64,
    last_thought: i64,
}

impl Stats {
    /// `new Stats()`: the global stats loaded, `startingUptime = uptime`.
    pub fn new(cx: &mut Ctx<'_>) -> Self {
        let mut global = load_global(cx);
        global.starting_uptime = global.uptime;
        Self {
            lowest_successful_tinker_chance: 100.0,
            global,
            last_global_stats_save: cx.now,
            last_thought: cx.now,
            ..Self::default()
        }
    }

    /// `GetTotalCommandsIssued` (this session).
    #[must_use]
    pub fn total_commands_issued(&self) -> i32 {
        self.player_commands_issued
            .iter()
            .fold(0i32, |n, (_, m)| n.wrapping_add(m.total()))
    }

    /// `GetTotalBurnedComponents` (this session).
    #[must_use]
    pub fn total_burned_components(&self) -> i32 {
        self.burned_components.total()
    }
}

fn nested_inc(
    map: &mut OrderedMap<String, OrderedMap<String, i32>>,
    player: &str,
    key: &str,
    amount: i32,
) {
    if !map.contains_key(&player.to_owned()) {
        map.insert(player.to_owned(), OrderedMap::new());
    }
    if let Some(m) = map.get_mut(&player.to_owned()) {
        m.inc(key.to_owned(), amount);
    }
}

/// `GlobalStats.Load`: a file that does not parse logs and starts fresh.
pub fn load_global(cx: &mut Ctx<'_>) -> GlobalStats {
    let key = cx.paths().stats();
    match storage::read_text(cx.game, Root::Data, &key) {
        Ok(Some(text)) => match GlobalStats::from_json(&text) {
            Ok(s) => s,
            Err(e) => {
                cx.exception("GlobalStats.Load", &e);
                GlobalStats::default()
            }
        },
        Ok(None) => GlobalStats::default(),
        Err(e) => {
            cx.exception("GlobalStats.Load", &e);
            GlobalStats::default()
        }
    }
}

/// `GlobalStats.Save`: through `stats.json.new`.
pub fn save_global(cx: &mut Ctx<'_>) {
    let key = cx.paths().stats();
    let json = cx.bot.stats.global.to_json();
    match storage::save_via_new(cx.game, &key, json.as_bytes()) {
        Ok(()) => cx.bot.stats.last_global_stats_save = cx.now,
        Err(e) => cx.exception("GlobalStats.Save", &e),
    }
}

/// `Stats.GetItemBundle(player)`: the current job's bundle when the player
/// owns it, else a bundle freshly loaded from disk.
pub fn item_bundle(cx: &mut Ctx<'_>, player: &str) -> BundleRef {
    if let Some(current) = cx.bot.current_bundle.clone() {
        // A borrow held across a stats call is a bug in the caller: it would
        // silently fall back to a stale copy from disk below.
        debug_assert!(
            current.try_borrow().is_ok(),
            "the current job's bundle is borrowed during a stats call"
        );
        if current.try_borrow().is_ok_and(|b| b.owner() == player) {
            return current;
        }
    }
    ItemBundle::for_player(cx, player).into_ref()
}

/// Changes the player's data in their bundle; `save` writes it after.
fn with_player(cx: &mut Ctx<'_>, player: &str, save: bool, change: impl FnOnce(&mut PlayerData)) {
    let bundle = item_bundle(cx, player);
    let Ok(mut b) = bundle.try_borrow_mut() else {
        cx.exception("Stats.GetItemBundle", "The job's bundle is in use.");
        return;
    };
    if let Some(d) = b.player_data.as_mut() {
        change(d);
    }
    if save {
        b.save_player_data(cx);
    }
}

/// `AddPlayerCommandIssued`.
pub fn add_player_command_issued(cx: &mut Ctx<'_>, player: &str, command: &str) {
    nested_inc(&mut cx.bot.stats.player_commands_issued, player, command, 1);
    with_player(cx, player, false, |d| {
        d.commands_issued.inc(command.to_owned(), 1)
    });
    cx.bot
        .stats
        .global
        .commands_issued
        .inc(command.to_owned(), 1);
}

/// `AddPlayerPortalSummoned`.
pub fn add_player_portal_summoned(cx: &mut Ctx<'_>, player: &str, portal: &str) {
    nested_inc(&mut cx.bot.stats.player_portals_summoned, player, portal, 1);
    with_player(cx, player, true, |d| {
        d.portals_summoned.inc(portal.to_owned(), 1)
    });
    cx.bot
        .stats
        .global
        .portals_summoned
        .inc(portal.to_owned(), 1);
}

/// `AddPlayerFizzle`.
pub fn add_player_fizzle(cx: &mut Ctx<'_>, player: &str) {
    cx.bot.stats.player_fizzles.inc(player.to_owned(), 1);
    with_player(cx, player, false, |d| d.fizzles = d.fizzles.wrapping_add(1));
    add_fizzle(cx);
}

/// `AddFizzle` (a self-buff fizzle).
pub fn add_fizzle(cx: &mut Ctx<'_>) {
    let s = &mut cx.bot.stats;
    s.fizzles = s.fizzles.wrapping_add(1);
    s.global.fizzles = s.global.fizzles.wrapping_add(1);
}

/// `AddPlayerSalvageBagApplied`.
pub fn add_player_salvage_bag_applied(cx: &mut Ctx<'_>, player: &str, salvage: &str, amount: i32) {
    nested_inc(
        &mut cx.bot.stats.player_salvage_bags_used,
        player,
        salvage,
        amount,
    );
    with_player(cx, player, false, |d| {
        d.salvage_bags_used.inc(salvage.to_owned(), amount)
    });
    cx.bot
        .stats
        .global
        .salvage_bags_used
        .inc(salvage.to_owned(), amount);
}

/// `AddPlayerImbuesLanded`.
pub fn add_player_imbues_landed(cx: &mut Ctx<'_>, player: &str, salvage: &str, amount: i32) {
    nested_inc(
        &mut cx.bot.stats.player_imbues_landed,
        player,
        salvage,
        amount,
    );
    let mut player_streak = 0;
    with_player(cx, player, false, |d| {
        d.imbues_landed_by_salvage_type
            .inc(salvage.to_owned(), amount);
        d.current_imbue_landed_streak = d.current_imbue_landed_streak.wrapping_add(1);
        d.current_imbue_failed_streak = 0;
        if d.current_imbue_landed_streak > d.highest_imbue_landed_streak {
            d.highest_imbue_landed_streak = d.current_imbue_landed_streak;
        }
        player_streak = d.current_imbue_landed_streak;
    });
    let s = &mut cx.bot.stats;
    s.global
        .imbues_landed_by_salvage_type
        .inc(salvage.to_owned(), amount);
    s.current_imbue_landed_streak = s.current_imbue_landed_streak.wrapping_add(1);
    s.current_imbue_failed_streak = 0;
    s.global.current_imbue_landed_streak = s.global.current_imbue_landed_streak.wrapping_add(1);
    s.global.current_imbue_failed_streak = 0;
    if s.current_imbue_landed_streak > s.highest_imbue_landed_streak {
        s.highest_imbue_landed_streak = s.current_imbue_landed_streak;
    }
    if s.global.current_imbue_landed_streak > s.global.highest_imbue_landed_streak {
        s.global.highest_imbue_landed_streak = s.global.current_imbue_landed_streak;
    }
    if player_streak >= s.highest_player_imbue_landed_streak {
        s.highest_player_imbue_landed_streak = player_streak;
        player.clone_into(&mut s.highest_player_imbue_landed_streak_name);
    }
    if player_streak >= s.global.highest_player_imbue_landed_streak {
        s.global.highest_player_imbue_landed_streak = player_streak;
        player.clone_into(&mut s.global.highest_player_imbue_landed_streak_name);
    }
}

/// `AddPlayerImbuesFailed` (the player's highest failed streak is not
/// updated, as in the original).
pub fn add_player_imbues_failed(cx: &mut Ctx<'_>, player: &str, salvage: &str, amount: i32) {
    nested_inc(
        &mut cx.bot.stats.player_imbues_failed,
        player,
        salvage,
        amount,
    );
    let mut player_streak = 0;
    with_player(cx, player, false, |d| {
        d.imbues_failed_by_salvage_type
            .inc(salvage.to_owned(), amount);
        d.current_imbue_failed_streak = d.current_imbue_failed_streak.wrapping_add(1);
        d.current_imbue_landed_streak = 0;
        player_streak = d.current_imbue_failed_streak;
    });
    let s = &mut cx.bot.stats;
    s.global
        .imbues_failed_by_salvage_type
        .inc(salvage.to_owned(), amount);
    s.current_imbue_failed_streak = s.current_imbue_failed_streak.wrapping_add(1);
    s.current_imbue_landed_streak = 0;
    s.global.current_imbue_failed_streak = s.global.current_imbue_failed_streak.wrapping_add(1);
    s.global.current_imbue_landed_streak = 0;
    if s.current_imbue_failed_streak > s.highest_imbue_failed_streak {
        s.highest_imbue_failed_streak = s.current_imbue_failed_streak;
    }
    if s.global.current_imbue_failed_streak > s.global.highest_imbue_failed_streak {
        s.global.highest_imbue_failed_streak = s.global.current_imbue_failed_streak;
    }
    if player_streak >= s.highest_player_imbue_failed_streak {
        s.highest_player_imbue_failed_streak = player_streak;
        player.clone_into(&mut s.highest_player_imbue_failed_streak_name);
    }
    if player_streak >= s.global.highest_player_imbue_failed_streak {
        s.global.highest_player_imbue_failed_streak = player_streak;
        player.clone_into(&mut s.global.highest_player_imbue_failed_streak_name);
    }
}

/// `RecordTinkerSuccess`.
pub fn record_tinker_success(
    cx: &mut Ctx<'_>,
    player: &str,
    salvage: &str,
    chance: f64,
    item: &str,
) {
    let description = format!("{salvage} on {item}");
    with_player(cx, player, false, |d| {
        if chance <= d.lowest_successful_tinker_chance {
            d.lowest_successful_tinker_chance = chance;
            d.lowest_successful_tinker_chance_description
                .clone_from(&description);
        }
    });
    let g = &mut cx.bot.stats.global;
    if chance <= g.lowest_successful_tinker_chance {
        g.lowest_successful_tinker_chance = chance;
        g.lowest_successful_tinker_chance_description = format!("{description} for {player}");
    }
}

/// `RecordTinkerFailure`.
pub fn record_tinker_failure(
    cx: &mut Ctx<'_>,
    player: &str,
    salvage: &str,
    chance: f64,
    item: &str,
) {
    let description = format!("{salvage} on {item}");
    nested_inc(
        &mut cx.bot.stats.player_non_imbues_failed,
        player,
        salvage,
        1,
    );
    cx.bot
        .stats
        .global
        .non_imbues_failed
        .inc(salvage.to_owned(), 1);
    with_player(cx, player, false, |d| {
        if chance >= d.highest_failed_tinker_chance {
            d.highest_failed_tinker_chance = chance;
            d.highest_failed_tinker_chance_description
                .clone_from(&description);
        }
    });
    let g = &mut cx.bot.stats.global;
    if chance >= g.highest_failed_tinker_chance {
        g.highest_failed_tinker_chance = chance;
        g.highest_failed_tinker_chance_description = format!("{description} for {player}");
    }
}

/// `AddPlayerTimeSpentBuffing`.
pub fn add_player_time_spent_buffing(cx: &mut Ctx<'_>, player: &str, seconds: i32) {
    cx.bot
        .stats
        .player_time_spent_buffing
        .inc(player.to_owned(), seconds);
    let add = u64::try_from(i64::from(seconds)).unwrap_or(0);
    with_player(cx, player, false, |d| {
        d.total_time_spent_buffing = d.total_time_spent_buffing.wrapping_add(add);
    });
    cx.bot.stats.global.time_spent_buffing =
        cx.bot.stats.global.time_spent_buffing.wrapping_add(add);
}

/// `AddTimeSpentSelfBuffing`.
pub fn add_time_spent_self_buffing(cx: &mut Ctx<'_>, seconds: i32) {
    let add = u64::try_from(i64::from(seconds)).unwrap_or(0);
    let s = &mut cx.bot.stats;
    s.time_spent_self_buffing = s.time_spent_self_buffing.wrapping_add(add);
    s.global.time_spent_self_buffing = s.global.time_spent_self_buffing.wrapping_add(add);
}

/// `GetComponentCost`: the first inventory object's
/// `round(Value / StackCount)` times the vendor sell rate, truncated.
pub fn component_cost(cx: &mut Ctx<'_>, item: &str) -> u64 {
    let rate = *cx.bot.config.v.bot.recomp_vendor_sell_rate.get();
    let Some(o) = cx.game.inventory().into_iter().find(|o| o.name == item) else {
        return 0;
    };
    let unit = round_half_even(
        f64::from(o.long(LongKey::Value, 1)) / f64::from(o.long(LongKey::StackCount, 1)),
    );
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let value = unit as u64;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let cost = (value as f64 * rate) as u64;
    cost
}

/// `AddPlayerBurnedComponent`.
pub fn add_player_burned_component(cx: &mut Ctx<'_>, player: &str, component: &str, amount: i32) {
    let cost =
        component_cost(cx, component).wrapping_mul(u64::try_from(i64::from(amount)).unwrap_or(0));
    nested_inc(
        &mut cx.bot.stats.player_burned_components,
        player,
        component,
        amount,
    );
    with_player(cx, player, false, |d| {
        d.add_burned_component(component, amount);
        #[allow(clippy::cast_possible_wrap)]
        let cost = cost as i64;
        d.balance = d.balance.wrapping_sub(cost);
    });
    add_burned_component(cx, component, amount);
}

/// `AddBurnedComponent`.
pub fn add_burned_component(cx: &mut Ctx<'_>, component: &str, amount: i32) {
    cx.bot
        .stats
        .burned_components
        .inc(component.to_owned(), amount);
    let cost =
        component_cost(cx, component).wrapping_mul(u64::try_from(i64::from(amount)).unwrap_or(0));
    let s = &mut cx.bot.stats;
    s.operating_cost = s.operating_cost.wrapping_add(cost);
    s.global.burned_components.inc(component.to_owned(), amount);
    s.global.operating_cost = s.global.operating_cost.wrapping_add(cost);
}

/// `AddPlayerProfilesCasted`.
pub fn add_player_profiles_casted(cx: &mut Ctx<'_>, player: &str, amount: i32) {
    cx.bot
        .stats
        .player_profiles_casted
        .inc(player.to_owned(), amount);
    with_player(cx, player, false, |d| {
        d.total_buff_profiles_cast = d.total_buff_profiles_cast.wrapping_add(amount);
    });
    let g = &mut cx.bot.stats.global;
    g.buff_profiles_casted = g.buff_profiles_casted.wrapping_add(amount);
}

/// `AddPlayerBuffsCasted`.
pub fn add_player_buffs_casted(cx: &mut Ctx<'_>, player: &str, amount: i32) {
    cx.bot
        .stats
        .player_buffs_casted
        .inc(player.to_owned(), amount);
    with_player(cx, player, false, |d| {
        d.total_buffs_cast = d.total_buffs_cast.wrapping_add(amount)
    });
    let g = &mut cx.bot.stats.global;
    g.player_buffs_casted = g.player_buffs_casted.wrapping_add(amount);
}

/// `AddSelfBuffsCasted`.
pub fn add_self_buffs_casted(cx: &mut Ctx<'_>, amount: i32) {
    let s = &mut cx.bot.stats;
    s.self_buffs_casted = s.self_buffs_casted.wrapping_add(amount);
    s.global.self_buffs_casted = s.global.self_buffs_casted.wrapping_add(amount);
}

fn is_needed_component(item: &str) -> bool {
    item == "Prismatic Taper" || item.ends_with(" Scarab")
}

/// `GetDonatedItemValueByName`: components at cost; pyreals and trade
/// notes at the inventory's unit value; anything else 0.
fn donated_item_value(cx: &mut Ctx<'_>, item: &str) -> u64 {
    if !(is_needed_component(item) || item == "Pyreal" || item.contains("Trade Note")) {
        return 0;
    }
    if is_needed_component(item) {
        return component_cost(cx, item);
    }
    let Some(o) = cx.game.inventory().into_iter().find(|o| o.name == item) else {
        return 0;
    };
    let unit = round_half_even(
        f64::from(o.long(LongKey::Value, 1)) / f64::from(o.long(LongKey::StackCount, 1)),
    );
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let unit = unit as u64;
    unit
}

/// `AddPlayerDonation`: counted, valued, the player saved, the global
/// stats saved.
pub fn add_player_donation(cx: &mut Ctx<'_>, player: &str, item: &str, amount: i32) {
    if !cx
        .bot
        .stats
        .player_donations
        .contains_key(&player.to_owned())
    {
        cx.bot
            .stats
            .player_donations
            .insert(player.to_owned(), OrderedMap::new());
    }
    let recent = if amount > 1 {
        format!("{player} gave me {item} x{amount}")
    } else {
        format!("{player} gave me {item}")
    };
    cx.bot.stats.most_recent_donation.clone_from(&recent);
    #[allow(clippy::cast_sign_loss)]
    let value = donated_item_value(cx, item).wrapping_mul(i64::from(amount) as u64);
    cx.bot.stats.operating_revenue = cx.bot.stats.operating_revenue.wrapping_add(value);
    nested_inc(&mut cx.bot.stats.player_donations, player, item, amount);
    with_player(cx, player, true, |d| {
        d.add_donation(item, amount);
        #[allow(clippy::cast_possible_wrap)]
        let value = value as i64;
        d.balance = d.balance.wrapping_add(value);
    });
    let g = &mut cx.bot.stats.global;
    g.donations.inc(item.to_owned(), amount);
    g.most_recent_donation = recent;
    g.operating_revenue = g.operating_revenue.wrapping_add(value);
    save_global(cx);
}

/// `Stats.GetUptime`: seconds since the bot started.
#[must_use]
pub fn session_uptime(cx: &Ctx<'_>) -> u64 {
    u64::try_from((cx.now - cx.bot.bot_started_at) / 1000).unwrap_or(0)
}

/// `Stats.Think`: the global uptime kept current (its one-second throttle
/// never re-arms, so after the first second it updates every tick), the
/// global stats saved every 60 s.
pub fn think(cx: &mut Ctx<'_>) {
    if cx.now - cx.bot.stats.last_thought > 1000 {
        let uptime = session_uptime(cx);
        let g = &mut cx.bot.stats.global;
        g.uptime = g.starting_uptime.wrapping_add(uptime);
    }
    if cx.now - cx.bot.stats.last_global_stats_save > 60_000 {
        save_global(cx);
    }
}

/// `GetCharacterStatsMessage` (§4.11.3).
pub fn character_stats_message(cx: &mut Ctx<'_>, player: &str) -> String {
    let bundle = item_bundle(cx, player);
    let Ok(b) = bundle.try_borrow() else {
        return String::new();
    };
    let Some(d) = b.player_data.clone() else {
        return String::new();
    };
    drop(b);
    let v = &cx.bot.config.v;
    let mut parts = Vec::new();
    if *v.buff_bot.enabled.get() {
        parts.push(format!(
            "({player}) BuffBot: Time: {} | Buffs: {} | Profiles: {} | CompsBurned: {} | Fizzles: {}",
            util::friendly_time_secs(d.total_time_spent_buffing, false),
            d.total_buffs_cast,
            d.total_buff_profiles_cast,
            d.total_burned_components(),
            d.fizzles
        ));
    }
    if *v.portals.enabled.get() {
        parts.push(format!("Portals: {}", d.total_portals_summoned()));
    }
    if *v.tinkering.enabled.get() {
        parts.push(format!(
            "TinkerBot: Bags: {} | Imbues: {}({}%) | ImbueSuccessStreak: {} | ImbueFailureStreak: {} | HighestFail: {}% | LowestSuccess: {}%",
            d.total_salvage_bags_used(),
            d.total_imbue_attempts(),
            util::double_g(d.overall_imbue_percentage()),
            d.highest_imbue_landed_streak,
            d.highest_imbue_failed_streak,
            util::double_g(d.highest_failed_tinker_chance),
            util::double_g(d.lowest_successful_tinker_chance)
        ));
    }
    parts.join(" | ")
}

/// `GetGlobalStatsMessage` (§4.11.3; the runtime is never filled in).
pub fn global_stats_message(cx: &mut Ctx<'_>) -> String {
    let v = &cx.bot.config.v;
    let g = &cx.bot.stats.global;
    let mut parts = vec!["(Global) Runtime: ".to_owned()];
    if *v.buff_bot.enabled.get() {
        parts.push(format!(
            "BuffBot: Time: {} | Buffs: {} | Profiles: {} | CompsBurned: {} | Fizzles: {}",
            util::friendly_time_secs(g.time_spent_buffing, false),
            g.player_buffs_casted.wrapping_add(g.self_buffs_casted),
            g.buff_profiles_casted,
            g.burned_components.total(),
            g.fizzles
        ));
    }
    if *v.portals.enabled.get() {
        parts.push(format!("Portals: {}", g.portals_summoned.total()));
    }
    if *v.tinkering.enabled.get() {
        parts.push(format!(
            "TinkerBot: Bags: {} | Imbues: {}({}%) | ImbueSuccessStreak: {} | ImbueFailureStreak: {} | HighestFail: {}% | LowestSuccess: {}%",
            g.salvage_bags_used.total(),
            g.total_imbue_attempts(),
            util::double_g(g.overall_imbue_percentage()),
            g.highest_imbue_landed_streak,
            g.highest_imbue_failed_streak,
            util::double_g(g.highest_failed_tinker_chance),
            util::double_g(g.lowest_successful_tinker_chance)
        ));
    }
    parts.join(" | ")
}

/// `GlobalStats.GetTotalPlayersServed`: the `users/*.json` files.
pub fn total_players_served(cx: &mut Ctx<'_>) -> usize {
    let folder = cx.paths().users();
    storage::files_in(cx.game, &folder, ".json").len()
}
