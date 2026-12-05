//! Slice B3: the lost-items scan (`Lib/LostItems.cs`, §4.6): once per
//! plugin load on the first bot tick, and on the window's button, every
//! player file's stolen items still in the pack, for the LostItems list.
//!
//! Stub: the signatures slice A calls; the bodies are B3's.

use crate::bot::Ctx;

/// The scan's state and its rows.
#[derive(Debug, Default)]
pub struct LostItems {}

/// A character logged in (the scan runs once per plugin load).
pub fn on_login(cx: &mut Ctx<'_>) {
    let _ = cx;
}

/// `LostItems.Think`, every bot tick while running.
pub fn think(cx: &mut Ctx<'_>) {
    let _ = cx;
}
