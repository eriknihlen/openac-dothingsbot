//! Slice B3: the dangerous-monster logoff (`Lib/DangerousMonsterDetector.cs`,
//! §4.14): every 5 s, the nearest non-pet monster within
//! `DangerousMonsterLogoffDistance` and not harmless makes the bot say why
//! and log out.
//!
//! Stub: the signatures slice A calls; the bodies are B3's.

use crate::bot::Ctx;

/// The check's clock.
#[derive(Debug, Default)]
pub struct MonsterDetector {}

/// `DangerousMonsterDetector.Think`, every bot tick while running.
pub fn think(cx: &mut Ctx<'_>) {
    let _ = cx;
}
