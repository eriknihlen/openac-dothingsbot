//! The states (§3.4). Each file is one of the original's `IBotState`
//! classes, its `name()` the original's `Name` string.
//!
//! Slice A: `idle`, `start`, `finish`, `equip`, `check_skills`,
//! `check_stolen`, `sticky`. Slice B1: `buffing*`, `buff`. Slice B2:
//! `tinkering*`, `crafting`, `infinites*`. Slice B3: `trading*`,
//! `summon_portal`.
//!
//! How a state is written: a struct holding its job's [`BundleRef`] (when
//! it has one) and its timers as UTC ms (`cx.now`); `new(cx, bundle)` does
//! what the C# constructor did; `enter`/`exit`/`think`/`on_event` as
//! [`crate::fsm::State`]. Transitions: `machine.change_state(cx,
//! Box::new(Next::new(cx, bundle)))`; the original's 200 ms / 1000 ms
//! timers: `machine.change_state_after(cx.now, ms, Box::new(move |cx|
//! Box::new(Next::new(cx, bundle))))`. A parent state owns its child
//! [`crate::fsm::Machine`], ticks it from `think` and forwards events to it
//! with `deliver` after handling them itself (the parent subscribed
//! first).
//!
//! [`BundleRef`]: crate::bundle::BundleRef

pub mod buff;
pub mod buffing;
pub mod buffing_ensure_buffed;
pub mod buffing_finished;
pub mod check_skills;
pub mod check_stolen;
pub mod crafting;
pub mod equip;
pub mod finish;
pub mod idle;
pub mod infinites_apply_dye;
pub mod infinites_choose_dye;
pub mod infinites_leather;
pub mod infinites_rations;
pub mod start;
pub mod sticky;
pub mod summon_portal;
pub mod tinkering;
pub mod tinkering_await_command;
pub mod tinkering_cancelled;
pub mod tinkering_confirmed;
pub mod tinkering_finished;
pub mod tinkering_try_success;
pub mod tinkering_use_buff_items;
pub mod trading;
pub mod trading_awaiting_items;
pub mod trading_finished;
pub mod trading_open_trade;
pub mod trading_return_items;
pub mod trading_trade_cancelled;
