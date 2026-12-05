//! The buff profile manager (§7.2, `markup/profiles.xml`): DoThingsBot's
//! `ProfileManagerView`, in buff mode (the customers' profiles,
//! `Resources/BuffProfiles/`) or bot mode (the bot's own, `BotProfiles/`).
//!
//! The profiles themselves are slice B1's ([`crate::buffs`]); the window
//! reads them through [`ProfileSource`], which the plugin connects. Until
//! then [`NoProfiles`] answers that there are none.
//!
//! Its two lists keep the original's row operations (rows inserted where
//! the original inserted them), quirks included: a family moved back to
//! the left list is shown only if some row there sorts after it.

use std::cmp::Ordering;

use openac_plugin::ui::{ActionValue, Panel, PanelSpec, TypedBindingKind as K};
use openac_plugin_compat::text::collation;

use super::{UiPort, bind_all, index, row_of, text_of, with_cx};
use crate::bot::{Ctx, DoThingsBot};
use crate::spells::Family;
use crate::{buffs, storage};

/// The window's markup.
pub const MARKUP: &str = include_str!("../../markup/profiles.xml");
/// Its id.
pub const WINDOW_ID: &str = "profiles";
/// Its title.
pub const TITLE: &str = "DoThingsBot: Buff Profile Manager";

/// A profile row's icon.
pub const PROFILE_ICON: u32 = 0x0600_16CB;
/// The up arrow.
pub const UP_ICON: u32 = 100_673_788;
/// The down arrow.
pub const DOWN_ICON: u32 = 100_673_789;
/// An arrow that cannot move the row (first row's up, last row's down).
pub const NO_ARROW_ICON: u32 = 100_677_592;

/// The bot profiles bot mode edits (not `crafting`, as the original).
pub const BOT_PROFILES: [&str; 3] = ["buff", "idle", "tinker"];

/// Which profiles the window edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// The customers' buff profiles.
    #[default]
    Buff,
    /// The bot's own profiles.
    Bot,
}

/// A profile as the window reads it (`BuffProfile`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProfileInfo {
    /// Its name (the file name without `.xml`).
    pub name: String,
    /// `familyIds`: its families with the included profiles' resolved.
    pub families: Vec<Family>,
    /// `directFamilyIds`: the families its own file lists, in order.
    pub direct_families: Vec<Family>,
    /// `includedProfiles`: the included profiles by their position among
    /// the file's entries, in position order.
    pub includes: Vec<(usize, String)>,
    /// Its aliases.
    pub aliases: Vec<String>,
}

/// `Spells.GetExampleSpellByClass`: the family's lowest spell, as the
/// window shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleSpell {
    /// Its icon (a full image id).
    pub icon: u32,
    /// Its school's name (`Creature Enchantment`, `Item Enchantment`,
    /// `Life Magic`, `War Magic`, …).
    pub school: String,
}

/// What the profile manager needs from the buffing slice.
pub trait ProfileSource {
    /// Every spell family (`SpellClass`), in declaration order, with its
    /// enum name (`HEAVY_WEAPON_MASTERY`).
    fn families(&self) -> Vec<(Family, String)>;
    /// The family's example spell; none when the client knows no spell of
    /// it.
    fn example_spell(&self, cx: &mut Ctx<'_>, family: Family) -> Option<ExampleSpell>;
    /// The loaded profiles' names that are not auto-generated singles
    /// (`Buffs.profiles.Keys`), in load order.
    fn profile_names(&self, cx: &mut Ctx<'_>) -> Vec<String>;
    /// `Buffs.GetProfile(name)`: a loaded profile by name or alias.
    fn profile(&self, cx: &mut Ctx<'_>, name: &str) -> Option<ProfileInfo>;
    /// `Buffs.GetBotProfile(name)`: a bot profile read from its file.
    fn bot_profile(&self, cx: &mut Ctx<'_>, name: &str) -> Option<ProfileInfo>;
}

/// The source before the buffing slice is connected: no families, no
/// profiles.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoProfiles;

impl ProfileSource for NoProfiles {
    fn families(&self) -> Vec<(Family, String)> {
        Vec::new()
    }

    fn example_spell(&self, _: &mut Ctx<'_>, _: Family) -> Option<ExampleSpell> {
        None
    }

    fn profile_names(&self, _: &mut Ctx<'_>) -> Vec<String> {
        Vec::new()
    }

    fn profile(&self, _: &mut Ctx<'_>, _: &str) -> Option<ProfileInfo> {
        None
    }

    fn bot_profile(&self, _: &mut Ctx<'_>, _: &str) -> Option<ProfileInfo> {
        None
    }
}

/// `FriendlyName`: the enum name's words, each capitalized
/// (`HEAVY_WEAPON_MASTERY` → `Heavy Weapon Mastery`).
#[must_use]
pub fn friendly_name(enum_name: &str) -> String {
    enum_name
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                format!("{first}{}", chars.as_str().to_lowercase())
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `UnFriendlyName`: spaces to `_`, upper case.
#[must_use]
pub fn unfriendly_name(name: &str) -> String {
    name.replace(' ', "_").to_uppercase()
}

/// `a.ToLower().CompareTo(b.ToLower())`.
fn compare_lower(a: &str, b: &str) -> Ordering {
    collation::compare(&a.to_lowercase(), &b.to_lowercase())
}

/// Every name the markup binds, with its kind.
pub const BINDINGS: [(&str, K); 31] = [
    ("Profiles", K::TextList),
    ("Profile", K::Text),
    ("EditProfile", K::TextAction),
    ("BuffMode", K::Bool),
    ("NewName", K::Text),
    ("TypeNewName", K::TextAction),
    ("AddNew", K::Action),
    ("Aliases", K::Text),
    ("TypeAliases", K::TextAction),
    ("AvailableIcons", K::UintList),
    ("AvailableNames", K::TextList),
    ("AvailableSelected", K::Int),
    ("PickAvailable", K::IntAction),
    ("MoveLabel", K::Text),
    ("Move", K::Action),
    ("ProfileIcons", K::UintList),
    ("ProfileNames", K::TextList),
    ("ProfileUps", K::UintList),
    ("ProfileDowns", K::UintList),
    ("ProfileSelected", K::Int),
    ("PickProfile", K::IntAction),
    ("MoveUp", K::IntAction),
    ("MoveDown", K::IntAction),
    ("ShowProfiles", K::Bool),
    ("SetShowProfiles", K::BoolAction),
    ("ShowCreature", K::Bool),
    ("SetShowCreature", K::BoolAction),
    ("ShowItem", K::Bool),
    ("SetShowItem", K::BoolAction),
    ("ShowLife", K::Bool),
    ("SetShowLife", K::BoolAction),
];

/// The extra binding: the save button.
pub const SAVE: (&str, K) = ("Save", K::Action);

/// The window as the client registers it: off the shelf, closed (the Bot
/// and Config pages' buttons open it).
#[must_use]
pub fn panel_spec() -> PanelSpec {
    let mut all: Vec<(String, K)> = BINDINGS
        .iter()
        .map(|(n, k)| ((*n).to_owned(), *k))
        .collect();
    all.push((SAVE.0.to_owned(), SAVE.1));
    bind_all(
        PanelSpec::new(WINDOW_ID, TITLE, MARKUP)
            .binding_type("DoThingsBotProfileManager")
            .off_shelf()
            .start_hidden(),
        &all,
    )
}

/// A row of either list: icon, name, family id (`-1` for a profile).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileRow {
    /// Its icon.
    pub icon: u32,
    /// Its name (a family's friendly name, or a profile's).
    pub name: String,
    /// The family, or `-1` for an included profile.
    pub id: Family,
}

/// The profile manager's own state.
#[derive(Debug)]
pub struct ProfilesWindow {
    panel: Panel,
    mode: Mode,
    names: Vec<String>,
    current: String,
    available: Vec<ProfileRow>,
    rows: Vec<ProfileRow>,
    selected_available: i32,
    selected_profile: i32,
    families: Vec<Family>,
    includes: Vec<String>,
    aliases: String,
    new_name: String,
    /// Profiles, Creature, Item, Life.
    filters: [bool; 4],
}

/// A selection index as a list index.
fn at(selected: i32) -> Option<usize> {
    usize::try_from(selected).ok()
}

impl ProfilesWindow {
    /// Over its registered panel.
    #[must_use]
    pub fn new(panel: Panel) -> Self {
        Self {
            panel,
            mode: Mode::Buff,
            names: Vec::new(),
            current: String::new(),
            available: Vec::new(),
            rows: Vec::new(),
            selected_available: 0,
            selected_profile: -1,
            families: Vec::new(),
            includes: Vec::new(),
            aliases: String::new(),
            new_name: String::new(),
            filters: [true; 4],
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

    /// The mode.
    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The left list.
    #[must_use]
    pub fn available(&self) -> &[ProfileRow] {
        &self.available
    }

    /// The right list.
    #[must_use]
    pub fn rows(&self) -> &[ProfileRow] {
        &self.rows
    }

    /// A new view at login: buff mode, the profiles listed.
    pub fn login(
        &mut self,
        port: &mut dyn UiPort,
        bot: &mut DoThingsBot,
        source: &dyn ProfileSource,
    ) {
        *self = Self::new(self.panel.clone());
        with_cx(port, bot, |cx| self.reload_profiles(cx, source));
        self.push(port);
    }

    /// `EditBuffProfiles` / `EditBotProfiles`: shown, in that mode.
    pub fn edit(
        &mut self,
        port: &mut dyn UiPort,
        bot: &mut DoThingsBot,
        source: &dyn ProfileSource,
        mode: Mode,
    ) {
        self.mode = mode;
        with_cx(port, bot, |cx| self.reload_profiles(cx, source));
        self.push(port);
        port.show(&self.panel, true);
    }

    /// One of the window's controls was used.
    pub fn act(
        &mut self,
        port: &mut dyn UiPort,
        bot: &mut DoThingsBot,
        source: &dyn ProfileSource,
        handler: &str,
        value: &ActionValue,
    ) {
        let row = row_of(value);
        with_cx(port, bot, |cx| match handler {
            "EditProfile" => {
                text_of(value).clone_into(&mut self.current);
                let name = self.current.clone();
                self.load_profile(cx, source, &name, false);
            }
            "TypeNewName" => text_of(value).clone_into(&mut self.new_name),
            "AddNew" => self.add_new(cx, source),
            "TypeAliases" => text_of(value).clone_into(&mut self.aliases),
            "PickAvailable" => {
                if let Some(row) = row.filter(|r| *r < self.available.len()) {
                    self.selected_available = index(row);
                    self.selected_profile = -1;
                    self.fix_list_display();
                }
            }
            "PickProfile" | "MoveUp" | "MoveDown" => {
                if let Some(row) = row.filter(|r| *r < self.rows.len()) {
                    self.pick_profile(row, handler);
                }
            }
            "Move" => self.move_selection(cx, source),
            "SetShowProfiles" | "SetShowCreature" | "SetShowItem" | "SetShowLife" => {
                if let Some(on) = value.as_bool() {
                    let i = match handler {
                        "SetShowProfiles" => 0,
                        "SetShowCreature" => 1,
                        "SetShowItem" => 2,
                        _ => 3,
                    };
                    self.filters[i] = on;
                    self.redraw_available_list(cx, source);
                }
            }
            "Save" => self.save(cx, source),
            _ => {}
        });
        self.push(port);
    }

    fn family_name(source: &dyn ProfileSource, family: Family) -> String {
        source
            .families()
            .into_iter()
            .find(|(f, _)| *f == family)
            .map_or_else(|| family.to_string(), |(_, name)| friendly_name(&name))
    }

    fn family_row(cx: &mut Ctx<'_>, source: &dyn ProfileSource, family: Family) -> ProfileRow {
        ProfileRow {
            icon: source.example_spell(cx, family).map_or(0, |s| s.icon),
            name: Self::family_name(source, family),
            id: family,
        }
    }

    fn profile_row(name: &str) -> ProfileRow {
        ProfileRow {
            icon: PROFILE_ICON,
            name: name.to_owned(),
            id: -1,
        }
    }

    /// `ReloadProfiles`.
    fn reload_profiles(&mut self, cx: &mut Ctx<'_>, source: &dyn ProfileSource) {
        self.rows.clear();
        self.available.clear();
        self.names.clear();
        if self.selected_available != -1 {
            self.selected_available = 0;
        }
        if self.selected_profile != -1 {
            self.selected_profile = 0;
        }
        self.aliases.clear();
        // `LoadProfileList`.
        let first = match self.mode {
            Mode::Buff => {
                self.names = source.profile_names(cx);
                self.names.first().cloned().unwrap_or_default()
            }
            Mode::Bot => {
                self.names = BOT_PROFILES.iter().map(|s| (*s).to_owned()).collect();
                BOT_PROFILES[0].to_owned()
            }
        };
        self.current.clone_from(&first);
        self.load_profile(cx, source, &first, false);
        self.fix_list_display();
    }

    /// `LoadProfile(name, isNew)`.
    fn load_profile(
        &mut self,
        cx: &mut Ctx<'_>,
        source: &dyn ProfileSource,
        name: &str,
        is_new: bool,
    ) {
        if name.is_empty() {
            // The original reloaded the list, which loads its first entry:
            // with no profiles at all that is nothing more.
            return;
        }
        self.rows.clear();
        self.available.clear();
        if self.selected_available != -1 {
            self.selected_available = 0;
        }
        if self.selected_profile != -1 {
            self.selected_profile = 0;
        }
        self.families.clear();
        self.includes.clear();
        if is_new {
            self.aliases.clear();
        } else {
            let profile = match self.mode {
                Mode::Buff => source.profile(cx, name),
                Mode::Bot => source.bot_profile(cx, name),
            };
            let Some(profile) = profile else {
                cx.exception(
                    "ProfileManagerView.LoadProfile",
                    "Object reference not set to an instance of an object.",
                );
                return;
            };
            self.includes = profile.includes.iter().map(|(_, n)| n.clone()).collect();
            self.families.clone_from(&profile.direct_families);
            let include_at = |i: usize| {
                profile
                    .includes
                    .iter()
                    .find(|(at, _)| *at == i)
                    .map(|(_, n)| n.clone())
            };
            let mut i = 0;
            for family in profile.direct_families.clone() {
                while let Some(include) = include_at(i) {
                    self.rows.push(Self::profile_row(&include));
                    i += 1;
                }
                self.rows.push(Self::family_row(cx, source, family));
                i += 1;
            }
            while let Some(include) = include_at(i) {
                self.rows.push(Self::profile_row(&include));
                i += 1;
            }
            self.aliases = profile.aliases.join(" ");
        }
        self.redraw_available_list(cx, source);
        self.fix_list_display();
    }

    /// `RedrawAvailableList`: every family with an example spell (school
    /// filters) and, in buff mode, every profile, sorted, without what the
    /// profile has (and the families of the profiles it includes).
    fn redraw_available_list(&mut self, cx: &mut Ctx<'_>, source: &dyn ProfileSource) {
        let mut items: Vec<(String, Family)> =
            source.families().into_iter().map(|(f, n)| (n, f)).collect();
        if self.mode == Mode::Buff {
            for name in source.profile_names(cx) {
                if !items.iter().any(|(k, _)| *k == name) {
                    items.push((name, -1));
                }
            }
        }
        self.available.clear();
        items.sort_by(|a, b| compare_lower(&a.0, &b.0));
        let mut listed: Vec<String> = Vec::new();
        for row in self.rows.clone() {
            listed.push(row.name.clone());
            if row.id == -1
                && let Some(profile) = source.profile(cx, &row.name)
            {
                for family in profile.families {
                    listed.push(Self::family_name(source, family));
                }
            }
        }
        for (key, id) in items {
            let (name, icon) = if id == -1 {
                if !self.filters[0] {
                    continue;
                }
                (key, PROFILE_ICON)
            } else {
                let Some(spell) = source.example_spell(cx, id) else {
                    continue;
                };
                let hidden = match spell.school.as_str() {
                    "Creature Enchantment" => !self.filters[1],
                    "Item Enchantment" => !self.filters[2],
                    "Life Magic" => !self.filters[3],
                    _ => false,
                };
                if hidden {
                    continue;
                }
                (friendly_name(&key), spell.icon)
            };
            if !listed.contains(&name) {
                listed.push(name.clone());
                self.available.push(ProfileRow { icon, name, id });
            }
        }
    }

    /// `FixListDisplay`: one selection at a time.
    fn fix_list_display(&mut self) {
        if self.selected_profile >= 0 && self.selected_available >= 0 {
            self.selected_profile = -1;
        }
    }

    /// A click on the right list: selects the row; an arrow moves it.
    fn pick_profile(&mut self, row: usize, handler: &str) {
        self.selected_profile = index(row);
        let count = self.rows.len();
        if handler == "MoveUp" && row > 0 {
            self.rows.swap(row - 1, row);
            self.selected_profile = index(row - 1);
        }
        if handler == "MoveDown" && row + 1 != count {
            self.rows.swap(row, row + 1);
            self.selected_profile = index(row + 1);
        }
        self.selected_available = -1;
        self.fix_list_display();
    }

    /// The middle button: the selected row moves to the other list.
    fn move_selection(&mut self, cx: &mut Ctx<'_>, source: &dyn ProfileSource) {
        if let Some(selected) = at(self.selected_profile).filter(|r| *r < self.rows.len()) {
            self.selected_available = 0;
            let row = self.rows[selected].clone();
            if row.id == -1 {
                self.includes.retain(|n| *n != row.name);
                let place = self
                    .available
                    .iter()
                    .position(|r| compare_lower(&row.name, &r.name) == Ordering::Less);
                match place {
                    Some(i) => {
                        self.available.insert(i, Self::profile_row(&row.name));
                        self.selected_available = index(i);
                    }
                    None => {
                        self.available.push(Self::profile_row(&row.name));
                        self.selected_available = index(self.available.len() - 1);
                    }
                }
                self.rows.remove(selected);
                self.selected_profile = -1;
                self.redraw_available_list(cx, source);
                self.fix_list_display();
                return;
            }
            if let Some(i) = self.families.iter().position(|f| *f == row.id) {
                self.families.remove(i);
            }
            self.rows.remove(selected);
            self.selected_available = 0;
            self.selected_profile = -1;
            let name = Self::family_name(source, row.id);
            let place = self.available.iter().position(|r| {
                compare_lower(&name, &Self::family_name(source, r.id)) == Ordering::Less
            });
            // Only placed before a row that sorts after it (else it is not
            // listed until the list is redrawn), as the original.
            if let Some(i) = place {
                self.available
                    .insert(i, Self::family_row(cx, source, row.id));
                self.selected_available = index(i);
            }
            self.fix_list_display();
            return;
        }
        let Some(selected) = at(self.selected_available).filter(|r| *r < self.available.len())
        else {
            return;
        };
        let row = self.available[selected].clone();
        if row.id == 0 {
            return;
        }
        if row.id == -1 {
            self.includes.push(row.name.clone());
            self.rows.push(Self::profile_row(&row.name));
            self.available.remove(selected);
            self.selected_available = -1;
            self.selected_profile = index(self.rows.len() - 1);
            self.redraw_available_list(cx, source);
            self.fix_list_display();
            return;
        }
        self.families.push(row.id);
        self.rows.push(Self::family_row(cx, source, row.id));
        self.available.remove(selected);
        self.selected_available = -1;
        self.selected_profile = index(self.rows.len() - 1);
        self.fix_list_display();
    }

    /// `Go`: a new, empty profile.
    fn add_new(&mut self, cx: &mut Ctx<'_>, source: &dyn ProfileSource) {
        let name = self.new_name.clone();
        if name.is_empty() {
            cx.echo("Profile name cannot be blank.");
            return;
        }
        if name.contains(' ') {
            cx.echo("Profile name cannot contain spaces.");
            return;
        }
        self.names.push(name.clone());
        self.current.clone_from(&name);
        cx.echo(&format!("Creating new profile: {name}"));
        self.load_profile(cx, source, &name, true);
    }

    /// `Save Profile`: the file written, the profiles reloaded.
    fn save(&mut self, cx: &mut Ctx<'_>, source: &dyn ProfileSource) {
        let name = self.current.clone();
        if name.is_empty() {
            return;
        }
        let mut contents = format!("<profile name=\"{name}\" aliases=\"{}\">\n", self.aliases);
        let mut listed: Vec<String> = Vec::new();
        for row in &self.rows {
            if row.id == -1 {
                let Some(profile) = source.profile(cx, &row.name) else {
                    cx.exception(
                        "ProfileManagerView.SaveProfile",
                        "The given key was not present in the dictionary.",
                    );
                    return;
                };
                contents.push_str(&format!(" <spell profile=\"{}\" />\n", profile.name));
            } else if !listed.contains(&row.name) {
                listed.push(row.name.clone());
                contents.push_str(&format!(
                    " <spell family=\"{}\" />\n",
                    unfriendly_name(&row.name)
                ));
            }
        }
        contents.push_str("</profile>");
        let folder = match self.mode {
            Mode::Buff => "BuffProfiles",
            Mode::Bot => "BotProfiles",
        };
        let path = format!("{folder}/{name}.xml");
        if let Err(e) = storage::write_resource(cx.game, &path, contents.as_bytes()) {
            cx.exception("File.WriteAllText", &e);
            return;
        }
        cx.echo(&format!("Saved profile: {name}"));
        buffs::load_profiles(cx);
    }

    /// Pushes what the window shows.
    fn push(&mut self, port: &mut dyn UiPort) {
        let p = &mut self.panel;
        p.set("Profiles", self.names.clone());
        p.set("Profile", self.current.as_str());
        p.set("BuffMode", self.mode == Mode::Buff);
        p.set("NewName", self.new_name.as_str());
        p.set("Aliases", self.aliases.as_str());
        let marked = |rows: &[ProfileRow], selected: i32| -> Vec<String> {
            rows.iter()
                .enumerate()
                .map(|(i, r)| {
                    if index(i) == selected {
                        format!("> {}", r.name)
                    } else {
                        r.name.clone()
                    }
                })
                .collect()
        };
        p.set(
            "AvailableIcons",
            self.available.iter().map(|r| r.icon).collect::<Vec<_>>(),
        );
        p.set(
            "AvailableNames",
            marked(&self.available, self.selected_available),
        );
        p.set("AvailableSelected", -1);
        p.set(
            "MoveLabel",
            if self.selected_available >= 0 {
                ">>>"
            } else {
                "<<<"
            },
        );
        let count = self.rows.len();
        p.set(
            "ProfileIcons",
            self.rows.iter().map(|r| r.icon).collect::<Vec<_>>(),
        );
        p.set("ProfileNames", marked(&self.rows, self.selected_profile));
        p.set(
            "ProfileUps",
            (0..count)
                .map(|i| if i == 0 { NO_ARROW_ICON } else { UP_ICON })
                .collect::<Vec<_>>(),
        );
        p.set(
            "ProfileDowns",
            (0..count)
                .map(|i| {
                    if i + 1 == count {
                        NO_ARROW_ICON
                    } else {
                        DOWN_ICON
                    }
                })
                .collect::<Vec<_>>(),
        );
        p.set("ProfileSelected", -1);
        p.set("ShowProfiles", self.filters[0]);
        p.set("ShowCreature", self.filters[1]);
        p.set("ShowItem", self.filters[2]);
        p.set("ShowLife", self.filters[3]);
        port.flush(&mut self.panel);
    }
}
