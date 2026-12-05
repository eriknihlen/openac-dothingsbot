//! The windows on a simulated client: the bot on the fake game, the
//! windows' panels on the SDK's fake host, whose plugin UI state is the
//! client's own. A control is used as the client uses it: the input goes
//! to that state, which fires the handler the markup binds (and drops one
//! it does not, so the test fails), and the event reaches the windows.
#![allow(dead_code)]

use ac_plugin_ui::{ActionValue as Av, UiInput};
use dothingsbot::bot::DoThingsBot;
use dothingsbot::game::fake::{Action, FakeGame};
use dothingsbot::game::{Game, GameObject};
use dothingsbot::window::{UiPort, Windows};
use openac_plugin::testing::FakeHost;
use openac_plugin::ui::{Panel, TypedValue};
use openac_plugin::{Event, LogLevel};

use crate::common;

/// The fake game and the fake host, as the windows reach them.
#[derive(Debug)]
pub struct Port {
    /// The game.
    pub game: FakeGame,
    /// The host the panels live on.
    pub host: FakeHost,
}

impl UiPort for Port {
    fn game(&mut self) -> &mut dyn Game {
        &mut self.game
    }

    fn flush(&mut self, panel: &mut Panel) {
        self.host
            .with_host(|h| panel.flush(h))
            .expect("the client took the values");
    }

    fn is_visible(&mut self, panel: &Panel) -> bool {
        self.host.with_host(|h| panel.is_visible(h))
    }

    fn show(&mut self, panel: &Panel, visible: bool) {
        self.host.with_host(|h| panel.show(h, visible));
    }

    fn show_modal(&mut self, panel: &Panel, owner: &Panel) {
        self.host.with_host(|h| {
            if !h.show_modal(panel.window_id(), Some(owner.window_id())) {
                panel.show(h, true);
            }
        });
    }
}

/// A logged-in bot with its windows.
#[derive(Debug)]
pub struct Harness {
    /// The game and host.
    pub port: Port,
    /// The bot.
    pub bot: DoThingsBot,
    /// The windows.
    pub windows: Windows,
}

/// Which window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Win {
    /// The main window.
    Main,
    /// The confirm popup.
    Confirm,
    /// The stats window.
    Stats,
    /// The profile manager.
    Profiles,
}

impl Harness {
    /// Logged in on a game `setup` prepared, the windows registered, the
    /// main window open.
    pub fn new(setup: impl FnOnce(&mut FakeGame)) -> Self {
        Self::with(setup, |_| {})
    }

    /// As [`Self::new`], with the windows' hooks set before login.
    pub fn with(setup: impl FnOnce(&mut FakeGame), hooks: impl FnOnce(&mut Windows)) -> Self {
        let mut game = common::game();
        setup(&mut game);
        let bot = common::logged_in(&mut game);
        let mut host = FakeHost::new("openac.dothingsbot");
        let windows = host
            .with_host(|h| Windows::open(h))
            .expect("the windows registered");
        let mut harness = Self {
            port: Port { game, host },
            bot,
            windows,
        };
        hooks(&mut harness.windows);
        harness
            .windows
            .login_with(&mut harness.port, &mut harness.bot);
        harness.show(Win::Main, true);
        harness.port.game.clear_actions();
        harness
    }

    /// A window's panel number.
    pub fn panel(&self, win: Win) -> u32 {
        match win {
            Win::Main => self.windows.main.panel_id(),
            Win::Confirm => self.windows.confirm.panel_id(),
            Win::Stats => self.windows.stats.panel_id(),
            Win::Profiles => self.windows.profiles.panel_id(),
        }
    }

    /// The player opens or closes a window.
    pub fn show(&mut self, win: Win, shown: bool) {
        let panel = self.panel(win);
        self.port
            .host
            .ui
            .input(UiInput::PanelShown { panel, shown });
        let _ = self.port.host.ui.take_events();
    }

    /// Whether a window is shown.
    pub fn shown(&mut self, win: Win) -> bool {
        let panel = self.panel(win);
        self.port
            .host
            .ui
            .panels()
            .find(|p| p.id == panel)
            .is_some_and(|p| p.requested_visible)
    }

    /// A control of a window fires its handler with `value`.
    pub fn act_on(&mut self, win: Win, handler: &str, value: Av) {
        let panel = self.panel(win);
        self.port.host.ui.input(UiInput::Action {
            panel,
            handler: handler.to_owned(),
            value,
        });
        let events = self.port.host.ui.take_events();
        assert!(
            !events.is_empty(),
            "the window binds no handler {handler} taking that argument"
        );
        for (_, event) in events {
            if let Event::Ui(ui) = ac_plugin_abi::ui_host::event(event) {
                self.windows
                    .on_ui_event_with(&mut self.port, &mut self.bot, &ui);
            }
        }
    }

    /// A main window control.
    pub fn act(&mut self, handler: &str, value: Av) {
        self.act_on(Win::Main, handler, value);
    }

    /// A main window button or tab.
    pub fn click(&mut self, handler: &str) {
        self.act(handler, Av::None);
    }

    /// Typing in a main window box, then leaving it.
    pub fn type_and_leave(&mut self, name: &str, text: &str) {
        self.act(&format!("Type{name}"), Av::Text(text.to_owned()));
        self.act(&format!("Commit{name}"), Av::Text(text.to_owned()));
    }

    /// A checkbox set.
    pub fn check(&mut self, name: &str, on: bool) {
        self.act(&format!("Set{name}"), Av::Bool(on));
    }

    /// A row of a main window list clicked.
    pub fn row(&mut self, handler: &str, row: i32) {
        self.act(handler, Av::Int(row));
    }

    /// `ms` of game time, the bot thinking and the windows ticking every
    /// 60 ms.
    pub fn run(&mut self, ms: i64) {
        let mut left = ms;
        while left > 0 {
            self.port.game.advance(60);
            left -= 60;
            self.bot.think(&mut self.port.game);
            self.windows.tick_with(&mut self.port, &mut self.bot);
        }
    }

    /// The value last pushed for a window's binding.
    pub fn value_of(&self, win: Win, name: &str) -> TypedValue {
        self.port
            .host
            .panel_typed_value(self.panel(win), name)
            .unwrap_or_else(|| panic!("no value pushed for {name}"))
    }

    /// A main window value.
    pub fn value(&self, name: &str) -> TypedValue {
        self.value_of(Win::Main, name)
    }

    /// A text value of a window.
    pub fn text_of(&self, win: Win, name: &str) -> String {
        match self.value_of(win, name) {
            TypedValue::Text(text) => text,
            other => panic!("{name} is {other:?}"),
        }
    }

    /// A main window text.
    pub fn text(&self, name: &str) -> String {
        self.text_of(Win::Main, name)
    }

    /// A text list of a window.
    pub fn texts_of(&self, win: Win, name: &str) -> Vec<String> {
        match self.value_of(win, name) {
            TypedValue::TextList(list) => list,
            other => panic!("{name} is {other:?}"),
        }
    }

    /// A main window text list.
    pub fn texts(&self, name: &str) -> Vec<String> {
        self.texts_of(Win::Main, name)
    }

    /// A uint list of a window.
    pub fn uints_of(&self, win: Win, name: &str) -> Vec<u32> {
        match self.value_of(win, name) {
            TypedValue::UintList(list) => list,
            other => panic!("{name} is {other:?}"),
        }
    }

    /// A bool of a window.
    pub fn flag_of(&self, win: Win, name: &str) -> bool {
        match self.value_of(win, name) {
            TypedValue::Bool(on) => on,
            other => panic!("{name} is {other:?}"),
        }
    }

    /// A main window bool.
    pub fn flag(&self, name: &str) -> bool {
        self.flag_of(Win::Main, name)
    }

    /// The echoes since the last look, without the `[DoThingsBot] `
    /// prefix; the record is cleared.
    pub fn echoes(&mut self) -> Vec<String> {
        let echoes = common::echoes(&self.port.game);
        self.port.game.clear_actions();
        echoes
    }

    /// The echoes as printed (prefix kept); the record is cleared.
    pub fn raw_echoes(&mut self) -> Vec<String> {
        let echoes = self.port.game.echoes();
        self.port.game.clear_actions();
        echoes
    }

    /// The clipboard texts set.
    pub fn clipboard(&self) -> Vec<String> {
        self.port
            .game
            .actions
            .iter()
            .filter_map(|a| match a {
                Action::SetClipboard(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    /// The character's `config.xml` as saved.
    pub fn saved_config(&self) -> String {
        self.port
            .game
            .data_text("Coldeve/Bot/config.xml")
            .expect("config.xml saved")
    }

    /// The host's warnings (a markup or binding problem).
    pub fn host_warnings(&self) -> Vec<String> {
        self.port
            .host
            .logs
            .iter()
            .filter(|(level, _)| *level == LogLevel::Warn)
            .map(|(_, text)| text.clone())
            .collect()
    }
}

/// An item `name` with id `id` in the bot's pack.
pub fn item(id: i32, name: &str) -> GameObject {
    GameObject {
        id,
        name: name.to_owned(),
        is_owned: true,
        icon: 0x1234,
        ..GameObject::default()
    }
}
