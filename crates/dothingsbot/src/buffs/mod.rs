//! Slice B1: buff profiles and bot profiles (`Buffs/Buffs.cs`,
//! `Buffs/BuffProfile.cs`, §4.1.2, §4.1.5, §4.1.6), and the TreeStats
//! profile (`treestats.rs`).
//!
//! Stub: the signatures slice A calls; the bodies are B1's.

pub mod treestats;

use crate::bot::Ctx;
use crate::spells::Family;

/// The loaded profiles (`Buffs.profiles`, `Buffs.aliases`).
#[derive(Debug, Default)]
pub struct Buffs {}

impl Buffs {
    /// `Buffs.GetAllProfileCommands`: every profile name and alias.
    #[must_use]
    pub fn all_profile_commands(&self) -> Vec<String> {
        Vec::new()
    }

    /// The names of the profiles `profiles` lists (`Buffs.profiles.Keys`
    /// minus sub-profiles: names starting `_`, auto-generated singles,
    /// unresolvable names), in load order.
    #[must_use]
    pub fn listed_profile_names(&self) -> Vec<String> {
        Vec::new()
    }
}

/// `Buffs.LoadProfiles`: every customer profile, aliases, includes and (with
/// `EnableSingleBuffs`) the single-family profiles.
pub fn load_profiles(cx: &mut Ctx<'_>) {
    let _ = cx;
}

/// `Buffs.GetBotProfile(name).familyIds`: a bot profile's families, read
/// from disk on every call (includes not resolved); echoes
/// `Invalid profile: …` when missing.
pub fn bot_profile_families(cx: &mut Ctx<'_>, name: &str) -> Vec<Family> {
    let _ = (cx, name);
    Vec::new()
}
