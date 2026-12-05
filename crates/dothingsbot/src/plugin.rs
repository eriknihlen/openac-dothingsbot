//! The plugin as the client loads it: login and logoff, the `/dtb` verb,
//! events turned into what the bot hears, and the bot's think at most every
//! 50 ms (the original's render-frame throttle; the client's tick runs with
//! or without a window).

use openac_plugin::{Event, Host, Plugin, StartInfo};

use crate::bot::DoThingsBot;
use crate::commands;
use crate::game::{BotEvent, Game, HostGame};
use crate::window::Windows;

/// The bot's think runs at most this often, milliseconds.
pub const THINK_INTERVAL_MS: i64 = 50;

/// The plugin.
#[derive(Debug, Default)]
pub struct DoThingsBotPlugin {
    bot: Option<DoThingsBot>,
    windows: Option<Windows>,
    last_think: Option<i64>,
    cast_revision: Option<i64>,
    /// Logged in to the game but not yet to the bot: the server name was
    /// still unknown, and the bot's files live under it. Retried each tick.
    login_pending: bool,
}

impl DoThingsBotPlugin {
    /// The bot (none before `enable`).
    #[must_use]
    pub fn bot(&self) -> Option<&DoThingsBot> {
        self.bot.as_ref()
    }

    fn login(&mut self, host: &mut Host<'_>) {
        if let Some(bot) = self.bot.as_mut() {
            bot.login(&mut HostGame::new(host));
            self.login_pending = !bot.shared.is_logged_in;
            if self.login_pending {
                return;
            }
            if let Some(windows) = self.windows.as_mut() {
                windows.login(host, bot);
            }
        }
        self.cast_revision = None;
    }

    fn deliver(&mut self, host: &mut Host<'_>, event: &BotEvent) {
        if let Some(bot) = self.bot.as_mut() {
            bot.on_event(&mut HostGame::new(host), event);
        }
    }
}

impl Plugin for DoThingsBotPlugin {
    fn enable(&mut self, host: &mut Host<'_>, _info: &StartInfo) -> Result<(), String> {
        host.register_command(commands::VERB, commands::VERB_DESCRIPTION)?;
        self.windows = Some(Windows::open(host)?);
        let (now, seed) = {
            let mut game = HostGame::new(host);
            (game.now_ms(), game.random_seed())
        };
        self.bot = Some(DoThingsBot::new(now, seed));
        // Enabled while in the world (a reload): log in now.
        if host.character().is_some() {
            self.login(host);
        }
        Ok(())
    }

    fn disable(&mut self, host: &mut Host<'_>) {
        if let Some(bot) = self.bot.as_mut() {
            bot.flush(&mut HostGame::new(host));
        }
    }

    fn tick(&mut self, host: &mut Host<'_>) {
        if self.login_pending {
            self.login(host);
        }
        let logged_in = self.bot.as_ref().is_some_and(|b| b.shared.is_logged_in);
        if logged_in {
            // A finished cast (the original's game event 0x01C7).
            let revision = HostGame::new(host).cast_revision();
            if self.cast_revision.is_some_and(|r| r != revision) {
                self.deliver(host, &BotEvent::UseDone);
            }
            self.cast_revision = Some(revision);
            let now = HostGame::new(host).now_ms();
            if self.last_think.is_none_or(|t| now - t >= THINK_INTERVAL_MS) {
                self.last_think = Some(now);
                if let Some(bot) = self.bot.as_mut() {
                    bot.think(&mut HostGame::new(host));
                }
            }
        }
        if let (Some(windows), Some(bot)) = (self.windows.as_mut(), self.bot.as_mut()) {
            windows.tick(host, bot);
        }
    }

    fn on_event(&mut self, host: &mut Host<'_>, event: Event) {
        match &event {
            Event::LoginComplete => self.login(host),
            Event::Logoff => {
                self.login_pending = false;
                if let Some(bot) = self.bot.as_mut() {
                    bot.logoff(&mut HostGame::new(host));
                    if let Some(windows) = self.windows.as_mut() {
                        windows.logoff(host, bot);
                    }
                }
            }
            Event::Command(call) if call.verb.eq_ignore_ascii_case(commands::VERB) => {
                if let Some(bot) = self.bot.as_mut() {
                    let raw = call.raw.clone();
                    bot.with(&mut HostGame::new(host), |machine, cx| {
                        commands::operator_command(machine, cx, &raw);
                    });
                    bot.flush(&mut HostGame::new(host));
                }
            }
            Event::Ui(ui) => {
                if let (Some(windows), Some(bot)) = (self.windows.as_mut(), self.bot.as_mut()) {
                    windows.on_ui_event(host, bot, ui);
                }
            }
            _ => {
                for bot_event in HostGame::translate(&event) {
                    self.deliver(host, &bot_event);
                }
            }
        }
    }
}
