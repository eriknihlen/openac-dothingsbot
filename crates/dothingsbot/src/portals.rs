//! The portal bot's helpers (§4.4): the primary and secondary tie spells
//! and the tie settings `BotSummonPortalState` reads. The `whereto` reply
//! and the portal commands' dispatch are in `commands.rs`; the gem entries
//! are `Config::portal_gem_commands`; the low-gem warning is in
//! `components.rs`.
//!
//! Headings are compass degrees, 0 north, 90 east, clockwise, in the
//! settings as in the host's `face_heading` (see
//! [`crate::states::summon_portal`]).

use crate::bot::Ctx;

/// The primary portal tie's summon spell.
pub const PRIMARY_PORTAL_SPELL: i32 = 157;

/// The secondary portal tie's summon spell.
pub const SECONDARY_PORTAL_SPELL: i32 = 2648;

/// The primary (`true`) or secondary tie's location name.
#[must_use]
pub fn tie_location(cx: &Ctx<'_>, primary: bool) -> String {
    let p = &cx.bot.config.v.portals;
    if primary {
        p.primary_portal_tie_location.get().clone()
    } else {
        p.secondary_portal_tie_location.get().clone()
    }
}

/// The primary (`true`) or secondary tie's heading, compass degrees.
#[must_use]
pub fn tie_heading(cx: &Ctx<'_>, primary: bool) -> i32 {
    let p = &cx.bot.config.v.portals;
    if primary {
        *p.primary_portal_heading.get()
    } else {
        *p.secondary_portal_heading.get()
    }
}
