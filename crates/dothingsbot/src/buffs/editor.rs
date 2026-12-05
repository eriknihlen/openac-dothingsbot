//! What the Buff Profile Manager window (§7.2, `Views/ProfileManagerView.cs`)
//! works with: the profile list, a profile as editable rows, the
//! "available" list, the file it saves. The window itself (slice B4)
//! keeps the selection and the widgets; everything that decides what is
//! listed, in which order, and what is written is here.
//!
//! How the window uses it:
//!
//! - the `Edit:` dropdown: [`profile_names`] (buff mode: every profile not
//!   generated, in load order; bot mode: `buff`, `idle`, `tinker`, never
//!   `crafting`, §9 #37); the first entry is loaded when the window opens;
//! - selecting one: [`load_for_edit`] (`None`: the original's exception,
//!   already logged); `Add New`: [`check_new_profile_name`], then
//!   `Creating new profile: {name}` echoed and an empty
//!   [`EditableProfile::new_empty`];
//! - the right list: [`EditableProfile::rows`], each with
//!   [`ProfileRow::label`] and [`ProfileRow::icon`]; the up/down arrows
//!   are [`ARROW_UP_ICON`], [`ARROW_DOWN_ICON`] and [`ARROW_DISABLED_ICON`]
//!   at the ends; [`EditableProfile::move_up`]/[`EditableProfile::move_down`];
//! - the left list: [`available_entries`] with the four filter boxes;
//!   moving a row across is [`EditableProfile::add`] /
//!   [`EditableProfile::remove`];
//! - `Save Profile`: [`save_profile`] (writes the file to the data root,
//!   echoes `Saved profile: {name}`, reloads every profile).
//!
//! Icons are full ids (`0x06xxxxxx`), as the original's picture boxes
//! took them.

use openac_plugin_compat::text::collation;

use crate::bot::Ctx;
use crate::buffs::{self, Buffs, ProfileKind};
use crate::spells::{self, Family, school};
use crate::storage;

/// The icon of a profile row (`0x060016CB`).
pub const PROFILE_ICON: u32 = 0x0600_16CB;
/// The up arrow (`100673788`).
pub const ARROW_UP_ICON: u32 = 100_673_788;
/// The down arrow (`100673789`).
pub const ARROW_DOWN_ICON: u32 = 100_673_789;
/// An arrow at the end of the list (`100677592`).
pub const ARROW_DISABLED_ICON: u32 = 100_677_592;

/// A full icon id from a spell's short one.
#[must_use]
pub fn full_icon(short: i32) -> u32 {
    let short = u32::try_from(short).unwrap_or(0);
    if short >= 0x0600_0000 {
        short
    } else {
        short + 0x0600_0000
    }
}

/// One row of a profile: a family or an included profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileRow {
    /// A family.
    Family(Family),
    /// An included profile, by the name the file gives.
    Include(String),
}

impl ProfileRow {
    /// The row's text: the family's friendly name, or the profile name.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Family(f) => spells::friendly_name(*f),
            Self::Include(name) => name.clone(),
        }
    }

    /// The row's icon: the family's example spell's, or [`PROFILE_ICON`].
    /// None for a family with no spell (the original's row creation threw).
    pub fn icon(&self, cx: &mut Ctx<'_>) -> Option<u32> {
        match self {
            Self::Family(f) => spells::example_spell_by_class(cx, *f).map(|s| full_icon(s.icon)),
            Self::Include(_) => Some(PROFILE_ICON),
        }
    }

    /// The hidden id column: the family number, or `-1` for a profile.
    #[must_use]
    pub fn id(&self) -> Family {
        match self {
            Self::Family(f) => *f,
            Self::Include(_) => -1,
        }
    }
}

/// A profile open in the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditableProfile {
    /// Buff or bot profile.
    pub kind: ProfileKind,
    /// Its name (the file name).
    pub name: String,
    /// The aliases box (space separated).
    pub aliases: String,
    /// The rows, in file order.
    pub rows: Vec<ProfileRow>,
}

impl EditableProfile {
    /// A new, empty profile (`Add New`).
    #[must_use]
    pub fn new_empty(kind: ProfileKind, name: &str) -> Self {
        Self {
            kind,
            name: name.to_owned(),
            aliases: String::new(),
            rows: Vec::new(),
        }
    }

    /// Moves a row up one (the up arrow; nothing for the first).
    pub fn move_up(&mut self, index: usize) {
        if index > 0 && index < self.rows.len() {
            self.rows.swap(index - 1, index);
        }
    }

    /// Moves a row down one (the down arrow; nothing for the last).
    pub fn move_down(&mut self, index: usize) {
        if index + 1 < self.rows.len() {
            self.rows.swap(index, index + 1);
        }
    }

    /// `>>>`: appends a row from the available list.
    pub fn add(&mut self, row: ProfileRow) {
        self.rows.push(row);
    }

    /// `<<<`: takes a row out.
    pub fn remove(&mut self, index: usize) -> Option<ProfileRow> {
        (index < self.rows.len()).then(|| self.rows.remove(index))
    }
}

/// The `Edit:` dropdown's entries.
#[must_use]
pub fn profile_names(buffs: &Buffs, kind: ProfileKind) -> Vec<String> {
    match kind {
        ProfileKind::Buff => buffs
            .profiles()
            .filter(|p| !p.is_auto_generated())
            .map(|p| p.name.clone())
            .collect(),
        ProfileKind::Bot => vec!["buff".to_owned(), "idle".to_owned(), "tinker".to_owned()],
    }
}

/// `Add New`'s checks: the echo for a refused name.
///
/// # Errors
/// `Profile name cannot be blank.` or `Profile name cannot contain spaces.`
pub fn check_new_profile_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("Profile name cannot be blank.");
    }
    if name.contains(' ') {
        return Err("Profile name cannot contain spaces.");
    }
    Ok(())
}

/// `LoadProfile(name)`: the rows as the original listed them (its own
/// families with the includes at their recorded positions) and the
/// aliases joined with spaces. A buff profile is the loaded one (by alias
/// or name); a bot profile is read from disk now. `None` where the
/// original threw (an unknown buff profile), the error logged.
pub fn load_for_edit(cx: &mut Ctx<'_>, kind: ProfileKind, name: &str) -> Option<EditableProfile> {
    let profile = match kind {
        ProfileKind::Buff => match cx.bot.buffs.get_profile(name) {
            Some(p) => p.clone(),
            None => {
                cx.exception(
                    "ProfileManagerView.LoadProfile",
                    "Object reference not set to an instance of an object.",
                );
                return None;
            }
        },
        ProfileKind::Bot => buffs::bot_profile(cx, name),
    };
    let include_at = |index: usize| {
        profile
            .included_profiles
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, n)| n.clone())
    };
    let mut rows = Vec::new();
    let mut index = 0usize;
    for &family in &profile.direct_family_ids {
        while let Some(include) = include_at(index) {
            rows.push(ProfileRow::Include(include));
            index += 1;
        }
        rows.push(ProfileRow::Family(family));
        index += 1;
    }
    while let Some(include) = include_at(index) {
        rows.push(ProfileRow::Include(include));
        index += 1;
    }
    Some(EditableProfile {
        kind,
        name: name.to_owned(),
        aliases: profile.aliases.join(" "),
        rows,
    })
}

/// The four filter boxes under the available list (all on by default;
/// `profiles` is hidden in bot mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filters {
    /// `Profiles`.
    pub profiles: bool,
    /// `Creature`.
    pub creature: bool,
    /// `Item`.
    pub item: bool,
    /// `Life`.
    pub life: bool,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            profiles: true,
            creature: true,
            item: true,
            life: true,
        }
    }
}

/// One entry of the available list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableEntry {
    /// What moving it across adds.
    pub row: ProfileRow,
    /// Its text.
    pub label: String,
    /// Its icon (full id).
    pub icon: u32,
}

/// `RedrawAvailableList`: every family with a spell (its example spell's
/// icon) and, for buff profiles, every profile not generated; sorted by
/// the enum or profile name ignoring case; minus what the profile already
/// lists and the families of the profiles it includes; filtered by school
/// (families of other schools always shown).
pub fn available_entries(
    cx: &mut Ctx<'_>,
    profile: &EditableProfile,
    filters: Filters,
) -> Vec<AvailableEntry> {
    let mut items: Vec<(String, Family)> = spells::all_families()
        .map(|(n, f)| (n.to_owned(), f))
        .collect();
    if profile.kind == ProfileKind::Buff {
        for p in cx.bot.buffs.profiles() {
            if p.is_auto_generated() || items.iter().any(|(k, _)| *k == p.name) {
                continue;
            }
            items.push((p.name.clone(), -1));
        }
    }
    items.sort_by(|(a, _), (b, _)| collation::compare(&a.to_lowercase(), &b.to_lowercase()));
    let mut listed: Vec<String> = Vec::new();
    for row in &profile.rows {
        listed.push(row.label());
        if let ProfileRow::Include(name) = row
            && let Some(included) = cx.bot.buffs.get_profile(name)
        {
            listed.extend(
                included
                    .family_ids
                    .iter()
                    .map(|f| spells::friendly_name(*f)),
            );
        }
    }
    let mut out = Vec::new();
    for (key, value) in items {
        let (row, label, icon) = if value == -1 {
            if !filters.profiles {
                continue;
            }
            (ProfileRow::Include(key.clone()), key, PROFILE_ICON)
        } else {
            let Some(spell) = spells::example_spell_by_class(cx, value) else {
                continue;
            };
            let hidden = match spell.school {
                school::CREATURE => !filters.creature,
                school::ITEM => !filters.item,
                school::LIFE => !filters.life,
                _ => false,
            };
            if hidden {
                continue;
            }
            (
                ProfileRow::Family(value),
                spells::friendly_name(value),
                full_icon(spell.icon),
            )
        };
        if !listed.contains(&label) {
            listed.push(label.clone());
            out.push(AvailableEntry { row, label, icon });
        }
    }
    out
}

/// The file `Save Profile` writes: UTF-8 without a byte order mark, no
/// declaration, LF line ends, one-space indent, attribute values as typed
/// (not escaped), each family once, no line end after `</profile>`.
///
/// # Errors
/// An included profile that is not loaded (the original's dictionary
/// lookup threw and nothing was written).
pub fn file_contents(buffs: &Buffs, profile: &EditableProfile) -> Result<String, String> {
    let mut listed: Vec<String> = Vec::new();
    let mut out = format!(
        "<profile name=\"{}\" aliases=\"{}\">\n",
        profile.name, profile.aliases
    );
    for row in &profile.rows {
        match row {
            ProfileRow::Include(name) => {
                let included = buffs.profile_by_name(name).ok_or_else(|| {
                    format!("The given key '{name}' was not present in the dictionary.")
                })?;
                out.push_str(&format!(" <spell profile=\"{}\" />\n", included.name));
            }
            ProfileRow::Family(_) => {
                let label = row.label();
                if !listed.contains(&label) {
                    out.push_str(&format!(
                        " <spell family=\"{}\" />\n",
                        spells::unfriendly_name(&label)
                    ));
                    listed.push(label);
                }
            }
        }
    }
    out.push_str("</profile>");
    Ok(out)
}

/// `Save Profile`: writes [`file_contents`] to the data root's
/// `Resources/BuffProfiles/` or `Resources/BotProfiles/`, echoes
/// `Saved profile: {name}` and reloads every profile.
///
/// # Errors
/// [`file_contents`]'s, or the write's (logged as well).
pub fn save_profile(cx: &mut Ctx<'_>, profile: &EditableProfile) -> Result<(), String> {
    let contents = match file_contents(&cx.bot.buffs, profile) {
        Ok(c) => c,
        Err(e) => {
            cx.exception("ProfileManagerView.SaveProfile", &e);
            return Err(e);
        }
    };
    let path = buffs::profile_resource(profile.kind, &profile.name);
    if let Err(e) = storage::write_resource(cx.game, &path, contents.as_bytes()) {
        cx.exception("ProfileManagerView.SaveProfile", &e);
        return Err(e);
    }
    cx.echo(&format!("Saved profile: {}", profile.name));
    buffs::reload_profiles(cx);
    Ok(())
}
