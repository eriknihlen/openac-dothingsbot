//! The main window (§7.1, `markup/main.xml`) and the confirm popup the log
//! pages open (`markup/confirm.xml`): DoThingsBot's `MainView` and its
//! pages (`Views/Pages/*.cs`).
//!
//! Every checkbox and text box is bound to its setting. A text box commits
//! when it loses focus; while it shows what was typed, the typed text stays
//! until the setting moves (as the original's `Changed` handler rewrote
//! the box), so a number that does not parse stays in the box and the
//! setting keeps its value, except the sticky distance, which reverts.

use std::collections::BTreeMap;

use openac_plugin::ui::{ActionValue, Panel, PanelSpec, TypedBindingKind as K};

use super::{
    MAIN_REDRAW_MS, Request, UiPort, bind_all, parse_double, parse_int, row_of, set, set_tabs,
    tab_bindings, tab_of, text_of, with_cx,
};
use crate::bot::{Ctx, DoThingsBot};
use crate::buffs::{self, ProfileKind};
use crate::components::TRACKED;
use crate::config::{Setting, Values};
use crate::game::{LongKey, to_sdk_id};
use crate::util;
use crate::{gifts, lost_items};

/// The main window's markup.
pub const MARKUP: &str = include_str!("../../markup/main.xml");
/// Its id.
pub const WINDOW_ID: &str = "main";
/// Its title.
pub const TITLE: &str = "DoThingsBot";
/// Its shelf icon: the original view's icon 5000.
pub const ICON: u32 = 0x0600_0000 + 5000;

/// The confirm popup's markup.
pub const CONFIRM_MARKUP: &str = include_str!("../../markup/confirm.xml");
/// Its id.
pub const CONFIRM_ID: &str = "confirm";
/// Its title.
pub const CONFIRM_TITLE: &str = "DoThingsBot - Confirm";

/// The address the Main page's link opened.
pub const ISSUES_URL: &str = "https://gitlab.com/trevis/dothingsbot/issues";

/// The main window's tabs.
pub const MAIN_TABS: [&str; 7] = [
    "Main",
    "Equipment",
    "Bot",
    "Nav",
    "Announcements",
    "Logs",
    "Config",
];
/// The Equipment page's tabs.
pub const EQUIPMENT_TABS: [&str; 4] = ["Idle", "Buffing", "Crafting", "Tinkering"];
/// The Bot page's tabs.
pub const BOT_TABS: [&str; 5] = ["Buff", "Craft", "Portal", "Tinker", "Infinites"];
/// The Logs page's tabs.
pub const LOG_TABS: [&str; 3] = ["Messages", "Gifts", "LostItems"];

/// The items the Infinites page takes (`InfinitesPage.ValidItems`).
pub const VALID_INFINITES: [&str; 13] = [
    "Infinite Leather",
    "Infinite Elaborate Dried Rations",
    "Infinite Simple Dried Rations",
    "Perennial Argenory Dye",
    "Perennial Berimphur Dye",
    "Perennial Botched Dye",
    "Perennial Colban Dye",
    "Perennial Hennacin Dye",
    "Perennial Lapyan Dye",
    "Perennial Minalim Dye",
    "Perennial Relanim Dye",
    "Perennial Thananim Dye",
    "Perennial Verdalim Dye",
];

/// The portal gem list's delete icon (4600).
pub const DELETE_ICON: u32 = 0x0600_0000 + 4600;

/// A full icon id (`0x06xxxxxx`) from a short one (a full one is kept).
#[must_use]
pub fn full_icon(icon: i32) -> u32 {
    crate::buffs::editor::full_icon(icon)
}

// ---- The settings the controls are bound to. ----

type Read<T> = fn(&Values) -> &Setting<T>;
type Write<T> = fn(&mut Values) -> &mut Setting<T>;

macro_rules! bound {
    ($t:ty; $($path:tt)+) => {
        (
            {
                fn read(v: &Values) -> &Setting<$t> {
                    &v.$($path)+
                }
                read as Read<$t>
            },
            {
                fn write(v: &mut Values) -> &mut Setting<$t> {
                    &mut v.$($path)+
                }
                write as Write<$t>
            },
        )
    };
}

/// A checkbox: its binding name and setting.
struct Check {
    name: &'static str,
    read: Read<bool>,
    write: Write<bool>,
}

macro_rules! check {
    ($name:literal, $($path:tt)+) => {{
        let (read, write) = bound!(bool; $($path)+);
        Check { name: $name, read, write }
    }};
}

fn checks() -> [Check; 17] {
    [
        check!("BotEnabled", bot.enabled),
        check!("BuffBotEnabled", buff_bot.enabled),
        check!("CraftBotEnabled", craft_bot.enabled),
        check!("PortalBotEnabled", portals.enabled),
        check!("TinkerBotEnabled", tinkering.enabled),
        check!("TreeStatsBuffs", buff_bot.enable_tree_stats_buffs),
        check!("SingleBuffs", buff_bot.enable_single_buffs),
        check!("AlwaysBanes", buff_bot.always_enable_banes),
        check!("PauseCrafting", craft_bot.pause_session_for_other_jobs),
        check!("CraftSkipConfirm", craft_bot.skip_max_success_confirmation),
        check!("TinkerSkipConfirm", tinkering.skip_max_success_confirmation),
        check!("EnableNav", bot.enable_sticky_spot),
        check!("AnnouncementsEnabled", announcements.enabled),
        check!("StatSpam", announcements.enable_stat_spam),
        check!("RespondUnknown", bot.respond_to_unknown_commands),
        check!("FastCast", bot.fast_cast_self_buffs),
        check!("ResetCommand", bot.enable_reset_command),
    ]
}

/// What a text box holds.
#[derive(Clone, Copy)]
enum Bound {
    /// An `int` (a bad number re-submits the current value).
    Int(Read<i32>, Write<i32>),
    /// Text.
    Text(Read<String>, Write<String>),
    /// A `double` (a bad number reverts the box).
    Double(Read<f64>, Write<f64>),
}

/// A text box: its binding name and setting.
struct TextBox {
    name: &'static str,
    bound: Bound,
}

macro_rules! int_box {
    ($name:literal, $($path:tt)+) => {{
        let (read, write) = bound!(i32; $($path)+);
        TextBox { name: $name, bound: Bound::Int(read, write) }
    }};
}

macro_rules! text_box {
    ($name:literal, $($path:tt)+) => {{
        let (read, write) = bound!(String; $($path)+);
        TextBox { name: $name, bound: Bound::Text(read, write) }
    }};
}

fn text_boxes() -> [TextBox; 16] {
    let (read, write) = bound!(f64; bot.sticky_spot_max_distance);
    [
        int_box!("LimitBuffLevel", buff_bot.limit_buff_other_level),
        int_box!(
            "CraftSessionLimit",
            craft_bot.limit_crafting_sessions_to_seconds
        ),
        int_box!("CraftKeepDelay", craft_bot.keep_equipment_on_delay),
        int_box!("TinkerKeepDelay", tinkering.keep_equipment_on_delay),
        text_box!("PrimaryExtra", portals.primary_portal_extra_command),
        text_box!("PrimaryLocation", portals.primary_portal_tie_location),
        int_box!("PrimaryHeading", portals.primary_portal_heading),
        text_box!("SecondaryExtra", portals.secondary_portal_extra_command),
        text_box!("SecondaryLocation", portals.secondary_portal_tie_location),
        int_box!("SecondaryHeading", portals.secondary_portal_heading),
        int_box!("GemLowCount", portals.portal_gem_low_count),
        TextBox {
            name: "StickyMaxDistance",
            bound: Bound::Double(read, write),
        },
        text_box!("StartupMessage", announcements.startup_message),
        int_box!("AnnounceInterval", announcements.spam_interval),
        int_box!("DefaultHeading", bot.default_heading),
        int_box!("MonsterDistance", bot.dangerous_monster_logoff_distance),
    ]
}

impl Bound {
    /// The box's text for the setting (`Value.ToString()`, invariant).
    fn text(self, v: &Values) -> String {
        match self {
            Self::Int(read, _) => read(v).get().to_string(),
            Self::Text(read, _) => read(v).get().clone(),
            // Shown invariantly, read back in the culture (as the original).
            Self::Double(read, _) => util::double_g_invariant(*read(v).get()),
        }
    }
}

/// The equipment lists of the Equipment page's tabs, then the Infinites
/// list (`Bot/Infinites/Item`).
fn id_list(which: usize) -> (Read<Vec<i32>>, Write<Vec<i32>>) {
    match which {
        0 => bound!(Vec<i32>; equipment.idle),
        1 => bound!(Vec<i32>; equipment.buffing),
        2 => bound!(Vec<i32>; equipment.crafting),
        3 => bound!(Vec<i32>; equipment.tinkering),
        _ => bound!(Vec<i32>; bot.infinite_item_ids),
    }
}

/// Which list each page's unknown-item echo names (the Crafting page says
/// `buffing`, the Infinites page `idle`, as the original's).
const UNKNOWN_LIST_NAMES: [&str; 5] = ["idle", "buffing", "buffing", "tinkering", "idle"];
/// The Infinites list's index among [`id_list`]'s.
const INFINITES: usize = 4;

/// Which log a page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    /// `messages.txt`.
    Messages,
    /// `gifts.txt`.
    Gifts,
}

impl LogKind {
    fn word(self) -> &'static str {
        match self {
            Self::Messages => "messages",
            Self::Gifts => "gifts",
        }
    }

    fn key(self, cx: &Ctx<'_>) -> String {
        let paths = cx.paths();
        match self {
            Self::Messages => paths.messages(),
            Self::Gifts => paths.gifts(),
        }
    }
}

/// Every name the main window's markup binds, with its kind.
#[must_use]
pub fn bindings() -> Vec<(String, K)> {
    let mut b: Vec<(String, K)> = Vec::new();
    tab_bindings("Tab", &MAIN_TABS, &mut b);
    tab_bindings("Eq", &EQUIPMENT_TABS, &mut b);
    tab_bindings("Bot", &BOT_TABS, &mut b);
    tab_bindings("Log", &LOG_TABS, &mut b);
    for c in checks() {
        b.push((c.name.to_owned(), K::Bool));
        b.push((format!("Set{}", c.name), K::BoolAction));
    }
    for t in text_boxes() {
        b.push((t.name.to_owned(), K::Text));
        b.push((format!("Type{}", t.name), K::TextAction));
        b.push((format!("Commit{}", t.name), K::TextAction));
    }
    for i in 0..TRACKED.len() {
        b.push((format!("Comp{i}"), K::Text));
        b.push((format!("TypeComp{i}"), K::TextAction));
        b.push((format!("CommitComp{i}"), K::TextAction));
        b.push((format!("CompIcon{i}"), K::Uint));
        b.push((format!("CompName{i}"), K::Text));
    }
    let plain: [(&str, K); 48] = [
        ("OpenIssues", K::Action),
        // Equipment.
        ("EquipIcons", K::UintList),
        ("EquipNames", K::TextList),
        ("EquipIds", K::TextList),
        ("EquipSelected", K::Int),
        ("RemoveEquip", K::IntAction),
        ("AddSelectedEquip", K::Action),
        ("AddEquippedEquip", K::Action),
        // Bot: Buff.
        ("ManaAt", K::Float),
        ("SetManaAt", K::FloatAction),
        ("ManaAtText", K::Text),
        ("StaminaAt", K::Float),
        ("SetStaminaAt", K::FloatAction),
        ("StaminaAtText", K::Text),
        ("ReloadProfiles", K::Action),
        ("ManageBuffProfiles", K::Action),
        // Bot: Portal.
        ("GemCommands", K::TextList),
        ("GemIcons", K::UintList),
        ("GemNames", K::TextList),
        ("GemHeadings", K::TextList),
        ("GemDeletes", K::UintList),
        ("GemSelected", K::Int),
        ("GemClicked", K::IntAction),
        ("RemoveGem", K::IntAction),
        ("GemCommand", K::Text),
        ("TypeGemCommand", K::TextAction),
        ("GemHeading", K::Text),
        ("TypeGemHeading", K::TextAction),
        ("AddGem", K::Action),
        // Bot: Infinites.
        ("InfiniteIcons", K::UintList),
        ("InfiniteNames", K::TextList),
        ("InfiniteIds", K::TextList),
        ("InfiniteSelected", K::Int),
        ("RemoveInfinite", K::IntAction),
        ("AddInfinite", K::Action),
        // Nav.
        ("StickyPoint", K::Text),
        ("SetStickyPoint", K::Action),
        // Announcements.
        ("NewAnnouncement", K::Text),
        ("TypeNewAnnouncement", K::TextAction),
        ("AddAnnouncement", K::Action),
        ("Announcements", K::TextList),
        ("AnnouncementSelected", K::Int),
        ("RemoveAnnouncement", K::IntAction),
        // Logs.
        ("LogTextShown", K::Bool),
        ("LogTimes", K::TextList),
        ("LogNames", K::TextList),
        ("LogTexts", K::TextList),
        ("LogSelected", K::Int),
    ];
    let more: [(&str, K); 9] = [
        ("ClearLog", K::Action),
        ("OpenLog", K::Action),
        ("LostOwners", K::TextList),
        ("LostIcons", K::UintList),
        ("LostNames", K::TextList),
        ("LostSelected", K::Int),
        ("LostClicked", K::IntAction),
        ("ScanLostItems", K::Action),
        // Config.
        ("ManageBotProfiles", K::Action),
    ];
    b.extend(
        plain
            .iter()
            .chain(more.iter())
            .map(|(n, k)| ((*n).to_owned(), *k)),
    );
    b
}

/// The main window as the client registers it: on the shelf with the
/// original's icon, closed until opened.
#[must_use]
pub fn panel_spec() -> PanelSpec {
    bind_all(
        PanelSpec::new(WINDOW_ID, TITLE, MARKUP)
            .binding_type("DoThingsBotMainWindow")
            .icon_text("DTB")
            .icon(ICON)
            .start_hidden(),
        &bindings(),
    )
}

/// The confirm popup's bindings.
pub const CONFIRM_BINDINGS: [(&str, K); 3] = [
    ("ConfirmText", K::Text),
    ("Cancel", K::Action),
    ("Confirm", K::Action),
];

/// The confirm popup as the client registers it: off the shelf, closed.
#[must_use]
pub fn confirm_panel_spec() -> PanelSpec {
    CONFIRM_BINDINGS.iter().fold(
        PanelSpec::new(CONFIRM_ID, CONFIRM_TITLE, CONFIRM_MARKUP)
            .binding_type("DoThingsBotConfirm")
            .off_shelf()
            .start_hidden(),
        |spec, (name, kind)| spec.bind_typed(name, *kind),
    )
}

/// What was typed in a box bound to a setting, and the box's text for the
/// setting when it was typed: it shows until the setting moves.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Draft {
    typed: String,
    shadow: String,
}

/// The main window's own state.
#[derive(Debug)]
pub struct MainWindow {
    panel: Panel,
    tab: usize,
    equipment_tab: usize,
    bot_tab: usize,
    log_tab: usize,
    drafts: BTreeMap<&'static str, Draft>,
    /// The low component boxes (not bound to the settings' changes, as the
    /// original's were not).
    components: Vec<String>,
    new_announcement: String,
    gem_command: String,
    gem_heading: String,
    /// The craft bot checkbox shows what it last was set to, or the portal
    /// bot's setting when that changed (the original bound it to the
    /// portal setting's `Changed` event).
    craft_box: bool,
    portals_enabled: bool,
    /// The id lists last seen, for the unknown-item check on change.
    seen_lists: Vec<Vec<i32>>,
    /// Each id list's rows as its page's last refresh left them.
    list_rows: Vec<Vec<(i32, String)>>,
    seen_revision: Option<u64>,
    messages: gifts::LogRows,
    gifts: gifts::LogRows,
    dirty: bool,
    shown_revision: Option<u64>,
    shown_lost_items: u64,
    last_redraw: Option<i64>,
}

impl MainWindow {
    /// Over its registered panel.
    #[must_use]
    pub fn new(panel: Panel) -> Self {
        Self {
            panel,
            tab: 0,
            equipment_tab: 0,
            bot_tab: 0,
            log_tab: 0,
            drafts: BTreeMap::new(),
            components: vec![String::new(); TRACKED.len()],
            new_announcement: "/s ".to_owned(),
            gem_command: String::new(),
            gem_heading: "0".to_owned(),
            craft_box: false,
            portals_enabled: false,
            seen_lists: vec![Vec::new(); INFINITES + 1],
            list_rows: vec![Vec::new(); INFINITES + 1],
            seen_revision: None,
            messages: gifts::LogRows::default(),
            gifts: gifts::LogRows::default(),
            dirty: true,
            shown_revision: None,
            shown_lost_items: 0,
            last_redraw: None,
        }
    }

    /// The panel's number.
    #[must_use]
    pub fn panel_id(&self) -> u32 {
        self.panel.id()
    }

    /// The panel.
    #[must_use]
    pub fn panel(&self) -> &Panel {
        &self.panel
    }

    /// The tab shown (an index of [`MAIN_TABS`]).
    #[must_use]
    pub fn tab(&self) -> usize {
        self.tab
    }

    /// The pages as `new MainView()` built them at login.
    pub fn login(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot) {
        self.tab = 0;
        self.equipment_tab = 0;
        self.bot_tab = 0;
        self.log_tab = 0;
        self.drafts.clear();
        self.new_announcement = "/s ".to_owned();
        self.gem_command.clear();
        "0".clone_into(&mut self.gem_heading);
        let v = &bot.shared.config.v;
        self.craft_box = *v.craft_bot.enabled.get();
        self.portals_enabled = *v.portals.enabled.get();
        with_cx(port, bot, |cx| {
            self.components = TRACKED
                .iter()
                .map(|c| c.low_warning_amount(cx).to_string())
                .collect();
            // The equipment and infinites pages drop unknown items.
            for which in 0..=INFINITES {
                self.list_rows[which] = refresh_list(cx, which);
            }
            // The Nav page: on with no spot yet takes the current one.
            let b = &cx.bot.config.v.bot;
            if *b.enable_sticky_spot.get()
                && *b.sticky_spot_ns.get() == 0.0
                && *b.sticky_spot_ew.get() == 0.0
            {
                set_sticky_point(cx);
            }
            self.messages = gifts::read_log(cx, true);
            self.gifts = gifts::read_log(cx, false);
        });
        self.remember_lists(bot);
        bot.shared.ui.gifts_changed = false;
        bot.shared.ui.messages_changed = false;
        self.dirty = true;
        self.refresh(port, bot);
    }

    fn remember_lists(&mut self, bot: &DoThingsBot) {
        let v = &bot.shared.config.v;
        self.seen_lists = (0..=INFINITES)
            .map(|w| id_list(w).0(v).get().clone())
            .collect();
        self.seen_revision = Some(bot.shared.config.revision);
    }

    /// Every tick: what the original's `Changed` handlers did whatever
    /// changed the settings, and the log pages' refresh on a new gift or
    /// message.
    pub fn watch(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot) {
        let revision = bot.shared.config.revision;
        if self.seen_revision != Some(revision) {
            let portals = *bot.shared.config.v.portals.enabled.get();
            if portals != self.portals_enabled {
                self.portals_enabled = portals;
                self.craft_box = portals;
            }
            let changed: Vec<usize> = (0..=INFINITES)
                .filter(|w| id_list(*w).0(&bot.shared.config.v).get() != &self.seen_lists[*w])
                .collect();
            if !changed.is_empty() {
                with_cx(port, bot, |cx| {
                    for which in changed {
                        self.list_rows[which] = refresh_list(cx, which);
                    }
                });
            }
            self.remember_lists(bot);
            self.dirty = true;
        }
        let ui = &mut bot.shared.ui;
        let (gifts_changed, messages_changed) = (ui.gifts_changed, ui.messages_changed);
        ui.gifts_changed = false;
        ui.messages_changed = false;
        if gifts_changed || messages_changed {
            with_cx(port, bot, |cx| {
                if gifts_changed {
                    self.gifts = gifts::read_log(cx, false);
                }
                if messages_changed {
                    self.messages = gifts::read_log(cx, true);
                }
            });
            self.dirty = true;
        }
    }

    /// A few times a second: redraws while shown, when something changed
    /// and once a second (names of items, the lost items).
    pub fn poll(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot, now: i64) {
        if !port.is_visible(&self.panel) {
            self.dirty = true;
            return;
        }
        let due = self.dirty
            || self.shown_revision != Some(bot.shared.config.revision)
            || self.shown_lost_items != bot.shared.lost_items.revision
            || self.last_redraw.is_none_or(|t| now - t >= MAIN_REDRAW_MS);
        if due {
            self.refresh(port, bot);
        }
    }

    /// One of the window's controls was used; the window is redrawn.
    pub fn act(
        &mut self,
        port: &mut dyn UiPort,
        bot: &mut DoThingsBot,
        handler: &str,
        value: &ActionValue,
    ) -> Request {
        let request = self.handle(port, bot, handler, value);
        // What the action changed is seen now, not on the next tick.
        self.watch(port, bot);
        self.refresh(port, bot);
        request
    }

    #[allow(clippy::too_many_lines)]
    fn handle(
        &mut self,
        port: &mut dyn UiPort,
        bot: &mut DoThingsBot,
        handler: &str,
        value: &ActionValue,
    ) -> Request {
        if let Some(t) = tab_of(handler, "Tab", &MAIN_TABS) {
            self.tab = t;
            return Request::None;
        }
        if let Some(t) = tab_of(handler, "Eq", &EQUIPMENT_TABS) {
            self.equipment_tab = t;
            return Request::None;
        }
        if let Some(t) = tab_of(handler, "Bot", &BOT_TABS) {
            self.bot_tab = t;
            return Request::None;
        }
        if let Some(t) = tab_of(handler, "Log", &LOG_TABS) {
            self.log_tab = t;
            return Request::None;
        }
        if let Some(name) = handler.strip_prefix("Set")
            && let Some(check) = checks().into_iter().find(|c| c.name == name)
        {
            if let Some(on) = value.as_bool() {
                self.check(port, bot, &check, on);
            }
            return Request::None;
        }
        if let Some(name) = handler.strip_prefix("Type")
            && let Some(b) = text_boxes().into_iter().find(|b| b.name == name)
        {
            let shadow = b.bound.text(&bot.shared.config.v);
            self.drafts.insert(
                b.name,
                Draft {
                    typed: text_of(value).to_owned(),
                    shadow,
                },
            );
            return Request::None;
        }
        if let Some(name) = handler.strip_prefix("Commit")
            && let Some(b) = text_boxes().into_iter().find(|b| b.name == name)
        {
            self.commit(port, bot, &b, text_of(value));
            return Request::None;
        }
        if let Some(i) = handler
            .strip_prefix("TypeComp")
            .and_then(|i| i.parse::<usize>().ok())
            && i < self.components.len()
        {
            text_of(value).clone_into(&mut self.components[i]);
            return Request::None;
        }
        if let Some(i) = handler
            .strip_prefix("CommitComp")
            .and_then(|i| i.parse::<usize>().ok())
            && i < self.components.len()
        {
            self.commit_component(port, bot, i, text_of(value));
            return Request::None;
        }
        let row = row_of(value);
        match handler {
            "OpenIssues" => with_cx(port, bot, |cx| copy_to_clipboard(cx, ISSUES_URL)),
            "RemoveEquip" => {
                if let Some(row) = row {
                    with_cx(port, bot, |cx| remove_at(cx, self.equipment_tab, row));
                }
            }
            "AddSelectedEquip" => {
                let which = self.equipment_tab;
                with_cx(port, bot, |cx| add_selected(cx, which));
            }
            "AddEquippedEquip" => {
                let which = self.equipment_tab;
                with_cx(port, bot, |cx| add_equipped(cx, which));
            }
            "SetManaAt" | "SetStaminaAt" => {
                if let ActionValue::Float(pos) = value {
                    #[allow(clippy::cast_possible_truncation)]
                    let pos = pos.round().clamp(0.0, 100.0) as i32;
                    with_cx(port, bot, |cx| {
                        if handler == "SetManaAt" {
                            set(cx, |v| &mut v.buff_bot.get_mana_at, pos);
                        } else {
                            set(cx, |v| &mut v.buff_bot.get_stamina_at, pos);
                        }
                    });
                }
            }
            "ReloadProfiles" => with_cx(port, bot, buffs::reload_profiles),
            "ManageBuffProfiles" => return Request::EditProfiles(ProfileKind::Buff),
            "ManageBotProfiles" => return Request::EditProfiles(ProfileKind::Bot),
            "RemoveGem" => {
                if let Some(row) = row {
                    with_cx(port, bot, |cx| remove_gem(cx, row));
                }
            }
            "TypeGemCommand" => text_of(value).clone_into(&mut self.gem_command),
            "TypeGemHeading" => text_of(value).clone_into(&mut self.gem_heading),
            "AddGem" => {
                let (command, heading) = (self.gem_command.clone(), self.gem_heading.clone());
                let added = with_cx(port, bot, |cx| add_gem(cx, &command, &heading));
                if added {
                    self.gem_command.clear();
                    "0".clone_into(&mut self.gem_heading);
                }
            }
            "RemoveInfinite" => {
                if let Some(row) = row {
                    with_cx(port, bot, |cx| remove_at(cx, INFINITES, row));
                }
            }
            "AddInfinite" => with_cx(port, bot, add_infinite),
            "SetStickyPoint" => with_cx(port, bot, set_sticky_point),
            "TypeNewAnnouncement" => text_of(value).clone_into(&mut self.new_announcement),
            "AddAnnouncement" => {
                let message = self.new_announcement.clone();
                with_cx(port, bot, |cx| {
                    if message.is_empty() {
                        cx.echo("Announcement message cannot be blank");
                    } else {
                        let mut list = cx.bot.config.v.announcements.messages.get().clone();
                        list.push(message);
                        set(cx, |v| &mut v.announcements.messages, list);
                    }
                });
                "/s ".clone_into(&mut self.new_announcement);
            }
            "RemoveAnnouncement" => {
                if let Some(row) = row {
                    with_cx(port, bot, |cx| {
                        let mut list = cx.bot.config.v.announcements.messages.get().clone();
                        if row < list.len() {
                            list.remove(row);
                            set(cx, |v| &mut v.announcements.messages, list);
                        } else {
                            cx.debug(&format!("Cant remove announcement at index: {row}"));
                        }
                    });
                }
            }
            "ClearLog" => {
                if let Some(kind) = self.log_kind() {
                    return Request::Confirm(kind);
                }
            }
            "OpenLog" => {
                if let Some(kind) = self.log_kind() {
                    with_cx(port, bot, |cx| {
                        let key = kind.key(cx);
                        let path = cx
                            .game
                            .storage_describe()
                            .map_or_else(|| key.clone(), |root| format!("{root}/{key}"));
                        copy_to_clipboard(cx, &path);
                    });
                }
            }
            "ScanLostItems" => with_cx(port, bot, lost_items::scan_all),
            // The rows' own clicks did nothing in the original.
            _ => {}
        }
        Request::None
    }

    /// The log a Messages or Gifts tab shows.
    fn log_kind(&self) -> Option<LogKind> {
        match self.log_tab {
            0 => Some(LogKind::Messages),
            1 => Some(LogKind::Gifts),
            _ => None,
        }
    }

    fn check(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot, check: &Check, on: bool) {
        let write = check.write;
        let name = check.name;
        if name == "CraftBotEnabled" {
            self.craft_box = on;
        }
        with_cx(port, bot, |cx| {
            set(cx, write, on);
            match name {
                // The single-family profiles come and go with it.
                "SingleBuffs" => buffs::reload_profiles(cx),
                "EnableNav" => {
                    let b = &cx.bot.config.v.bot;
                    if *b.enable_sticky_spot.get()
                        && *b.sticky_spot_ns.get() == 0.0
                        && *b.sticky_spot_ew.get() == 0.0
                    {
                        set_sticky_point(cx);
                    }
                }
                _ => {}
            }
        });
    }

    fn commit(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot, b: &TextBox, text: &str) {
        let name = b.name;
        let bound = b.bound;
        let revert = with_cx(port, bot, |cx| match bound {
            Bound::Int(read, write) => {
                let value = parse_int(text).unwrap_or(*read(&cx.bot.config.v).get());
                set(cx, write, value);
                false
            }
            Bound::Text(_, write) => {
                set(cx, write, text.to_owned());
                false
            }
            Bound::Double(_, write) => match parse_double(text) {
                Some(value) => {
                    set(cx, write, value);
                    false
                }
                None => true,
            },
        });
        if revert {
            self.drafts.remove(name);
        } else {
            // The box keeps what was typed until the setting moves.
            let shadow = self
                .drafts
                .get(name)
                .map_or_else(|| bound.text(&bot.shared.config.v), |d| d.shadow.clone());
            self.drafts.insert(
                name,
                Draft {
                    typed: text.to_owned(),
                    shadow,
                },
            );
        }
    }

    fn commit_component(
        &mut self,
        port: &mut dyn UiPort,
        bot: &mut DoThingsBot,
        i: usize,
        text: &str,
    ) {
        let component = TRACKED[i];
        let typed = text.to_owned();
        let shown = with_cx(port, bot, |cx| match parse_int(text) {
            None => {
                cx.echo(&format!("Invalid number for {}", component.name));
                component.low_warning_amount(cx).to_string()
            }
            Some(value) => {
                let Ctx { game, bot, .. } = cx;
                let crate::bot::Shared { config, log, .. } = &mut **bot;
                config.set_component_low_warning_level(*game, log, &component.config_key(), value);
                typed
            }
        });
        self.components[i] = shown;
    }

    /// The text a bound box shows: what was typed while the setting has
    /// not moved, else the setting.
    fn box_text(&mut self, name: &'static str, current: String) -> String {
        match self.drafts.get(name) {
            Some(d) if d.shadow == current => d.typed.clone(),
            Some(_) => {
                self.drafts.remove(name);
                current
            }
            None => current,
        }
    }

    /// Pushes every page's values; the panel sends only what changed.
    pub fn refresh(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot) {
        let now = port.game().now_ms();
        set_tabs(&mut self.panel, "Tab", &MAIN_TABS, self.tab);
        set_tabs(&mut self.panel, "Eq", &EQUIPMENT_TABS, self.equipment_tab);
        set_tabs(&mut self.panel, "Bot", &BOT_TABS, self.bot_tab);
        set_tabs(&mut self.panel, "Log", &LOG_TABS, self.log_tab);
        for c in checks() {
            let on = if c.name == "CraftBotEnabled" {
                self.craft_box
            } else {
                *(c.read)(&bot.shared.config.v).get()
            };
            self.panel.set(c.name, on);
        }
        for b in text_boxes() {
            let current = b.bound.text(&bot.shared.config.v);
            let text = self.box_text(b.name, current);
            self.panel.set(b.name, text);
        }
        for (i, c) in TRACKED.iter().enumerate() {
            self.panel
                .set(&format!("Comp{i}"), self.components[i].as_str());
            self.panel.set(&format!("CompIcon{i}"), full_icon(c.icon));
            self.panel.set(
                &format!("CompName{i}"),
                c.name.replace(" Taper", "").replace(" Scarab", ""),
            );
        }
        let v = &bot.shared.config.v;
        let mana = *v.buff_bot.get_mana_at.get();
        let stamina = *v.buff_bot.get_stamina_at.get();
        #[allow(clippy::cast_precision_loss)]
        let (mana_pos, stamina_pos) = (mana as f32, stamina as f32);
        self.panel.set("ManaAt", mana_pos);
        self.panel.set("ManaAtText", format!("{mana}%"));
        self.panel.set("StaminaAt", stamina_pos);
        self.panel.set("StaminaAtText", format!("{stamina}%"));
        self.panel.set("StickyPoint", sticky_text(v));
        self.panel
            .set("Announcements", v.announcements.messages.get().clone());
        self.panel.set("AnnouncementSelected", -1);
        self.panel
            .set("NewAnnouncement", self.new_announcement.as_str());
        self.panel.set("GemCommand", self.gem_command.as_str());
        self.panel.set("GemHeading", self.gem_heading.as_str());
        let gems = with_cx(port, bot, gem_rows);
        let equipment = self.list_rows[self.equipment_tab].clone();
        let infinites = self.list_rows[INFINITES].clone();
        self.set_id_rows("Equip", &equipment);
        self.set_id_rows("Infinite", &infinites);
        self.panel.set(
            "GemCommands",
            gems.iter().map(|g| g.0.clone()).collect::<Vec<_>>(),
        );
        self.panel
            .set("GemIcons", gems.iter().map(|g| g.1).collect::<Vec<_>>());
        self.panel.set(
            "GemNames",
            gems.iter().map(|g| g.2.clone()).collect::<Vec<_>>(),
        );
        self.panel.set(
            "GemHeadings",
            gems.iter().map(|g| g.3.to_string()).collect::<Vec<_>>(),
        );
        self.panel.set("GemDeletes", vec![DELETE_ICON; gems.len()]);
        self.panel.set("GemSelected", -1);
        // Logs.
        let log = match self.log_kind() {
            Some(LogKind::Messages) => Some((&self.messages, "No messages received")),
            Some(LogKind::Gifts) => Some((&self.gifts, "No gifts received")),
            None => None,
        };
        let mut lines: Vec<(String, String, String)> = match log {
            Some((log, _)) => log.rows.clone(),
            None => Vec::new(),
        };
        if let Some((log, empty)) = log
            && log.no_lines
        {
            lines.push((String::new(), String::new(), empty.to_owned()));
        }
        self.panel.set("LogTextShown", log.is_some());
        self.panel.set(
            "LogTimes",
            lines.iter().map(|l| l.0.clone()).collect::<Vec<_>>(),
        );
        self.panel.set(
            "LogNames",
            lines.iter().map(|l| l.1.clone()).collect::<Vec<_>>(),
        );
        self.panel.set(
            "LogTexts",
            lines.iter().map(|l| l.2.clone()).collect::<Vec<_>>(),
        );
        self.panel.set("LogSelected", -1);
        let lost = &bot.shared.lost_items.rows;
        self.panel.set(
            "LostOwners",
            lost.iter().map(|r| r.player.clone()).collect::<Vec<_>>(),
        );
        self.panel.set(
            "LostIcons",
            lost.iter().map(|r| full_icon(r.icon)).collect::<Vec<_>>(),
        );
        self.panel.set(
            "LostNames",
            lost.iter().map(|r| r.name.clone()).collect::<Vec<_>>(),
        );
        self.panel.set("LostSelected", -1);
        port.flush(&mut self.panel);
        self.dirty = false;
        self.shown_revision = Some(bot.shared.config.revision);
        self.shown_lost_items = bot.shared.lost_items.revision;
        self.last_redraw = Some(now);
    }

    fn set_id_rows(&mut self, prefix: &str, rows: &[(i32, String)]) {
        self.panel.set(
            &format!("{prefix}Icons"),
            rows.iter().map(|r| to_sdk_id(r.0)).collect::<Vec<_>>(),
        );
        self.panel.set(
            &format!("{prefix}Names"),
            rows.iter().map(|r| r.1.clone()).collect::<Vec<_>>(),
        );
        self.panel.set(
            &format!("{prefix}Ids"),
            rows.iter().map(|r| r.0.to_string()).collect::<Vec<_>>(),
        );
        self.panel.set(&format!("{prefix}Selected"), -1);
    }
}

/// The Nav page's sticky point text:
/// `{round(|NS|,2)}{N|S}, {round(|EW|,2)}{E|W}`.
#[must_use]
pub fn sticky_text(v: &Values) -> String {
    let ns = *v.bot.sticky_spot_ns.get();
    let ew = *v.bot.sticky_spot_ew.get();
    format!(
        "{}{}, {}{}",
        util::double_g(util::round_digits(ns.abs(), 2)),
        if ns > 0.0 { "N" } else { "S" },
        util::double_g(util::round_digits(ew.abs(), 2)),
        if ew > 0.0 { "E" } else { "W" }
    )
}

/// `UINavSetStickyPoint_Hit`: the character's coordinates.
fn set_sticky_point(cx: &mut Ctx<'_>) {
    let Some(p) = cx.game.position() else {
        cx.exception(
            "NavPage.SetStickyPoint",
            "Object reference not set to an instance of an object.",
        );
        return;
    };
    set(cx, |v| &mut v.bot.sticky_spot_ns, p.north_south);
    set(cx, |v| &mut v.bot.sticky_spot_ew, p.east_west);
}

/// Copies a log file's path or the issues address (the original opened
/// them) and says so.
fn copy_to_clipboard(cx: &mut Ctx<'_>, text: &str) {
    cx.game.set_clipboard(text);
    cx.echo(&format!("Copied to the clipboard: {text}"));
}

/// The portal gem list: command, gem icon, gem name, heading.
fn gem_rows(cx: &mut Ctx<'_>) -> Vec<(String, u32, String, i32)> {
    match cx.bot.config.portal_gem_commands() {
        Ok(commands) => commands
            .into_iter()
            .map(|(command, gem)| (command, full_icon(gem.icon), gem.name, gem.heading))
            .collect(),
        Err(e) => {
            cx.exception("PortalsPage.RefreshPortalGemsList", &e);
            Vec::new()
        }
    }
}

/// The pages' `Refresh…List`: the rows of an id list, each known object's
/// id and display name. An unknown id is removed from the setting with an
/// echo, and the removal's save raised the setting's `Changed`, which ran
/// the refresh again inside the first: the inner run clears the rows and
/// lists the shortened list, then the outer run goes on at its next index
/// over that list, adding its rows again (`[unknown, B, C]` lists B, C,
/// C).
fn refresh_list(cx: &mut Ctx<'_>, which: usize) -> Vec<(i32, String)> {
    let mut rows = Vec::new();
    refresh_into(cx, which, &mut rows);
    rows
}

fn refresh_into(cx: &mut Ctx<'_>, which: usize, rows: &mut Vec<(i32, String)>) {
    let (read, write) = id_list(which);
    rows.clear();
    let mut index = 0;
    loop {
        let mut list = read(&cx.bot.config.v).get().clone();
        let Some(&id) = list.get(index) else {
            return;
        };
        if let Some(object) = cx.game.object(id) {
            rows.push((id, util::display_name(&object)));
        } else {
            cx.echo(&format!(
                "Removing unknown item from {} equipment list: {id}",
                UNKNOWN_LIST_NAMES[which]
            ));
            list.remove(index);
            set(cx, write, list);
            refresh_into(cx, which, rows);
        }
        index += 1;
    }
}

/// A list row clicked: removed.
fn remove_at(cx: &mut Ctx<'_>, which: usize, row: usize) {
    let (read, write) = id_list(which);
    let mut list = read(&cx.bot.config.v).get().clone();
    if row < list.len() {
        list.remove(row);
        set(cx, write, list);
    }
}

/// `Add Selected`: the selection's id appended (no checks).
fn add_selected(cx: &mut Ctx<'_>, which: usize) {
    let selected = cx.game.selection().and_then(|id| cx.game.object(id));
    let Some(object) = selected else {
        cx.exception(
            "EquipmentPage.AddSelected",
            "Object reference not set to an instance of an object.",
        );
        return;
    };
    let (read, write) = id_list(which);
    let mut list = read(&cx.bot.config.v).get().clone();
    list.push(object.id);
    set(cx, write, list);
}

/// `Add Equipped`: the list becomes every inventory item without a pack
/// slot (wielded or worn).
fn add_equipped(cx: &mut Ctx<'_>, which: usize) {
    let mut list = Vec::new();
    for item in cx.game.inventory() {
        if item.long(LongKey::Slot, -1) == -1 {
            list.push(item.id);
            cx.echo(&format!("Adding: {}", item.name));
        }
    }
    set(cx, id_list(which).1, list);
}

/// `Add Selected Item` on the Infinites page.
fn add_infinite(cx: &mut Ctx<'_>) {
    let selected = cx.game.selection().and_then(|id| cx.game.object(id));
    let Some(object) = selected else {
        cx.exception(
            "InfinitesPage.AddSelected",
            "Object reference not set to an instance of an object.",
        );
        return;
    };
    if !VALID_INFINITES.contains(&object.name.as_str()) {
        cx.echo(&format!(
            "Error: Invalid item. Supported items are: {}",
            VALID_INFINITES.join(", ")
        ));
        return;
    }
    let mut list = cx.bot.config.v.bot.infinite_item_ids.get().clone();
    list.push(object.id);
    set(cx, |v| &mut v.bot.infinite_item_ids, list);
}

/// A portal gem row's delete icon: that entry of the setting removed (by
/// its row, as the original, even when the list skipped an entry).
fn remove_gem(cx: &mut Ctx<'_>, row: usize) {
    let mut list = cx.bot.config.v.portals.portal_gems.get().clone();
    if row < list.len() {
        list.remove(row);
        set(cx, |v| &mut v.portals.portal_gems, list);
    }
}

/// `Add Selected Gem`: true when the gem was added.
fn add_gem(cx: &mut Ctx<'_>, command: &str, heading: &str) -> bool {
    let command = command.trim().replace('|', "");
    let heading = match parse_int(heading.trim()) {
        Some(h) if (0..=360).contains(&h) => h,
        _ => {
            cx.echo("Invalid heading, must be between 0 and 360");
            return false;
        }
    };
    if command.is_empty() {
        cx.echo(
            "You must enter something in the command textbox. This is what the user needs to tell you in order for you to use the gem you want to add.",
        );
        return false;
    }
    if command.contains(' ') {
        cx.echo("Commands must not contain spaces");
        return false;
    }
    let Some(selected) = cx.game.selection().filter(|id| *id != 0) else {
        cx.echo("No item is currently selected.");
        return false;
    };
    let Some(object) = cx.game.object(selected) else {
        cx.echo("Something went wrong, couldn't find selected item.");
        return false;
    };
    let mut list = cx.bot.config.v.portals.portal_gems.get().clone();
    list.push(format!(
        "{command}|{}|{heading}|{}",
        object.name, object.icon
    ));
    set(cx, |v| &mut v.portals.portal_gems, list);
    true
}

/// The confirm popup (`confirmView.xml`): clearing a log file.
#[derive(Debug)]
pub struct ConfirmWindow {
    panel: Panel,
    open: Option<LogKind>,
}

impl ConfirmWindow {
    /// Over its registered panel.
    #[must_use]
    pub fn new(panel: Panel) -> Self {
        Self { panel, open: None }
    }

    /// The panel's number.
    #[must_use]
    pub fn panel_id(&self) -> u32 {
        self.panel.id()
    }

    /// The log it asks about, while open.
    #[must_use]
    pub fn asking(&self) -> Option<LogKind> {
        self.open
    }

    /// Opens over the main window (once: a second click while it is open
    /// does nothing).
    pub fn open(&mut self, port: &mut dyn UiPort, kind: LogKind, owner: &Panel) {
        if self.open.is_some() {
            return;
        }
        self.open = Some(kind);
        self.panel.set(
            "ConfirmText",
            format!(
                "Are you sure you want to clear the {} log file?  This action cannot be undone.",
                kind.word()
            ),
        );
        port.flush(&mut self.panel);
        port.show_modal(&self.panel, owner);
    }

    /// Closes.
    pub fn close(&mut self, port: &mut dyn UiPort) {
        self.open = None;
        port.show(&self.panel, false);
    }

    /// Cancel or Confirm.
    pub fn act(
        &mut self,
        port: &mut dyn UiPort,
        bot: &mut DoThingsBot,
        handler: &str,
        main: &mut MainWindow,
    ) -> Request {
        let Some(kind) = self.open else {
            return Request::CloseConfirm;
        };
        if handler == "Confirm" {
            self.open = None;
            port.show(&self.panel, false);
            with_cx(port, bot, |cx| {
                let key = kind.key(cx);
                if let Err(e) = cx.game.storage_write(&key, b"") {
                    cx.exception("File.WriteAllText", &e);
                }
                let rows = gifts::read_log(cx, kind == LogKind::Messages);
                match kind {
                    LogKind::Messages => main.messages = rows,
                    LogKind::Gifts => main.gifts = rows,
                }
                cx.echo(match kind {
                    LogKind::Messages => "Messages log file has been cleared.",
                    LogKind::Gifts => "Gifts log file has been cleared.",
                });
            });
            main.dirty = true;
            return Request::None;
        }
        Request::CloseConfirm
    }
}
