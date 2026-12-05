//! Slice B4: the three windows (§7): the main window (`main.rs`), the
//! buff-profile manager (`profiles.rs`), the stats window (`stats.rs`) and
//! the confirm popup, from `markup/*.xml`.
//!
//! Stub: the signatures the plugin calls; B4 fills them. The windows read
//! and change the bot through [`DoThingsBot`]'s shared state (settings
//! through `Config::set`, which echoes and saves as the original's
//! bindings did) and answer `UiRequests`.

pub mod main;
pub mod profiles;
pub mod stats;

use openac_plugin::Host;
use openac_plugin::ui::UiEvent;

use crate::bot::DoThingsBot;

/// The windows.
#[derive(Debug, Default)]
pub struct Windows {}

impl Windows {
    /// Registers the windows (plugin enable).
    ///
    /// # Errors
    /// The client refused a panel.
    pub fn open(host: &mut Host<'_>) -> Result<Self, String> {
        let _ = host;
        Ok(Self::default())
    }

    /// One of the windows' controls was used.
    pub fn on_ui_event(&mut self, host: &mut Host<'_>, bot: &mut DoThingsBot, event: &UiEvent) {
        let _ = (host, bot, event);
    }

    /// Every plugin tick: redraw what changed.
    pub fn tick(&mut self, host: &mut Host<'_>, bot: &mut DoThingsBot) {
        let _ = (host, bot);
    }

    /// The character logged in (the pages read their lists).
    pub fn login(&mut self, host: &mut Host<'_>, bot: &mut DoThingsBot) {
        let _ = (host, bot);
    }

    /// The character logged off (the original disposed the views).
    pub fn logoff(&mut self, host: &mut Host<'_>, bot: &mut DoThingsBot) {
        let _ = (host, bot);
    }
}
