//! DoThingsBot's state machine (`FSM/Machine.cs`, §3.1).
//!
//! `change_state` only records the next state. The switch takes two later
//! ticks: the first calls the current state's `exit` and returns, the
//! second makes the next state current, calls its `enter` and returns.
//! Neither tick calls `think`. With no current state the first tick enters
//! at once. A second `change_state` before the switch replaces the pending
//! state. So every transition costs two ticks (at least 100 ms), and an
//! `enter` that changes state again schedules another two-tick hop.
//!
//! A state hears events (`on_event`) from its `enter` until its `exit`, as
//! the original's states subscribed in `Enter` and unsubscribed in `Exit`.
//! A parent state that owns a child machine forwards events to it with
//! [`Machine::deliver`] and ticks it with [`Machine::think`] from its own
//! `think`.
//!
//! The original changed state from thread-pool timers (200 ms and 1000 ms
//! one-shots); [`Machine::change_state_after`] delivers those on the bot
//! tick: the new state is built when the timer fires, as the timer's
//! callback built it.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::game::BotEvent;

/// One state.
pub trait State {
    /// Its `Name` (what `IsInState` compares; two names in the original
    /// are wrong, and kept).
    fn name(&self) -> &'static str;

    /// Called once when it becomes current.
    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let _ = (machine, cx);
    }

    /// Called once when the machine leaves it.
    fn exit(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let _ = (machine, cx);
    }

    /// Called every tick it is current (and not switching).
    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let _ = (machine, cx);
    }

    /// An event, while it is current (between `enter` and `exit`).
    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        let _ = (machine, cx, event);
    }

    /// Its job (`GetItemBundle`), none for a state without one.
    fn bundle(&self) -> Option<BundleRef> {
        None
    }
}

/// A boxed state.
pub type StateBox = Box<dyn State>;

/// Builds a state when a timer fires.
pub type StateFactory = Box<dyn FnOnce(&mut Ctx<'_>) -> StateBox>;

/// A state machine.
#[derive(Default)]
pub struct Machine {
    current: Option<StateBox>,
    /// The current state's name, also while it is out of its slot (being
    /// called).
    current_name: Option<&'static str>,
    /// The current state's job, also while it is out of its slot.
    current_bundle: Option<BundleRef>,
    next: Option<StateBox>,
    /// The current state has been exited and the next not yet entered
    /// (`PreviousState != null`).
    exited: bool,
    parent: Option<String>,
    running: bool,
    times: Vec<(String, i64)>,
    strings: Vec<(String, String)>,
    ints: Vec<(String, i32)>,
    timers: Vec<(i64, StateFactory)>,
}

impl std::fmt::Debug for Machine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Machine")
            .field("current", &self.current_name)
            .field("next", &self.next.as_ref().map(|s| s.name()))
            .field("exited", &self.exited)
            .field("parent", &self.parent)
            .field("running", &self.running)
            .field("timers", &self.timers.len())
            .finish_non_exhaustive()
    }
}

impl Machine {
    /// A stopped machine with no state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `Start`.
    pub fn start(&mut self) {
        self.running = true;
    }

    /// `Stop`.
    pub fn stop(&mut self) {
        self.running = false;
    }

    /// `IsRunning`.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// `SetParentState`: the prefix of this machine's debug-log lines.
    pub fn set_parent_state(&mut self, parent: &str) {
        self.parent = Some(parent.to_owned());
    }

    fn prefix(&self) -> String {
        self.parent
            .as_ref()
            .map_or_else(String::new, |p| format!("{p}."))
    }

    /// The current state's name.
    #[must_use]
    pub fn current_name(&self) -> Option<&'static str> {
        self.current_name
    }

    /// The pending state's name.
    #[must_use]
    pub fn next_name(&self) -> Option<&'static str> {
        self.next.as_ref().map(|s| s.name())
    }

    /// The current state's job.
    #[must_use]
    pub fn current_bundle(&self) -> Option<BundleRef> {
        self.current_bundle.clone()
    }

    /// `ChangeState`: records `next` (replacing any pending state) and
    /// debug-logs `{Parent.}{Current|None}: ChangeState -> {next}`.
    pub fn change_state(&mut self, cx: &mut Ctx<'_>, next: StateBox) {
        let line = format!(
            "{}{}: ChangeState -> {}",
            self.prefix(),
            self.current_name.unwrap_or("None"),
            next.name()
        );
        cx.debug(&line);
        self.next = Some(next);
    }

    /// A one-shot timer: after `delay_ms`, build a state with `factory` and
    /// change to it (delivered on this machine's tick).
    pub fn change_state_after(&mut self, now: i64, delay_ms: i64, factory: StateFactory) {
        self.timers.push((now + delay_ms, factory));
    }

    /// `IsInState`: running and the current state is `name`.
    #[must_use]
    pub fn is_in_state(&self, name: &str) -> bool {
        self.running && self.current_name == Some(name)
    }

    /// `IsOrWillBeInState`: running and the current or the pending state is
    /// `name`.
    #[must_use]
    pub fn is_or_will_be_in_state(&self, name: &str) -> bool {
        self.running && (self.current_name == Some(name) || self.next_name() == Some(name))
    }

    /// `Think`.
    pub fn think(&mut self, cx: &mut Ctx<'_>) {
        let now = cx.now;
        let mut index = 0;
        while index < self.timers.len() {
            if self.timers[index].0 <= now {
                let (_, factory) = self.timers.remove(index);
                let state = factory(cx);
                self.change_state(cx, state);
            } else {
                index += 1;
            }
        }
        if !self.running {
            return;
        }
        if self.next.is_some() {
            if !self.exited && self.current_name.is_some() {
                self.exited = true;
                let line = format!(
                    "{}{}: ExitState",
                    self.prefix(),
                    self.current_name.unwrap_or("")
                );
                cx.debug(&line);
                if let Some(mut state) = self.current.take() {
                    state.exit(self, cx);
                    if self.current.is_none() {
                        self.current = Some(state);
                    }
                }
                return;
            }
            self.exited = false;
            let Some(mut state) = self.next.take() else {
                return;
            };
            self.current = None;
            self.current_name = Some(state.name());
            self.current_bundle = state.bundle();
            let line = format!("{}{}: EnterState", self.prefix(), state.name());
            cx.debug(&line);
            state.enter(self, cx);
            if self.current.is_none() {
                self.current = Some(state);
            }
            return;
        }
        if let Some(mut state) = self.current.take() {
            state.think(self, cx);
            if self.current.is_none() {
                self.current = Some(state);
            }
        }
    }

    /// Hands an event to the current state, while it listens (entered and
    /// not exited).
    pub fn deliver(&mut self, cx: &mut Ctx<'_>, event: &BotEvent) {
        if self.exited {
            return;
        }
        if let Some(mut state) = self.current.take() {
            state.on_event(self, cx, event);
            if self.current.is_none() {
                self.current = Some(state);
            }
        }
    }

    // ---- The machine's key/value storage. ----

    /// `SetValue(key, DateTime)` (UTC ms).
    pub fn set_time(&mut self, key: &str, value: i64) {
        self.times.retain(|(k, _)| k != key);
        self.times.push((key.to_owned(), value));
    }

    /// `GetDateTimeValue`: none for `DateTime.MinValue`.
    #[must_use]
    pub fn time(&self, key: &str) -> Option<i64> {
        self.times.iter().find(|(k, _)| k == key).map(|(_, v)| *v)
    }

    /// `SetValue(key, string)`.
    pub fn set_string(&mut self, key: &str, value: &str) {
        self.strings.retain(|(k, _)| k != key);
        self.strings.push((key.to_owned(), value.to_owned()));
    }

    /// `GetStringValue`.
    #[must_use]
    pub fn string(&self, key: &str) -> Option<&str> {
        self.strings
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// `SetValue(key, int)`.
    pub fn set_int(&mut self, key: &str, value: i32) {
        self.ints.retain(|(k, _)| k != key);
        self.ints.push((key.to_owned(), value));
    }

    /// `GetIntValue` (0 when unset).
    #[must_use]
    pub fn int(&self, key: &str) -> i32 {
        self.ints
            .iter()
            .find(|(k, _)| k == key)
            .map_or(0, |(_, v)| *v)
    }
}
