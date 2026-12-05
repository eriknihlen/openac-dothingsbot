//! The stats window (§7.3, `markup/stats.xml`): DoThingsBot's `StatsView`.
//!
//! Three tabs (session, global, a character's), each three columns of
//! three framed blocks: key/value blocks in the first column, sorted lists
//! in the others. A list keeps its rows in the order they first appeared
//! (new keys are added after them, sorted among themselves) until the tab
//! or the character changes, as the original's did. The window redraws once
//! a second while it is shown and the bot runs. Clicking a block's header
//! echoes the block; clicking a row echoes the row; the echo button echoes
//! the whole tab. Echoes from this window carry no `[DoThingsBot]` prefix.

use std::cmp::Ordering;

use openac_plugin::ui::{ActionValue, Panel, PanelSpec, TypedBindingKind as K};
use openac_plugin_compat::number;
use openac_plugin_compat::text::collation;

use super::{UiPort, bind_all, row_of, set_tabs, tab_bindings, tab_of, text_of, with_cx};
use crate::bot::{Ctx, DoThingsBot};
use crate::player_data::{PlayerData, imbue_percentage};
use crate::stats;
use crate::storage;
use crate::util::{self, OrderedMap};

/// The window's markup.
pub const MARKUP: &str = include_str!("../../markup/stats.xml");
/// Its id.
pub const WINDOW_ID: &str = "stats";
/// Its title.
pub const TITLE: &str = "DoThingsBot: Stats";
/// Its shelf icon (the original view's, 100672014).
pub const ICON: u32 = 100_672_014;

/// The tabs.
pub const TABS: [&str; 3] = ["Session", "Global", "Character"];
/// The tab bindings' prefix (`StatsSession`, `ShowStatsSession`).
pub const TAB_PREFIX: &str = "Stats";
/// The blocks: three per column, column by column.
pub const BLOCKS: usize = 9;
/// How often a shown window redraws while the bot runs, milliseconds.
pub const REDRAW_MS: i64 = 1000;

/// The tab titles the echo button prints first.
const ECHO_TITLES: [&str; 3] = ["Session Stats", "Global Stats", "Character Stats: "];

/// Every name the markup binds, with its kind.
#[must_use]
pub fn bindings() -> Vec<(String, K)> {
    let mut b = Vec::new();
    tab_bindings(TAB_PREFIX, &TABS, &mut b);
    for i in 0..BLOCKS {
        b.push((format!("Head{i}"), K::Text));
        b.push((format!("EchoHead{i}"), K::Action));
        b.push((format!("Keys{i}"), K::TextList));
        b.push((format!("Values{i}"), K::TextList));
        b.push((format!("Sel{i}"), K::Int));
        b.push((format!("Row{i}"), K::IntAction));
    }
    for (name, kind) in [
        ("Characters", K::TextList),
        ("Character", K::Text),
        ("SelectCharacter", K::TextAction),
        ("Echo", K::Action),
    ] {
        b.push((name.to_owned(), kind));
    }
    b
}

/// The window as the client registers it: on the shelf, closed.
#[must_use]
pub fn panel_spec() -> PanelSpec {
    bind_all(
        PanelSpec::new(WINDOW_ID, TITLE, MARKUP)
            .binding_type("DoThingsBotStatsWindow")
            .icon_text("DTB")
            .icon(ICON)
            .start_hidden(),
        &bindings(),
    )
}

/// One row: key, value, and the extra a click echoes after them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Row {
    /// The key.
    pub key: String,
    /// The value as shown.
    pub value: String,
    /// The extra (a description, `by {name}`).
    pub extra: String,
}

/// A block as drawn.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    /// Its title (a list block's identity).
    pub title: String,
    /// What follows the title in the header (`(12)`).
    pub extra: String,
    /// A key/value block (else a list).
    pub kv: bool,
    /// The rows shown.
    pub rows: Vec<Row>,
}

impl Block {
    /// The header's text.
    #[must_use]
    pub fn header(&self) -> String {
        if self.extra.is_empty() {
            self.title.clone()
        } else {
            format!("{} {}", self.title, self.extra)
        }
    }

    /// The echo of one row.
    #[must_use]
    pub fn row_echo(&self, row: &Row) -> String {
        if !self.kv {
            format!("  {}: {}", row.key, row.value)
        } else if row.extra.contains('\n') {
            format!("  {}: {}\n{}", row.key, row.value, row.extra)
        } else {
            format!("  {}: {} {}", row.key, row.value, row.extra)
        }
    }
}

/// What a tab's blocks hold now (before a list keeps its order).
struct Content {
    title: &'static str,
    title_override: Option<String>,
    extra: String,
    kv: bool,
    rows: Vec<Row>,
}

fn kv(key: &str, value: impl Into<String>) -> Row {
    Row {
        key: key.to_owned(),
        value: value.into(),
        extra: String::new(),
    }
}

fn kv_extra(key: &str, value: impl Into<String>, extra: impl Into<String>) -> Row {
    Row {
        key: key.to_owned(),
        value: value.into(),
        extra: extra.into(),
    }
}

fn kv_block(title: &'static str, extra: String, rows: Vec<Row>) -> Content {
    Content {
        title,
        title_override: None,
        extra,
        kv: true,
        rows,
    }
}

fn list_block(title: &'static str, total: i32, map: &OrderedMap<String, i32>) -> Content {
    list_block_text(
        title,
        format!("({total})"),
        map.iter()
            .map(|(k, v)| (k.clone(), v.to_string()))
            .collect(),
    )
}

fn list_block_text(title: &'static str, extra: String, rows: Vec<(String, String)>) -> Content {
    Content {
        title,
        title_override: None,
        extra,
        kv: false,
        rows: rows
            .into_iter()
            .map(|(key, value)| Row {
                key,
                value,
                extra: String::new(),
            })
            .collect(),
    }
}

/// `{0:n0}p`.
fn pyreals(value: i64) -> String {
    format!(
        "{}p",
        number::format_i64(value, "N0").unwrap_or_else(|_| value.to_string())
    )
}

fn pyreals_u(value: u64) -> String {
    format!(
        "{}p",
        number::format_u64(value, "N0").unwrap_or_else(|_| value.to_string())
    )
}

fn percent(value: f64) -> String {
    format!("{}%", util::double_g(value))
}

/// Sums a per-player map of counts into one map, in first-seen order.
fn merge(map: &OrderedMap<String, OrderedMap<String, i32>>) -> OrderedMap<String, i32> {
    let mut out = OrderedMap::new();
    for (_, counts) in map.iter() {
        for (key, n) in counts.iter() {
            out.inc(key.clone(), *n);
        }
    }
    out
}

/// The imbue list: each salvage type (landed first, then failed) and its
/// success rate.
fn imbue_rows(
    landed: &OrderedMap<String, i32>,
    failed: &OrderedMap<String, i32>,
) -> Vec<(String, String)> {
    let mut types: Vec<String> = Vec::new();
    for key in landed.keys().chain(failed.keys()) {
        if !types.contains(key) {
            types.push(key.clone());
        }
    }
    types
        .into_iter()
        .map(|t| {
            let l = landed.get(&t).copied().unwrap_or(0);
            let f = failed.get(&t).copied().unwrap_or(0);
            let value = percent(imbue_percentage(l, f));
            (t, value)
        })
        .collect()
}

/// The session tab (`DrawSessionStats`).
#[allow(clippy::too_many_lines)]
fn session(cx: &Ctx<'_>) -> Vec<Content> {
    let s = &cx.bot.stats;
    let profit = pyreals(
        s.operating_revenue
            .wrapping_sub(s.operating_cost)
            .cast_signed(),
    );
    let other_time: u64 = s.player_time_spent_buffing.iter().fold(0u64, |t, (_, n)| {
        // `(ulong)n`: a negative count wraps, as the original's cast.
        #[allow(clippy::cast_sign_loss)]
        let n = *n as u64;
        t.wrapping_add(n)
    });
    let buffs_other = s.player_buffs_casted.total();
    let total_buffs = buffs_other.wrapping_add(s.self_buffs_casted);
    let uptime = if cx.bot.is_running {
        util::friendly_time_ms(cx.now - cx.bot.bot_started_at, false)
    } else {
        "not running".to_owned()
    };
    let commands = merge(&s.player_commands_issued);
    let landed = merge(&s.player_imbues_landed);
    let failed = merge(&s.player_imbues_failed);
    let salvage = merge(&s.player_salvage_bags_used);
    let portals = merge(&s.player_portals_summoned);
    let donations = merge(&s.player_donations);
    vec![
        kv_block(
            "Bot",
            String::new(),
            vec![
                kv("Uptime", uptime),
                kv("Cost", pyreals_u(s.operating_cost)),
                kv("Revenue", pyreals_u(s.operating_revenue)),
                kv("Profit", profit),
                kv("Unique Users", s.player_commands_issued.len().to_string()),
            ],
        ),
        kv_block(
            "Buffs",
            format!("({total_buffs})"),
            vec![
                kv("Buffs Other", buffs_other.to_string()),
                kv("Buffs Self", s.self_buffs_casted.to_string()),
                kv(
                    "Buff Profiles",
                    s.player_profiles_casted.total().to_string(),
                ),
                kv("Fizzles", s.fizzles.to_string()),
                kv("Other Time", util::friendly_time_secs(other_time, true)),
                kv(
                    "Self Time",
                    util::friendly_time_secs(s.time_spent_self_buffing, true),
                ),
            ],
        ),
        kv_block(
            "Tinkering",
            String::new(),
            vec![
                kv_extra(
                    "Lowest Success",
                    percent(s.lowest_successful_tinker_chance),
                    s.lowest_successful_tinker_chance_description.clone(),
                ),
                kv_extra(
                    "Highest Failure",
                    percent(s.highest_failed_tinker_chance),
                    s.highest_failed_tinker_chance_description.clone(),
                ),
                kv_extra(
                    "Highest Imbued Streak",
                    s.highest_player_imbue_landed_streak.to_string(),
                    format!("by {}", s.highest_player_imbue_landed_streak_name),
                ),
                kv_extra(
                    "Highest Failed Streak",
                    s.highest_player_imbue_failed_streak.to_string(),
                    format!("by {}", s.highest_player_imbue_failed_streak_name),
                ),
            ],
        ),
        list_block("Commands Issued", s.total_commands_issued(), &commands),
        list_block_text(
            "Imbues",
            format!(
                "({}) {}",
                landed.total().wrapping_add(failed.total()),
                percent(imbue_percentage(landed.total(), failed.total()))
            ),
            imbue_rows(&landed, &failed),
        ),
        list_block("Salvage Used", salvage.total(), &salvage),
        list_block("Portals Summoned", portals.total(), &portals),
        list_block("Donations", donations.total(), &donations),
        list_block(
            "Components Burned",
            s.total_burned_components(),
            &s.burned_components,
        ),
    ]
}

/// The global tab (`DrawGlobalStats`).
fn global(cx: &mut Ctx<'_>) -> Vec<Content> {
    let users = stats::total_players_served(cx);
    let g = &cx.bot.stats.global;
    let profit = pyreals(
        g.operating_revenue
            .wrapping_sub(g.operating_cost)
            .cast_signed(),
    );
    let total_buffs = g.player_buffs_casted.wrapping_add(g.self_buffs_casted);
    vec![
        kv_block(
            "Bot",
            String::new(),
            vec![
                kv("Uptime", util::friendly_time_secs(g.uptime, false)),
                kv("Cost", pyreals_u(g.operating_cost)),
                kv("Revenue", pyreals_u(g.operating_revenue)),
                kv("Profit", profit),
                kv("Unique Users", users.to_string()),
            ],
        ),
        kv_block(
            "Buffs",
            format!("({total_buffs})"),
            vec![
                kv("Buffs Other", g.player_buffs_casted.to_string()),
                kv("Buffs Self", g.self_buffs_casted.to_string()),
                kv("Buff Profiles", g.buff_profiles_casted.to_string()),
                kv("Fizzles", g.fizzles.to_string()),
                kv(
                    "Other Time",
                    util::friendly_time_secs(g.time_spent_buffing, true),
                ),
                kv(
                    "Self Time",
                    util::friendly_time_secs(g.time_spent_self_buffing, true),
                ),
            ],
        ),
        kv_block(
            "Tinkering",
            String::new(),
            vec![
                kv_extra(
                    "Lowest Success",
                    percent(g.lowest_successful_tinker_chance),
                    g.lowest_successful_tinker_chance_description.clone(),
                ),
                kv_extra(
                    "Highest Failure",
                    percent(g.highest_failed_tinker_chance),
                    g.highest_failed_tinker_chance_description.clone(),
                ),
                kv_extra(
                    "Highest Imbued Streak",
                    g.highest_player_imbue_landed_streak.to_string(),
                    format!("by {}", g.highest_player_imbue_landed_streak_name),
                ),
                kv_extra(
                    "Highest Failed Streak",
                    g.highest_player_imbue_failed_streak.to_string(),
                    format!("by {}", g.highest_player_imbue_failed_streak_name),
                ),
            ],
        ),
        list_block(
            "Commands Issued",
            g.commands_issued.total(),
            &g.commands_issued,
        ),
        list_block_text(
            "Imbues",
            format!(
                "({}) {}",
                g.total_imbue_attempts(),
                percent(g.overall_imbue_percentage())
            ),
            imbue_rows(
                &g.imbues_landed_by_salvage_type,
                &g.imbues_failed_by_salvage_type,
            ),
        ),
        list_block(
            "Salvage Used",
            g.salvage_bags_used.total(),
            &g.salvage_bags_used,
        ),
        list_block(
            "Portals Summoned",
            g.portals_summoned.total(),
            &g.portals_summoned,
        ),
        list_block("Donations", g.donations.total(), &g.donations),
        list_block(
            "Components Burned",
            g.burned_components.total(),
            &g.burned_components,
        ),
    ]
}

/// A character's tab (`DrawCharacterStats`): their file (or the current
/// job's data when they own it).
fn character(cx: &mut Ctx<'_>, name: &str) -> Vec<Content> {
    let bundle = stats::item_bundle(cx, name);
    let d = bundle
        .try_borrow()
        .ok()
        .and_then(|b| b.player_data.clone())
        .unwrap_or_else(|| PlayerData::new(name));
    vec![
        Content {
            title: "",
            title_override: Some(name.to_owned()),
            extra: String::new(),
            kv: true,
            rows: vec![kv("Balance", pyreals(d.balance))],
        },
        kv_block(
            "Buffs",
            String::new(),
            vec![
                kv("Buffs", d.total_buffs_cast.to_string()),
                kv("Profiles", d.total_buff_profiles_cast.to_string()),
                kv("Fizzles", d.fizzles.to_string()),
                kv(
                    "Time Spent",
                    util::friendly_time_secs(d.total_time_spent_buffing, true),
                ),
            ],
        ),
        kv_block(
            "Tinkering",
            String::new(),
            vec![
                kv_extra(
                    "Lowest Success",
                    percent(d.lowest_successful_tinker_chance),
                    d.lowest_successful_tinker_chance_description.clone(),
                ),
                kv_extra(
                    "Highest Failure",
                    percent(d.highest_failed_tinker_chance),
                    d.highest_failed_tinker_chance_description.clone(),
                ),
                kv(
                    "Current Imbued Streak",
                    d.current_imbue_landed_streak.to_string(),
                ),
                kv(
                    "Current Failed Streak",
                    d.current_imbue_failed_streak.to_string(),
                ),
                kv(
                    "Highest Imbued Streak",
                    d.highest_imbue_landed_streak.to_string(),
                ),
                kv(
                    "Highest Failed Streak",
                    d.highest_imbue_failed_streak.to_string(),
                ),
            ],
        ),
        list_block(
            "Commands Issued",
            d.total_commands_issued(),
            &d.commands_issued,
        ),
        list_block_text(
            "Imbues",
            format!(
                "({}) {}",
                d.total_imbue_attempts(),
                percent(d.overall_imbue_percentage())
            ),
            imbue_rows(
                &d.imbues_landed_by_salvage_type,
                &d.imbues_failed_by_salvage_type,
            ),
        ),
        list_block(
            "Salvage Used",
            d.total_salvage_bags_used(),
            &d.salvage_bags_used,
        ),
        list_block(
            "Portals Summoned",
            d.total_portals_summoned(),
            &d.portals_summoned,
        ),
        list_block("Donations", d.total_donations(), &d.donations),
        list_block(
            "Components Burned",
            d.total_burned_components(),
            &d.burned_components,
        ),
    ]
}

/// A list's value as the sort reads it: the number with `%`, `,` and `p`
/// taken out, 0 when it is not a whole number.
fn sort_value(value: &str) -> i32 {
    super::parse_int(&value.replace(['%', ',', 'p'], "")).unwrap_or(0)
}

/// The list order: by value, largest first, then by key (culture order).
fn by_value(a: &Row, b: &Row) -> Ordering {
    let (av, bv) = (sort_value(&a.value), sort_value(&b.value));
    if av == bv {
        collation::compare(&a.key, &b.key)
    } else {
        bv.cmp(&av)
    }
}

/// The stats window's own state.
#[derive(Debug)]
pub struct StatsWindow {
    panel: Panel,
    tab: usize,
    character: String,
    characters: Vec<String>,
    blocks: Vec<Block>,
    last_redraw: Option<i64>,
    was_visible: bool,
}

impl StatsWindow {
    /// Over its registered panel.
    #[must_use]
    pub fn new(panel: Panel) -> Self {
        Self {
            panel,
            tab: 0,
            character: String::new(),
            characters: vec![String::new()],
            blocks: vec![Block::default(); BLOCKS],
            last_redraw: None,
            was_visible: false,
        }
    }

    /// The panel's number.
    #[must_use]
    pub fn panel_id(&self) -> u32 {
        self.panel.id()
    }

    /// The tab shown (an index of [`TABS`]).
    #[must_use]
    pub fn tab(&self) -> usize {
        self.tab
    }

    /// The character the Character tab shows.
    #[must_use]
    pub fn character(&self) -> &str {
        &self.character
    }

    /// The blocks as last drawn.
    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// A new view at login.
    pub fn login(&mut self, port: &mut dyn UiPort) {
        self.tab = 0;
        self.character.clear();
        self.characters = vec![String::new()];
        self.remove_controls();
        self.was_visible = false;
        self.last_redraw = None;
        self.push(port);
    }

    /// `RemoveControls`: the lists forget their rows.
    fn remove_controls(&mut self) {
        self.blocks = vec![Block::default(); BLOCKS];
    }

    /// A job started (`BotStartState`): a shown Character tab switches to
    /// the job's owner (`ShowCharacterStats`; the lists keep their rows).
    pub fn job_started(&mut self, port: &mut dyn UiPort, owner: &str) {
        if self.tab == 2 && port.is_visible(&self.panel) {
            owner.clone_into(&mut self.character);
            self.push(port);
        }
    }

    /// A few times a second: redraws when it opens, and once a second while
    /// shown and the bot runs (`StatsView.Think`).
    pub fn poll(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot, now: i64) {
        let visible = port.is_visible(&self.panel);
        let opened = visible && !self.was_visible;
        self.was_visible = visible;
        let due = self.last_redraw.is_none_or(|t| now - t >= REDRAW_MS);
        if due && bot.shared.is_running {
            self.last_redraw = Some(now);
            if visible {
                self.redraw(port, bot, false);
                return;
            }
        }
        if opened {
            self.redraw(port, bot, false);
        }
    }

    /// One of the window's controls was used.
    pub fn act(
        &mut self,
        port: &mut dyn UiPort,
        bot: &mut DoThingsBot,
        handler: &str,
        value: &ActionValue,
    ) {
        if let Some(t) = tab_of(handler, TAB_PREFIX, &TABS) {
            self.tab = t;
            self.remove_controls();
            self.redraw(port, bot, false);
            return;
        }
        if let Some(i) = handler
            .strip_prefix("EchoHead")
            .and_then(|i| i.parse::<usize>().ok())
            && let Some(block) = self.blocks.get(i)
        {
            let mut lines = vec![format!("{} {}", block.title, block.extra)];
            lines.extend(block.rows.iter().map(|r| block.row_echo(r)));
            echo(port, bot, &lines);
            return;
        }
        if let Some(i) = handler
            .strip_prefix("Row")
            .and_then(|i| i.parse::<usize>().ok())
            && let Some(block) = self.blocks.get(i)
        {
            if let Some(row) = row_of(value).and_then(|r| block.rows.get(r)) {
                let line = block.row_echo(row);
                echo(port, bot, &[line]);
            }
            // The list shows no selection.
            self.push(port);
            return;
        }
        match handler {
            "SelectCharacter" => {
                text_of(value).clone_into(&mut self.character);
                self.remove_controls();
                self.redraw(port, bot, false);
            }
            "Echo" => self.redraw(port, bot, true),
            _ => {}
        }
    }

    /// `Redraw`: the tab's blocks recomputed (lists keep their order), the
    /// echo button's lines echoed.
    pub fn redraw(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot, echo_all: bool) {
        let tab = self.tab;
        let name = self.character.clone();
        let (content, characters) = with_cx(port, bot, |cx| {
            let content = match tab {
                0 => session(cx),
                1 => global(cx),
                _ => character(cx, &name),
            };
            let characters = if tab == 2 {
                let folder = cx.paths().users();
                let mut names = vec![String::new()];
                names.extend(
                    storage::files_in(cx.game, &folder, ".json")
                        .into_iter()
                        .map(|f| f.replace(".json", "")),
                );
                Some(names)
            } else {
                None
            };
            (content, characters)
        });
        if let Some(names) = characters {
            self.characters = names;
        }
        let mut lines = Vec::new();
        if echo_all {
            let mut title = ECHO_TITLES[tab].to_owned();
            if tab == 2 {
                title.push_str(&self.character);
            }
            lines.push(title);
        }
        for (slot, c) in content.into_iter().enumerate() {
            let title = c.title_override.unwrap_or_else(|| c.title.to_owned());
            let block = &mut self.blocks[slot];
            let mut sorted = Vec::new();
            if c.kv {
                block.rows = c.rows;
            } else {
                if block.title != title || block.kv {
                    block.rows.clear();
                }
                sorted = c.rows;
                sorted.sort_by(by_value);
                for row in &sorted {
                    match block.rows.iter_mut().find(|r| r.key == row.key) {
                        Some(shown) => shown.value.clone_from(&row.value),
                        None => block.rows.push(row.clone()),
                    }
                }
            }
            block.title = title;
            block.extra = c.extra;
            block.kv = c.kv;
            if echo_all {
                lines.push(block.header());
                // A list echoes in sorted order, not as it shows.
                let echoed = if block.kv { &block.rows } else { &sorted };
                lines.extend(echoed.iter().map(|r| block.row_echo(r)));
            }
        }
        if echo_all {
            echo(port, bot, &lines);
        }
        self.push(port);
    }

    /// Pushes what is drawn.
    fn push(&mut self, port: &mut dyn UiPort) {
        set_tabs(&mut self.panel, TAB_PREFIX, &TABS, self.tab);
        for (i, block) in self.blocks.iter().enumerate() {
            self.panel.set(&format!("Head{i}"), block.header());
            self.panel.set(
                &format!("Keys{i}"),
                block
                    .rows
                    .iter()
                    .map(|r| format!("{}:", r.key))
                    .collect::<Vec<_>>(),
            );
            self.panel.set(
                &format!("Values{i}"),
                block
                    .rows
                    .iter()
                    .map(|r| r.value.clone())
                    .collect::<Vec<_>>(),
            );
            self.panel.set(&format!("Sel{i}"), -1);
        }
        self.panel.set("Characters", self.characters.clone());
        let shown = if self.characters.contains(&self.character) {
            self.character.clone()
        } else {
            String::new()
        };
        self.panel.set("Character", shown);
        port.flush(&mut self.panel);
    }
}

/// `Util.WriteToChat(line, true)` for each line.
fn echo(port: &mut dyn UiPort, bot: &mut DoThingsBot, lines: &[String]) {
    with_cx(port, bot, |cx| {
        for line in lines {
            cx.bot.log.echo_raw(cx.game, line);
        }
    });
}
