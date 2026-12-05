//! The buff profile manager (§7.2, `markup/profiles.xml`): DoThingsBot's
//! `ProfileManagerView`, in buff mode (the customers' profiles,
//! `Resources/BuffProfiles/`) or bot mode (the bot's own, `BotProfiles/`).
//!
//! What is listed, in which order, and what a save writes are the buffing
//! slice's ([`crate::buffs::editor`]); the window keeps the selection (one
//! row of one list, shown with a `> ` prefix, the middle button pointing
//! from it), the filter boxes and the text boxes.

use openac_plugin::ui::{ActionValue, Panel, PanelSpec, TypedBindingKind as K};

use super::{UiPort, bind_all, index, row_of, text_of, with_cx};
use crate::bot::{Ctx, DoThingsBot};
use crate::buffs::ProfileKind;
use crate::buffs::editor::{
    self, ARROW_DISABLED_ICON, ARROW_DOWN_ICON, ARROW_UP_ICON, AvailableEntry, EditableProfile,
    Filters,
};

/// The window's markup.
pub const MARKUP: &str = include_str!("../../markup/profiles.xml");
/// Its id.
pub const WINDOW_ID: &str = "profiles";
/// Its title.
pub const TITLE: &str = "DoThingsBot: Buff Profile Manager";

/// Every name the markup binds, with its kind.
pub const BINDINGS: [(&str, K); 32] = [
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
    ("Save", K::Action),
];

/// The window as the client registers it: off the shelf, closed (the Bot
/// and Config pages' buttons open it).
#[must_use]
pub fn panel_spec() -> PanelSpec {
    let all: Vec<(String, K)> = BINDINGS
        .iter()
        .map(|(n, k)| ((*n).to_owned(), *k))
        .collect();
    bind_all(
        PanelSpec::new(WINDOW_ID, TITLE, MARKUP)
            .binding_type("DoThingsBotProfileManager")
            .off_shelf()
            .start_hidden(),
        &all,
    )
}

/// A selection index as a list index.
fn at(selected: i32) -> Option<usize> {
    usize::try_from(selected).ok()
}

/// The profile manager's own state.
#[derive(Debug)]
pub struct ProfilesWindow {
    panel: Panel,
    kind: ProfileKind,
    names: Vec<String>,
    profile: Option<EditableProfile>,
    available: Vec<AvailableEntry>,
    /// The right list's icons (computed when the rows change).
    icons: Vec<u32>,
    selected_available: i32,
    selected_profile: i32,
    new_name: String,
    filters: Filters,
}

impl ProfilesWindow {
    /// Over its registered panel.
    #[must_use]
    pub fn new(panel: Panel) -> Self {
        Self {
            panel,
            kind: ProfileKind::Buff,
            names: Vec::new(),
            profile: None,
            available: Vec::new(),
            icons: Vec::new(),
            selected_available: 0,
            selected_profile: -1,
            new_name: String::new(),
            filters: Filters::default(),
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
    pub fn kind(&self) -> ProfileKind {
        self.kind
    }

    /// The profile being edited.
    #[must_use]
    pub fn profile(&self) -> Option<&EditableProfile> {
        self.profile.as_ref()
    }

    /// A new view at login: buff mode, the profiles listed.
    pub fn login(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot) {
        self.kind = ProfileKind::Buff;
        self.selected_available = 0;
        self.selected_profile = -1;
        self.new_name.clear();
        self.filters = Filters::default();
        with_cx(port, bot, |cx| self.reload_profiles(cx));
        self.push(port);
    }

    /// `EditBuffProfiles` / `EditBotProfiles`: shown, in that mode.
    pub fn edit(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot, kind: ProfileKind) {
        self.kind = kind;
        with_cx(port, bot, |cx| self.reload_profiles(cx));
        self.push(port);
        port.show(&self.panel, true);
    }

    /// One of the window's controls was used.
    pub fn act(
        &mut self,
        port: &mut dyn UiPort,
        bot: &mut DoThingsBot,
        handler: &str,
        value: &ActionValue,
    ) {
        let row = row_of(value);
        with_cx(port, bot, |cx| match handler {
            "EditProfile" => {
                let name = text_of(value).to_owned();
                self.load_profile(cx, &name);
            }
            "TypeNewName" => text_of(value).clone_into(&mut self.new_name),
            "AddNew" => self.add_new(cx),
            "TypeAliases" => {
                if let Some(p) = self.profile.as_mut() {
                    text_of(value).clone_into(&mut p.aliases);
                }
            }
            "PickAvailable" => {
                if let Some(row) = row.filter(|r| *r < self.available.len()) {
                    self.selected_available = index(row);
                    self.selected_profile = -1;
                }
            }
            "PickProfile" | "MoveUp" | "MoveDown" => {
                if let Some(row) = row.filter(|r| *r < self.rows_len()) {
                    self.pick_profile(row, handler);
                }
            }
            "Move" => self.move_selection(cx),
            "SetShowProfiles" | "SetShowCreature" | "SetShowItem" | "SetShowLife" => {
                if let Some(on) = value.as_bool() {
                    match handler {
                        "SetShowProfiles" => self.filters.profiles = on,
                        "SetShowCreature" => self.filters.creature = on,
                        "SetShowItem" => self.filters.item = on,
                        _ => self.filters.life = on,
                    }
                    self.redraw_available(cx);
                }
            }
            "Save" => {
                if let Some(p) = self.profile.clone() {
                    // A failure is logged by the save.
                    let _ = editor::save_profile(cx, &p);
                }
            }
            _ => {}
        });
        self.push(port);
    }

    fn rows_len(&self) -> usize {
        self.profile.as_ref().map_or(0, |p| p.rows.len())
    }

    /// `ReloadProfiles`: the dropdown refilled, its first profile loaded.
    fn reload_profiles(&mut self, cx: &mut Ctx<'_>) {
        self.names = editor::profile_names(&cx.bot.buffs, self.kind);
        self.profile = None;
        self.available.clear();
        self.icons.clear();
        match self.names.first().cloned() {
            Some(first) => self.load_profile(cx, &first),
            None => self.reset_selection(),
        }
    }

    /// `LoadProfile`'s selection reset: a list that had one selects its
    /// first row.
    fn reset_selection(&mut self) {
        if self.selected_available != -1 {
            self.selected_available = 0;
        }
        if self.selected_profile != -1 {
            self.selected_profile = 0;
        }
        self.fix_list_display();
    }

    /// `LoadProfile(name)`.
    fn load_profile(&mut self, cx: &mut Ctx<'_>, name: &str) {
        self.reset_selection();
        self.profile = editor::load_for_edit(cx, self.kind, name);
        self.after_rows_changed(cx);
    }

    /// `Go`: a new, empty profile.
    fn add_new(&mut self, cx: &mut Ctx<'_>) {
        let name = self.new_name.clone();
        if let Err(echo) = editor::check_new_profile_name(&name) {
            cx.echo(echo);
            return;
        }
        self.names.push(name.clone());
        cx.echo(&format!("Creating new profile: {name}"));
        self.reset_selection();
        self.profile = Some(EditableProfile::new_empty(self.kind, &name));
        self.after_rows_changed(cx);
    }

    /// The right list changed: its icons and the left list follow.
    fn after_rows_changed(&mut self, cx: &mut Ctx<'_>) {
        self.icons = match self.profile.clone() {
            Some(p) => p.rows.iter().map(|r| r.icon(cx).unwrap_or(0)).collect(),
            None => Vec::new(),
        };
        self.redraw_available(cx);
        self.fix_list_display();
    }

    fn redraw_available(&mut self, cx: &mut Ctx<'_>) {
        self.available = match self.profile.clone() {
            Some(p) => editor::available_entries(cx, &p, self.filters),
            None => Vec::new(),
        };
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
        if let Some(p) = self.profile.as_mut() {
            let count = p.rows.len();
            if handler == "MoveUp" && row > 0 {
                p.move_up(row);
                self.icons.swap(row - 1, row);
                self.selected_profile = index(row - 1);
            }
            if handler == "MoveDown" && row + 1 < count {
                p.move_down(row);
                self.icons.swap(row, row + 1);
                self.selected_profile = index(row + 1);
            }
        }
        self.selected_available = -1;
        self.fix_list_display();
    }

    /// The middle button: the selected row moves to the other list.
    fn move_selection(&mut self, cx: &mut Ctx<'_>) {
        let Some(profile) = self.profile.as_mut() else {
            return;
        };
        if let Some(selected) = at(self.selected_profile).filter(|r| *r < profile.rows.len()) {
            // `<<<`: back to the left list, selected there.
            let Some(row) = profile.remove(selected) else {
                return;
            };
            let label = row.label();
            self.selected_profile = -1;
            self.selected_available = 0;
            self.after_rows_changed(cx);
            self.selected_available = self
                .available
                .iter()
                .position(|e| e.label == label)
                .map_or(0, index);
            return;
        }
        let Some(selected) = at(self.selected_available).filter(|r| *r < self.available.len())
        else {
            return;
        };
        // `>>>`: appended to the profile, selected there.
        let entry = self.available[selected].clone();
        profile.add(entry.row);
        self.selected_available = -1;
        self.selected_profile = index(profile.rows.len() - 1);
        self.after_rows_changed(cx);
    }

    /// Pushes what the window shows.
    fn push(&mut self, port: &mut dyn UiPort) {
        let marked = |labels: Vec<String>, selected: i32| -> Vec<String> {
            labels
                .into_iter()
                .enumerate()
                .map(|(i, l)| {
                    if index(i) == selected {
                        format!("> {l}")
                    } else {
                        l
                    }
                })
                .collect()
        };
        let rows: Vec<String> = self
            .profile
            .as_ref()
            .map(|p| p.rows.iter().map(editor::ProfileRow::label).collect())
            .unwrap_or_default();
        let count = rows.len();
        let profile_name = self
            .profile
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let aliases = self
            .profile
            .as_ref()
            .map(|p| p.aliases.clone())
            .unwrap_or_default();
        let available_names = marked(
            self.available.iter().map(|e| e.label.clone()).collect(),
            self.selected_available,
        );
        let p = &mut self.panel;
        p.set("Profiles", self.names.clone());
        p.set("Profile", profile_name);
        p.set("BuffMode", self.kind == ProfileKind::Buff);
        p.set("NewName", self.new_name.as_str());
        p.set("Aliases", aliases);
        p.set(
            "AvailableIcons",
            self.available.iter().map(|e| e.icon).collect::<Vec<_>>(),
        );
        p.set("AvailableNames", available_names);
        p.set("AvailableSelected", -1);
        p.set(
            "MoveLabel",
            if self.selected_available >= 0 {
                ">>>"
            } else {
                "<<<"
            },
        );
        p.set("ProfileIcons", self.icons.clone());
        p.set("ProfileNames", marked(rows, self.selected_profile));
        p.set(
            "ProfileUps",
            (0..count)
                .map(|i| {
                    if i == 0 {
                        ARROW_DISABLED_ICON
                    } else {
                        ARROW_UP_ICON
                    }
                })
                .collect::<Vec<_>>(),
        );
        p.set(
            "ProfileDowns",
            (0..count)
                .map(|i| {
                    if i + 1 == count {
                        ARROW_DISABLED_ICON
                    } else {
                        ARROW_DOWN_ICON
                    }
                })
                .collect::<Vec<_>>(),
        );
        p.set("ProfileSelected", -1);
        p.set("ShowProfiles", self.filters.profiles);
        p.set("ShowCreature", self.filters.creature);
        p.set("ShowItem", self.filters.item);
        p.set("ShowLife", self.filters.life);
        port.flush(&mut self.panel);
    }
}
