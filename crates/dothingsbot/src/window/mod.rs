//! Slice B4: the windows (§7), from `markup/*.xml`: the main window and its
//! confirm popup (`main.rs`), the buff profile manager (`profiles.rs`) and
//! the stats window (`stats.rs`).
//!
//! The original's views were Virindi Views laid out from Decal XML, each
//! control two-way bound to a setting: the control changes the setting, the
//! setting's `Changed` event updates the control. Here the windows push
//! values computed from the settings ([`crate::config::Config::revision`]
//! says when they moved) and change the settings through
//! [`crate::config::Config::set`], which validates, echoes and saves as the
//! original's bindings did.
//!
//! The windows reach the game and their panels through one seam,
//! [`UiPort`]: the plugin's is the SDK host ([`HostPort`]); the tests' is a
//! fake game beside the SDK's fake host, whose plugin UI state is the
//! client's own.

pub mod main;
pub mod profiles;
pub mod stats;

use openac_plugin::Host;
use openac_plugin::ui::{ActionValue, Panel, PanelSpec, TypedBindingKind, UiEvent};
use openac_plugin_compat::number::{NumberStyles, parse_f64, parse_i32};

use crate::bot::{Ctx, DoThingsBot, Shared};
use crate::config::{Setting, SettingValue, Values};
use crate::game::{Game, HostGame};

pub use main::{ConfirmWindow, MainWindow};
pub use profiles::{ProfileSource, ProfilesWindow};
pub use stats::StatsWindow;

/// The game and the windows' panels, as the windows reach them.
pub trait UiPort {
    /// The game.
    fn game(&mut self) -> &mut dyn Game;
    /// Sends what changed of a panel's values.
    fn flush(&mut self, panel: &mut Panel);
    /// Whether a panel is shown.
    fn is_visible(&mut self, panel: &Panel) -> bool;
    /// Shows or hides a panel.
    fn show(&mut self, panel: &Panel, visible: bool);
    /// Shows a panel modal over another (its owner draws dimmed).
    fn show_modal(&mut self, panel: &Panel, owner: &Panel);
}

/// [`UiPort`] over the SDK host.
#[derive(Debug)]
pub struct HostPort<'h, 'a> {
    game: HostGame<'h, 'a>,
}

impl<'h, 'a> HostPort<'h, 'a> {
    /// Over `host`, for one plugin call.
    pub fn new(host: &'h mut Host<'a>) -> Self {
        Self {
            game: HostGame::new(host),
        }
    }
}

impl UiPort for HostPort<'_, '_> {
    fn game(&mut self) -> &mut dyn Game {
        &mut self.game
    }

    fn flush(&mut self, panel: &mut Panel) {
        let host = self.game.host();
        if let Err(error) = panel.flush(host) {
            host.warn(&format!(
                "A DoThingsBot window could not be updated: {error}"
            ));
        }
    }

    fn is_visible(&mut self, panel: &Panel) -> bool {
        panel.is_visible(self.game.host())
    }

    fn show(&mut self, panel: &Panel, visible: bool) {
        panel.show(self.game.host(), visible);
    }

    fn show_modal(&mut self, panel: &Panel, owner: &Panel) {
        let host = self.game.host();
        // Without a window attached nothing draws it; it still counts as
        // shown, as the original's view did.
        if !host.show_modal(panel.window_id(), Some(owner.window_id())) {
            panel.show(host, true);
        }
    }
}

/// What the windows need from slices that were written beside this one:
/// the lost-items scan (B3) and the buff profiles (B1). The defaults do
/// nothing; the plugin connects the real ones.
pub struct Hooks {
    /// `LostItems.ScanAll` (the LostItems page's button).
    pub scan_lost_items: fn(&mut Ctx<'_>),
    /// The scan's rows, in the order it found them.
    pub lost_item_rows: fn(&Shared) -> Vec<LostItemRow>,
    /// The buff and bot profiles, for the profile manager.
    pub profiles: Box<dyn ProfileSource>,
}

impl std::fmt::Debug for Hooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hooks").finish_non_exhaustive()
    }
}

impl Default for Hooks {
    fn default() -> Self {
        Self {
            scan_lost_items: |_| {},
            lost_item_rows: |_| Vec::new(),
            profiles: Box::new(profiles::NoProfiles),
        }
    }
}

/// One row of the LostItems list (§4.6): the player whose item it is, the
/// item, its display name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostItemRow {
    /// The owner (a player file's name).
    pub owner: String,
    /// The item's id (its icon is drawn from it).
    pub object_id: i32,
    /// `Util.GetGameItemDisplayName`.
    pub name: String,
}

/// How often the windows look at whether they are shown, milliseconds.
pub const POLL_MS: i64 = 250;
/// How often a shown main window redraws what it shows (item names, the
/// sticky point), milliseconds.
pub const MAIN_REDRAW_MS: i64 = 1000;

/// The windows.
#[derive(Debug)]
pub struct Windows {
    /// The main window.
    pub main: MainWindow,
    /// The confirm popup.
    pub confirm: ConfirmWindow,
    /// The stats window.
    pub stats: StatsWindow,
    /// The buff profile manager.
    pub profiles: ProfilesWindow,
    /// The other slices' parts.
    pub hooks: Hooks,
    last_poll: Option<i64>,
}

impl Windows {
    /// Registers the windows (plugin enable).
    ///
    /// # Errors
    /// The client refused a panel.
    pub fn open(host: &mut Host<'_>) -> Result<Self, String> {
        Ok(Self {
            main: MainWindow::new(host.register_panel(&main::panel_spec())?),
            confirm: ConfirmWindow::new(host.register_panel(&main::confirm_panel_spec())?),
            stats: StatsWindow::new(host.register_panel(&stats::panel_spec())?),
            profiles: ProfilesWindow::new(host.register_panel(&profiles::panel_spec())?),
            hooks: Hooks::default(),
            last_poll: None,
        })
    }

    /// One of the windows' controls was used.
    pub fn on_ui_event(&mut self, host: &mut Host<'_>, bot: &mut DoThingsBot, event: &UiEvent) {
        self.on_ui_event_with(&mut HostPort::new(host), bot, event);
    }

    /// Every plugin tick: redraw what changed.
    pub fn tick(&mut self, host: &mut Host<'_>, bot: &mut DoThingsBot) {
        self.tick_with(&mut HostPort::new(host), bot);
    }

    /// The character logged in (the pages read their lists).
    pub fn login(&mut self, host: &mut Host<'_>, bot: &mut DoThingsBot) {
        self.login_with(&mut HostPort::new(host), bot);
    }

    /// The character logged off (the original disposed the views).
    pub fn logoff(&mut self, host: &mut Host<'_>, bot: &mut DoThingsBot) {
        self.logoff_with(&mut HostPort::new(host), bot);
    }

    /// [`Self::on_ui_event`] through any port.
    pub fn on_ui_event_with(
        &mut self,
        port: &mut dyn UiPort,
        bot: &mut DoThingsBot,
        event: &UiEvent,
    ) {
        let UiEvent::Action(action) = event else {
            return;
        };
        if !bot.shared.is_logged_in {
            return;
        }
        let panel = action.panel;
        if panel == self.main.panel_id() {
            let request = self
                .main
                .act(port, bot, &self.hooks, &action.handler, &action.value);
            self.follow(port, bot, request);
        } else if panel == self.confirm.panel_id() {
            let request = self.confirm.act(port, bot, &action.handler, &mut self.main);
            self.follow(port, bot, request);
            // A cleared log shows at once.
            self.main.refresh(port, bot, &self.hooks);
        } else if panel == self.stats.panel_id() {
            self.stats.act(port, bot, &action.handler, &action.value);
        } else if panel == self.profiles.panel_id() {
            self.profiles.act(
                port,
                bot,
                self.hooks.profiles.as_ref(),
                &action.handler,
                &action.value,
            );
        }
    }

    /// What a window asked of another.
    fn follow(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot, request: Request) {
        match request {
            Request::None => {}
            Request::Confirm(kind) => {
                self.confirm.open(port, kind, self.main.panel());
            }
            Request::CloseConfirm => self.confirm.close(port),
            Request::EditProfiles(mode) => {
                self.profiles
                    .edit(port, bot, self.hooks.profiles.as_ref(), mode);
            }
        }
    }

    /// [`Self::tick`] through any port.
    pub fn tick_with(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot) {
        if !bot.shared.is_logged_in {
            return;
        }
        let now = port.game().now_ms();
        self.main.watch(port, bot);
        if let Some(name) = bot.shared.ui.show_character_stats.take() {
            self.stats.job_started(port, &name);
        }
        let due = self.last_poll.is_none_or(|t| now - t >= POLL_MS);
        if due {
            self.last_poll = Some(now);
            self.main.poll(port, bot, &self.hooks, now);
            self.stats.poll(port, bot, now);
        }
    }

    /// [`Self::login`] through any port.
    pub fn login_with(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot) {
        if !bot.shared.is_logged_in {
            return;
        }
        self.main.login(port, bot, &self.hooks);
        self.confirm.close(port);
        self.stats.login(port);
        self.profiles.login(port, bot, self.hooks.profiles.as_ref());
        self.last_poll = None;
    }

    /// [`Self::logoff`] through any port: the popups close.
    pub fn logoff_with(&mut self, port: &mut dyn UiPort, bot: &mut DoThingsBot) {
        let _ = bot;
        self.confirm.close(port);
        port.show(self.profiles.panel(), false);
    }
}

/// What a window's control asked of the other windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Nothing.
    None,
    /// Open the confirm popup for clearing a log.
    Confirm(main::LogKind),
    /// Close the confirm popup.
    CloseConfirm,
    /// Open the profile manager in a mode.
    EditProfiles(profiles::Mode),
}

// ---- Helpers shared by the windows. ----

/// Runs `f` over the bot's context, then writes the debug log.
pub(crate) fn with_cx<R>(
    port: &mut dyn UiPort,
    bot: &mut DoThingsBot,
    f: impl FnOnce(&mut Ctx<'_>) -> R,
) -> R {
    let r = bot.with(port.game(), |_, cx| f(cx));
    bot.shared.log.flush(port.game(), false);
    r
}

/// `setting.Value = value` (validated, echoed, saved).
pub(crate) fn set<T: SettingValue>(
    cx: &mut Ctx<'_>,
    select: impl FnOnce(&mut Values) -> &mut Setting<T>,
    value: T,
) -> bool {
    let Shared { config, log, .. } = &mut *cx.bot;
    config.set(cx.game, log, select, value)
}

/// `int.TryParse(text)`.
#[must_use]
pub fn parse_int(text: &str) -> Option<i32> {
    parse_i32(text, NumberStyles::INTEGER)
}

/// `double.TryParse(text)` (float style with thousands separators).
#[must_use]
pub fn parse_double(text: &str) -> Option<f64> {
    parse_f64(
        text,
        NumberStyles::FLOAT.union(NumberStyles::ALLOW_THOUSANDS),
    )
}

/// A handler's text argument.
pub(crate) fn text_of(value: &ActionValue) -> &str {
    match value {
        ActionValue::Text(text) => text,
        _ => "",
    }
}

/// A handler's row argument.
pub(crate) fn row_of(value: &ActionValue) -> Option<usize> {
    match value {
        ActionValue::Int(v) => usize::try_from(*v).ok(),
        _ => None,
    }
}

/// A list index for a binding.
pub(crate) fn index(i: usize) -> i32 {
    i32::try_from(i).unwrap_or(i32::MAX)
}

/// Declares every binding of a list on a panel spec.
pub(crate) fn bind_all(spec: PanelSpec, bindings: &[(String, TypedBindingKind)]) -> PanelSpec {
    bindings
        .iter()
        .fold(spec, |spec, (name, kind)| spec.bind_typed(name, *kind))
}

/// Tab bindings: `{prefix}{Name}` (bool, the page shows) and
/// `Show{prefix}{Name}` (the tab's click), for each name.
pub(crate) fn tab_bindings(
    prefix: &str,
    names: &[&str],
    out: &mut Vec<(String, TypedBindingKind)>,
) {
    for name in names {
        out.push((format!("{prefix}{name}"), TypedBindingKind::Bool));
        out.push((format!("Show{prefix}{name}"), TypedBindingKind::Action));
    }
}

/// Which tab a `Show{prefix}{Name}` handler names.
pub(crate) fn tab_of(handler: &str, prefix: &str, names: &[&str]) -> Option<usize> {
    let name = handler.strip_prefix("Show")?.strip_prefix(prefix)?;
    names.iter().position(|n| *n == name)
}

/// Pushes the tab bindings for the shown tab.
pub(crate) fn set_tabs(panel: &mut Panel, prefix: &str, names: &[&str], shown: usize) {
    for (i, name) in names.iter().enumerate() {
        panel.set(&format!("{prefix}{name}"), i == shown);
    }
}
