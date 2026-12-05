//! The lost-items scan (`Lib/LostItems.cs`, §4.6): on the first bot tick
//! after the first login of a client session, and on the window's Scan button, every player file's
//! stolen items still in the pack become rows of the Lost Items list, ten
//! players every 100 ms.
//!
//! The rows live here; the main window (slice B4) shows [`LostItems::rows`]
//! and redraws when [`LostItems::revision`] moves. Building each player's
//! bundle reads (and, when it does not parse, deletes) their file, as the
//! original did.

use crate::bot::Ctx;
use crate::bundle::ItemBundle;
use crate::storage;
use crate::util;

/// How often it scans (`THINK_INTERVAL`).
const THINK_INTERVAL_MS: i64 = 100;
/// Players per scan (`SCANS_PER_THINK`).
const SCANS_PER_THINK: usize = 10;

/// One row of the Lost Items list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostItemRow {
    /// Whose it is.
    pub player: String,
    /// The item's icon (a full `0x06…` id).
    pub icon: i32,
    /// The item's display name (`Util.GetGameItemDisplayName`).
    pub name: String,
}

/// The scan's state and its rows.
#[derive(Debug)]
pub struct LostItems {
    last_thought: Option<i64>,
    is_done: bool,
    lost_item_count: usize,
    player_names_to_scan: Vec<String>,
    players_missing_items: Vec<String>,
    needs_initial_scan: bool,
    /// The list's rows, in scan order.
    pub rows: Vec<LostItemRow>,
    /// Moves every time the rows change.
    pub revision: u64,
}

impl Default for LostItems {
    fn default() -> Self {
        Self {
            last_thought: None,
            is_done: true,
            lost_item_count: 0,
            player_names_to_scan: Vec::new(),
            players_missing_items: Vec::new(),
            needs_initial_scan: true,
            rows: Vec::new(),
            revision: 0,
        }
    }
}

/// A character logged in. The original keeps the scan's state in static
/// fields, which outlive a logout to character selection: only the first
/// login of a client session scans by itself. The list is a new window's,
/// so it starts empty.
pub fn on_login(cx: &mut Ctx<'_>) {
    let s = &mut cx.bot.lost_items;
    s.rows.clear();
    s.revision += 1;
}

/// `LostItems.ScanAll` (also the window's Scan button).
pub fn scan_all(cx: &mut Ctx<'_>) {
    let folder = cx.paths().users();
    let names: Vec<String> = storage::files_in(cx.game, &folder, ".json")
        .into_iter()
        .map(|f| f.replace(".json", ""))
        .collect();
    let s = &mut cx.bot.lost_items;
    s.rows.clear();
    s.revision += 1;
    s.is_done = false;
    s.lost_item_count = 0;
    s.players_missing_items.clear();
    s.player_names_to_scan = names;
    let count = s.player_names_to_scan.len();
    // `(ulong)((float)count / SCANS_PER_THINK * THINK_INTERVAL) / 1000`.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    #[allow(clippy::cast_sign_loss)]
    let ms = (count as f32 / SCANS_PER_THINK as f32 * THINK_INTERVAL_MS as f32) as u64;
    cx.echo(&format!(
        "Scanning {count} player data files for lost items, this will take about {}",
        util::friendly_time_secs(ms / 1000, false)
    ));
}

/// `ScanCharacterDataForLostItems`.
fn scan_player(cx: &mut Ctx<'_>, player: &str) {
    let bundle = ItemBundle::for_player(cx, player);
    for id in bundle.stolen_items(cx) {
        let Some(object) = cx.game.object(id) else {
            continue;
        };
        let s = &mut cx.bot.lost_items;
        s.lost_item_count += 1;
        if !s.players_missing_items.iter().any(|p| p == player) {
            s.players_missing_items.push(player.to_owned());
        }
        s.rows.push(LostItemRow {
            player: player.to_owned(),
            icon: object.icon.wrapping_add(0x0600_0000),
            name: util::display_name(&object),
        });
        s.revision += 1;
    }
}

/// `LostItems.Think`, every bot tick while running.
pub fn think(cx: &mut Ctx<'_>) {
    // The static clock was set at the first use of the class.
    let last = *cx.bot.lost_items.last_thought.get_or_insert(cx.now);
    if cx.bot.lost_items.needs_initial_scan {
        cx.bot.lost_items.needs_initial_scan = false;
        scan_all(cx);
        return;
    }
    if cx.bot.lost_items.is_done {
        return;
    }
    if cx.now - last <= THINK_INTERVAL_MS {
        return;
    }
    cx.bot.lost_items.last_thought = Some(cx.now);
    if cx.bot.lost_items.player_names_to_scan.is_empty() {
        cx.bot.lost_items.is_done = true;
        let (items, players) = (
            cx.bot.lost_items.lost_item_count,
            cx.bot.lost_items.players_missing_items.len(),
        );
        cx.echo(&format!(
            "Done scanning, found {items} lost items from {players} players."
        ));
        return;
    }
    let mut i = 0;
    while i < SCANS_PER_THINK && !cx.bot.lost_items.player_names_to_scan.is_empty() {
        let player = cx.bot.lost_items.player_names_to_scan.remove(0);
        scan_player(cx, &player);
        i += 1;
    }
}
