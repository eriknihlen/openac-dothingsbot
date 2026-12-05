//! Slice B3: the portal bot's helpers (§4.4): the primary and secondary
//! tie spells (157, 2648) and what `BotSummonPortalState` needs. The
//! `whereto` reply and the portal commands' dispatch are slice A's
//! (`commands.rs`); the gem entries are `Config::portal_gem_commands`.
//!
//! Stub: B3 fills it.

/// The primary portal tie's summon spell.
pub const PRIMARY_PORTAL_SPELL: i32 = 157;

/// The secondary portal tie's summon spell.
pub const SECONDARY_PORTAL_SPELL: i32 = 2648;
