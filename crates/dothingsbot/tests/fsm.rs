//! The state machine's switch semantics (§3.1): two ticks per transition,
//! no think on either, the pending state replaced by a later change,
//! events only between enter and exit, timers on the tick.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use dothingsbot::bot::{Ctx, DoThingsBot};
use dothingsbot::fsm::{Machine, State};
use dothingsbot::game::BotEvent;
use dothingsbot::game::fake::FakeGame;

type Log = Rc<RefCell<Vec<String>>>;

struct Probe {
    name: &'static str,
    log: Log,
    /// Change to this state on enter.
    on_enter: Option<&'static str>,
}

impl Probe {
    fn boxed(name: &'static str, log: &Log) -> Box<dyn State> {
        Box::new(Self {
            name,
            log: log.clone(),
            on_enter: None,
        })
    }
}

impl State for Probe {
    fn name(&self) -> &'static str {
        self.name
    }
    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.log.borrow_mut().push(format!("enter {}", self.name));
        if let Some(next) = self.on_enter {
            machine.change_state(cx, Probe::boxed(next, &self.log));
        }
    }
    fn exit(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>) {
        self.log.borrow_mut().push(format!("exit {}", self.name));
    }
    fn think(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>) {
        self.log.borrow_mut().push(format!("think {}", self.name));
    }
    fn on_event(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>, _event: &BotEvent) {
        self.log.borrow_mut().push(format!("event {}", self.name));
    }
}

fn setup() -> (FakeGame, DoThingsBot, Machine, Log) {
    let game = common::game();
    let bot = DoThingsBot::new(game.now_ms, 1);
    let mut machine = Machine::new();
    machine.start();
    (game, bot, machine, Rc::new(RefCell::new(Vec::new())))
}

fn step(bot: &mut DoThingsBot, game: &mut FakeGame, machine: &mut Machine) {
    game.advance(50);
    bot.with(game, |_, cx| machine.think(cx));
}

#[test]
fn the_first_state_enters_at_once_and_each_switch_takes_two_ticks() {
    let (mut game, mut bot, mut machine, log) = setup();
    bot.with(&mut game, |_, cx| {
        machine.change_state(cx, Probe::boxed("A", &log))
    });
    assert!(machine.is_or_will_be_in_state("A"));
    assert!(!machine.is_in_state("A"));
    step(&mut bot, &mut game, &mut machine);
    assert!(machine.is_in_state("A"));
    step(&mut bot, &mut game, &mut machine);
    bot.with(&mut game, |_, cx| {
        machine.change_state(cx, Probe::boxed("B", &log))
    });
    assert!(machine.is_in_state("A"));
    assert!(machine.is_or_will_be_in_state("B"));
    step(&mut bot, &mut game, &mut machine); // exits A
    assert!(machine.is_in_state("A"));
    step(&mut bot, &mut game, &mut machine); // enters B
    assert!(machine.is_in_state("B"));
    step(&mut bot, &mut game, &mut machine);
    assert_eq!(
        *log.borrow(),
        vec!["enter A", "think A", "exit A", "enter B", "think B"]
    );
}

#[test]
fn a_later_change_replaces_the_pending_state() {
    let (mut game, mut bot, mut machine, log) = setup();
    bot.with(&mut game, |_, cx| {
        machine.change_state(cx, Probe::boxed("A", &log))
    });
    step(&mut bot, &mut game, &mut machine);
    bot.with(&mut game, |_, cx| {
        machine.change_state(cx, Probe::boxed("B", &log));
        machine.change_state(cx, Probe::boxed("C", &log));
    });
    step(&mut bot, &mut game, &mut machine);
    step(&mut bot, &mut game, &mut machine);
    assert!(machine.is_in_state("C"));
    assert_eq!(*log.borrow(), vec!["enter A", "exit A", "enter C"]);
}

#[test]
fn an_enter_that_changes_state_costs_two_more_ticks() {
    let (mut game, mut bot, mut machine, log) = setup();
    bot.with(&mut game, |_, cx| {
        machine.change_state(
            cx,
            Box::new(Probe {
                name: "A",
                log: log.clone(),
                on_enter: Some("B"),
            }),
        );
    });
    step(&mut bot, &mut game, &mut machine);
    assert!(machine.is_in_state("A"));
    assert!(machine.is_or_will_be_in_state("B"));
    step(&mut bot, &mut game, &mut machine);
    assert!(machine.is_in_state("A"));
    step(&mut bot, &mut game, &mut machine);
    assert!(machine.is_in_state("B"));
    assert_eq!(*log.borrow(), vec!["enter A", "exit A", "enter B"]);
}

#[test]
fn events_reach_a_state_from_enter_until_exit() {
    let (mut game, mut bot, mut machine, log) = setup();
    let event = BotEvent::UseDone;
    bot.with(&mut game, |_, cx| {
        machine.change_state(cx, Probe::boxed("A", &log));
        machine.deliver(cx, &event);
    });
    step(&mut bot, &mut game, &mut machine);
    bot.with(&mut game, |_, cx| {
        machine.deliver(cx, &event);
        machine.change_state(cx, Probe::boxed("B", &log));
        // Still A's until it exits.
        machine.deliver(cx, &event);
    });
    step(&mut bot, &mut game, &mut machine); // exits A
    bot.with(&mut game, |_, cx| machine.deliver(cx, &event)); // nobody
    step(&mut bot, &mut game, &mut machine); // enters B
    bot.with(&mut game, |_, cx| machine.deliver(cx, &event));
    assert_eq!(
        *log.borrow(),
        vec![
            "enter A", "event A", "event A", "exit A", "enter B", "event B"
        ]
    );
}

#[test]
fn a_timer_changes_state_on_the_tick_after_it_is_due() {
    let (mut game, mut bot, mut machine, log) = setup();
    bot.with(&mut game, |_, cx| {
        machine.change_state(cx, Probe::boxed("A", &log))
    });
    step(&mut bot, &mut game, &mut machine);
    let timer_log = log.clone();
    let now = game.now_ms;
    machine.change_state_after(now, 200, Box::new(move |_cx| Probe::boxed("T", &timer_log)));
    step(&mut bot, &mut game, &mut machine); // 50 ms
    step(&mut bot, &mut game, &mut machine); // 100 ms
    assert!(!machine.is_or_will_be_in_state("T"));
    game.advance(100);
    bot.with(&mut game, |_, cx| machine.think(cx)); // 250 ms: fires, exits A
    assert!(machine.is_or_will_be_in_state("T"));
    step(&mut bot, &mut game, &mut machine);
    assert!(machine.is_in_state("T"));
}

#[test]
fn a_stopped_machine_does_nothing_and_answers_no_state() {
    let (mut game, mut bot, mut machine, log) = setup();
    bot.with(&mut game, |_, cx| {
        machine.change_state(cx, Probe::boxed("A", &log))
    });
    step(&mut bot, &mut game, &mut machine);
    machine.stop();
    assert!(!machine.is_in_state("A"));
    assert!(!machine.is_or_will_be_in_state("A"));
    step(&mut bot, &mut game, &mut machine);
    assert_eq!(*log.borrow(), vec!["enter A"]);
}

#[test]
fn change_state_is_logged_with_the_parent_prefix() {
    let (mut game, mut bot, mut machine, log) = setup();
    machine.set_parent_state("BotTradingState");
    bot.with(&mut game, |_, cx| {
        machine.change_state(cx, Probe::boxed("A", &log))
    });
    step(&mut bot, &mut game, &mut machine);
    let mut text = String::new();
    bot.with(&mut game, |_, cx| {
        cx.bot
            .log
            .set_paths(Some(dothingsbot::storage::Paths::new("Coldeve", "Bot")));
        machine.change_state(cx, Probe::boxed("B", &log));
    });
    bot.flush(&mut game);
    for (k, v) in &game.data {
        if k.contains("logs/debug") {
            text = String::from_utf8_lossy(v).into_owned();
        }
    }
    assert!(
        text.contains(" BotTradingState.A: ChangeState -> B\r\n"),
        "{text}"
    );
}

/// A state that owns a job and looks it up through the machine while it runs.
struct Owner {
    bundle: dothingsbot::bundle::BundleRef,
    seen: Rc<RefCell<Vec<bool>>>,
}

impl State for Owner {
    fn name(&self) -> &'static str {
        "Owner"
    }
    fn bundle(&self) -> Option<dothingsbot::bundle::BundleRef> {
        Some(self.bundle.clone())
    }
    fn enter(&mut self, machine: &mut Machine, _cx: &mut Ctx<'_>) {
        let same = machine
            .current_bundle()
            .is_some_and(|b| Rc::ptr_eq(&b, &self.bundle));
        self.seen.borrow_mut().push(same);
    }
    fn exit(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>) {}
    fn think(&mut self, machine: &mut Machine, _cx: &mut Ctx<'_>) {
        let same = machine
            .current_bundle()
            .is_some_and(|b| Rc::ptr_eq(&b, &self.bundle));
        self.seen.borrow_mut().push(same);
    }
    fn on_event(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>, _event: &BotEvent) {}
}

/// `machine.CurrentState.GetItemBundle()` from inside the current state's
/// own Enter and Think (as `BotBuffState.Enter` does) finds its job.
#[test]
fn a_running_state_finds_its_own_job_through_the_machine() {
    let (mut game, mut bot, mut machine, _log) = setup();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let bundle = dothingsbot::bundle::ItemBundle::new().into_ref();
    bot.with(&mut game, |_, cx| {
        machine.change_state(
            cx,
            Box::new(Owner {
                bundle: bundle.clone(),
                seen: seen.clone(),
            }),
        );
    });
    step(&mut bot, &mut game, &mut machine);
    step(&mut bot, &mut game, &mut machine);
    assert_eq!(*seen.borrow(), vec![true, true]);
}
