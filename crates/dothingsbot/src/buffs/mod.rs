//! Buff profiles and bot profiles (`Buffs/Buffs.cs`,
//! `Buffs/BuffProfile.cs`, §4.1.2, §4.1.6, §6.6), the TreeStats profile
//! ([`treestats`], §4.1.5) and what the profile editor works with
//! ([`editor`], §7.2).
//!
//! # Files
//!
//! Customer profiles are `Resources/BuffProfiles/<name>.xml`, the bot's
//! own wanted self-buffs `Resources/BotProfiles/{idle,buff,tinker,crafting}.xml`.
//! A file is read from the data root first, then from the shipped copy; a
//! listing is the union of both, in NTFS index order (names compared
//! upper-cased) as the original's listing came; the editor writes to the data root. A profile's
//! name is its file name; the root's `name` attribute is ignored.
//!
//! # Loading (kept as the original, quirks included)
//!
//! - [`load_profiles`] (login) keeps the alias table from an earlier load
//!   (the original never cleared it there); [`reload_profiles`] (the
//!   editor's save, "Reload Buff Profiles", the single-buffs checkbox)
//!   clears both tables first.
//! - Including a profile reverses the included profile's family list in
//!   place before its families are appended, every time it is included;
//!   the effective cast order of a shared sub-profile therefore depends on
//!   load order (§9 #30).
//! - With `EnableSingleBuffs`, each family is also a single-family profile
//!   named [`crate::spells::single_profile_name`] unless that name is
//!   already an alias (so `armor` stays the `banes` alias, and `unknown`
//!   exists, §9 #31).
//! - A bot profile is read from disk on every use, its includes not
//!   resolved; a missing file echoes `Invalid profile: {name}: {path}`.
//!
//! One divergence: a profile that includes itself, directly or through
//! others, recursed until the original crashed the client; here the
//! include that closes the loop is skipped.

pub mod editor;
pub mod treestats;

use crate::bot::Ctx;
use crate::spells::{self, Family};
use crate::storage;
use crate::util::OrderedMap;
use crate::xml::{Document, Node};

/// Which kind of profile (`BuffProfileType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileKind {
    /// A customer profile (`BUFFBOT`, `Resources/BuffProfiles/`).
    Buff,
    /// One of the bot's own (`BOT`, `Resources/BotProfiles/`).
    Bot,
}

impl ProfileKind {
    /// The resource folder, with its trailing slash.
    #[must_use]
    pub fn folder(self) -> &'static str {
        match self {
            Self::Buff => "BuffProfiles/",
            Self::Bot => "BotProfiles/",
        }
    }
}

/// One profile (`BuffProfile`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BuffProfile {
    /// Its name (the file name; empty when the file could not be read).
    pub name: String,
    /// Its aliases (the `aliases` attribute split on single spaces).
    pub aliases: Vec<String>,
    /// The families to cast, in order: its own, then (once includes are
    /// resolved) the included profiles'.
    pub family_ids: Vec<Family>,
    /// The included profiles by position among the file's rows (families
    /// and includes counted together), in file order.
    pub included_profiles: Vec<(usize, String)>,
    /// Its own families, each once, in file order.
    pub direct_family_ids: Vec<Family>,
    is_loading: bool,
    is_auto_generated: bool,
    is_valid: bool,
}

impl BuffProfile {
    /// `new BuffProfile(name, familyId)`: a generated single-family
    /// profile.
    #[must_use]
    pub fn single(name: &str, family: Family) -> Self {
        Self {
            name: name.to_owned(),
            family_ids: vec![family],
            direct_family_ids: vec![family],
            is_valid: true,
            is_auto_generated: true,
            is_loading: false,
            ..Self::default()
        }
    }

    /// A profile not loaded from anything yet (the original's fields
    /// before `Load`).
    fn unloaded() -> Self {
        Self {
            is_loading: true,
            ..Self::default()
        }
    }

    /// `Load`'s parse of a file's text under `profile_name`. `Err` is the
    /// XML error the original logged (its profile then stayed nameless and
    /// empty).
    ///
    /// # Errors
    /// The text is not well-formed XML.
    pub fn parse(profile_name: &str, text: &str) -> Result<Self, String> {
        let mut profile = Self::unloaded();
        let doc = Document::parse(text)?;
        let Some(root) = doc.root() else {
            return Err("Root element is missing.".to_owned());
        };
        if let Some(aliases) = root.attribute("aliases") {
            profile
                .aliases
                .extend(aliases.split(' ').map(str::to_owned));
        }
        profile.name = profile_name.to_owned();
        let mut index = 0usize;
        for node in &root.children {
            // Anything but an element has no attributes: the original's
            // null reference, caught, skipped the node.
            let Node::Element(element) = node else {
                continue;
            };
            let mut family = spells::family::UNKNOWN;
            if let Some(text) = element.attribute("family").filter(|t| !t.is_empty()) {
                // An unparseable family throws and the node is skipped.
                family = spells::parse_family(text).unwrap_or(spells::family::UNKNOWN);
            } else if let Some(include) = element.attribute("profile").filter(|t| !t.is_empty()) {
                profile.included_profiles.push((index, include.to_owned()));
                index += 1;
                continue;
            }
            if family != spells::family::UNKNOWN {
                if !profile.family_ids.contains(&family) {
                    profile.family_ids.push(family);
                }
                if !profile.direct_family_ids.contains(&family) {
                    profile.direct_family_ids.push(family);
                }
                index += 1;
                profile.is_valid = true;
            }
        }
        Ok(profile)
    }

    /// `IsAutoGenerated`: a single-family or TreeStats profile.
    #[must_use]
    pub fn is_auto_generated(&self) -> bool {
        self.is_auto_generated
    }

    /// `IsValid`: it names at least one family (a TreeStats profile: its
    /// page was read).
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.is_valid
    }

    /// `IsLoaded`: its includes are resolved (a TreeStats profile: its
    /// page has been fetched).
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        !self.is_loading
    }
}

/// The resource path of a profile file (`<folder><name>.xml`).
#[must_use]
pub fn profile_resource(kind: ProfileKind, name: &str) -> String {
    format!("{}{name}.xml", kind.folder())
}

/// The path shown in `Invalid profile: {name}: {path}`: where the file
/// belongs in the data root (`Path.Combine(resources, folder, name.xml)`).
fn shown_path(cx: &mut Ctx<'_>, kind: ProfileKind, name: &str) -> String {
    let key = format!("{}{}", storage::RESOURCES, profile_resource(kind, name));
    cx.game
        .storage_describe()
        .map_or_else(|| key.clone(), |root| format!("{root}/{key}"))
}

/// `new BuffProfile(name)` / `new BuffProfile(name, BOT)`: reads the file;
/// missing → echo `Invalid profile: {name}: {path}`; unreadable XML → the
/// error logged. Either way an invalid, nameless profile.
pub fn load_profile_file(cx: &mut Ctx<'_>, kind: ProfileKind, name: &str) -> BuffProfile {
    let Some(text) = storage::read_resource_text(cx.game, &profile_resource(kind, name)) else {
        let path = shown_path(cx, kind, name);
        cx.echo(&format!("Invalid profile: {name}: {path}"));
        return BuffProfile::unloaded();
    };
    match BuffProfile::parse(name, &text) {
        Ok(profile) => profile,
        Err(error) => {
            cx.exception("BuffProfile.Load", &error);
            BuffProfile::unloaded()
        }
    }
}

/// The loaded profiles (`Buffs.profiles`, `Buffs.aliases`).
#[derive(Debug, Default)]
pub struct Buffs {
    /// Profiles by name, in load order (the dictionary's order).
    profiles: Vec<BuffProfile>,
    /// Alias → profile name, in registration order.
    aliases: OrderedMap<String, String>,
}

impl Buffs {
    /// `Buffs.GetAllProfileCommands`: every alias (profile names included),
    /// in registration order.
    #[must_use]
    pub fn all_profile_commands(&self) -> Vec<String> {
        self.aliases.keys().cloned().collect()
    }

    /// `IsValidProfile`: a known alias or name.
    #[must_use]
    pub fn is_valid_profile(&self, name: &str) -> bool {
        self.aliases.contains_key(&name.to_owned())
    }

    /// Every profile, in load order (`Buffs.profiles.Values`).
    pub fn profiles(&self) -> impl Iterator<Item = &BuffProfile> {
        self.profiles.iter()
    }

    /// Every profile name, in load order (`Buffs.profiles.Keys`).
    #[must_use]
    pub fn profile_names(&self) -> Vec<String> {
        self.profiles.iter().map(|p| p.name.clone()).collect()
    }

    /// `Buffs.profiles[name]`: by name only (no alias).
    #[must_use]
    pub fn profile_by_name(&self, name: &str) -> Option<&BuffProfile> {
        self.profiles.iter().find(|p| p.name == name)
    }

    fn index_by_name(&self, name: &str) -> Option<usize> {
        self.profiles.iter().position(|p| p.name == name)
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        let name = self
            .aliases
            .get(&name.to_owned())
            .map_or(name, String::as_str);
        self.index_by_name(name)
    }

    /// `Buffs.GetProfile`: by alias, then by name.
    #[must_use]
    pub fn get_profile(&self, name: &str) -> Option<&BuffProfile> {
        self.index_of(name).map(|i| &self.profiles[i])
    }

    /// `IsSubProfile` (the `profiles` reply leaves these out): an
    /// unresolvable name, one starting `_`, or a generated profile.
    #[must_use]
    pub fn is_sub_profile(&self, name: &str) -> bool {
        let Some(profile) = self.get_profile(name) else {
            return true;
        };
        name.to_lowercase().starts_with('_') || profile.is_auto_generated()
    }

    /// The names the `profiles` reply lists (`Buffs.profiles.Keys` minus
    /// sub-profiles), in load order.
    #[must_use]
    pub fn listed_profile_names(&self) -> Vec<String> {
        self.profiles
            .iter()
            .map(|p| p.name.clone())
            .filter(|n| !self.is_sub_profile(n))
            .collect()
    }

    /// `LoadIncluded` of the profile at `index`; `stack` holds the
    /// profiles being resolved (the loop guard).
    fn load_included(&mut self, cx: &mut Ctx<'_>, index: usize, stack: &mut Vec<usize>) {
        if !self.profiles[index].is_loading {
            return;
        }
        stack.push(index);
        let includes = self.profiles[index].included_profiles.clone();
        for (_, include) in includes {
            let Some(other) = self.index_of(&include) else {
                let name = self.profiles[index].name.clone();
                cx.echo(&format!(
                    "Could not include profile {include} while generating {name}"
                ));
                continue;
            };
            if stack.contains(&other) {
                // The original recursed here until it crashed.
                continue;
            }
            self.load_included(cx, other, stack);
            self.profiles[other].family_ids.reverse();
            let families = self.profiles[other].family_ids.clone();
            for family in families {
                if !self.profiles[index].family_ids.contains(&family) {
                    self.profiles[index].family_ids.push(family);
                }
            }
        }
        stack.pop();
        self.profiles[index].is_loading = false;
    }

    fn load(&mut self, cx: &mut Ctx<'_>) {
        self.profiles = Vec::new();
        let mut files = storage::list_resources(cx.game, ProfileKind::Buff.folder());
        // `DirectoryInfo.GetFiles` on NTFS lists a folder in its index
        // order: names compared upper-cased, so `_generic` comes after
        // `xpchain`. The include quirk above depends on this order.
        files.sort_by_key(|n| n.to_uppercase());
        for file in files {
            if !file.to_lowercase().ends_with(".xml") {
                continue;
            }
            let profile = load_profile_file(cx, ProfileKind::Buff, &file.replace(".xml", ""));
            if self.index_by_name(&profile.name).is_some() {
                // Dictionary.Add of a second key: the load stops there.
                cx.exception(
                    "Buffs.LoadProfiles",
                    "An item with the same key has already been added.",
                );
                return;
            }
            let name = profile.name.clone();
            let aliases = profile.aliases.clone();
            self.profiles.push(profile);
            if !self.aliases.contains_key(&name) {
                self.aliases.insert(name.clone(), name.clone());
            }
            for alias in aliases {
                if !self.aliases.contains_key(&alias) {
                    self.aliases.insert(alias, name.clone());
                }
            }
        }
        for index in 0..self.profiles.len() {
            self.load_included(cx, index, &mut Vec::new());
        }
        if *cx.bot.config.v.buff_bot.enable_single_buffs.get() {
            for (enum_name, family) in spells::all_families() {
                let name = spells::single_profile_name(enum_name);
                if self.aliases.contains_key(&name) {
                    continue;
                }
                if self.index_by_name(&name).is_some() {
                    cx.exception(
                        "Buffs.LoadProfiles",
                        "An item with the same key has already been added.",
                    );
                    return;
                }
                self.aliases.insert(name.clone(), name.clone());
                self.profiles.push(BuffProfile::single(&name, family));
            }
        }
    }
}

/// `Buffs.LoadProfiles` (login): every customer profile, aliases, includes
/// and (with `EnableSingleBuffs`) the single-family profiles. The alias
/// table of an earlier load is kept.
pub fn load_profiles(cx: &mut Ctx<'_>) {
    let mut buffs = std::mem::take(&mut cx.bot.buffs);
    buffs.load(cx);
    cx.bot.buffs = buffs;
}

/// `Buffs.ReloadProfiles`: both tables cleared, then [`load_profiles`].
pub fn reload_profiles(cx: &mut Ctx<'_>) {
    cx.bot.buffs = Buffs::default();
    load_profiles(cx);
}

/// `Buffs.GetBotProfile(name)`: read from disk now, includes not resolved.
pub fn bot_profile(cx: &mut Ctx<'_>, name: &str) -> BuffProfile {
    load_profile_file(cx, ProfileKind::Bot, name)
}

/// `Buffs.GetBotProfile(name).familyIds` (`Config.Bot.GetWanted…Enchantments`):
/// a bot profile's families, read from disk on every call; echoes
/// `Invalid profile: …` when missing.
pub fn bot_profile_families(cx: &mut Ctx<'_>, name: &str) -> Vec<Family> {
    bot_profile(cx, name).family_ids
}
