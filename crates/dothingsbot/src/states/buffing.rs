//! `BotBuffingState` (§3.4): the self-buff wrapper. Its child machine runs
//! `BotBuffing_EnsureBuffedState` until that reaches
//! `BotBuffing_FinishedState`, then the job goes on by its craft mode.
//!
//! Kept as the original: a resumed job of a mode other than crafting or
//! tinkering (and not buffing) has nowhere to go and stays here (§9 #20).

use crate::bot::Ctx;
use crate::bundle::{BundleRef, CraftMode, EquipMode};
use crate::fsm::{Machine, State};
use crate::game::BotEvent;
use crate::states::buff::BotBuffState;
use crate::states::buffing_ensure_buffed::BotBuffingEnsureBuffedState;
use crate::states::crafting::BotCraftingState;
use crate::states::equip::BotEquipItemsState;
use crate::states::tinkering::BotTinkeringState;
use crate::states::trading::BotTradingState;

/// `BotBuffingState`.
#[derive(Debug)]
pub struct BotBuffingState {
    bundle: BundleRef,
    machine: Machine,
    is_running: bool,
}

impl BotBuffingState {
    /// `new BotBuffingState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self {
            bundle,
            machine: Machine::new(),
            is_running: false,
        }
    }

    /// The child machine (for the tests and the windows).
    #[must_use]
    pub fn child(&self) -> &Machine {
        &self.machine
    }
}

impl State for BotBuffingState {
    fn name(&self) -> &'static str {
        "BotBuffingState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.is_running = true;
        self.machine.set_parent_state(self.name());
        let first = BotBuffingEnsureBuffedState::new(cx, self.bundle.clone());
        self.machine.change_state(cx, Box::new(first));
        self.machine.start();
    }

    fn exit(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>) {
        self.is_running = false;
        self.machine.stop();
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if self.machine.is_in_state("BotBuffing_FinishedState") {
            // `_machine.CurrentState.GetItemBundle()`: the child's job is
            // this state's own.
            let bundle = self.bundle.clone();
            let (mode, was_paused) = {
                let b = self.bundle.borrow();
                (b.craft_mode(), b.was_paused)
            };
            match mode {
                CraftMode::None => {
                    self.bundle.borrow_mut().set_equip_mode(EquipMode::Idle);
                    let next = BotEquipItemsState::new(cx, bundle);
                    machine.change_state(cx, Box::new(next));
                }
                CraftMode::CheckSkills => {
                    self.bundle.borrow_mut().set_equip_mode(EquipMode::Tinker);
                    let next = BotEquipItemsState::new(cx, bundle);
                    machine.change_state(cx, Box::new(next));
                }
                CraftMode::Buff => {
                    let next = BotBuffState::new(cx, bundle);
                    machine.change_state(cx, Box::new(next));
                }
                _ if was_paused => match mode {
                    CraftMode::Crafting => {
                        let next = BotCraftingState::new(cx, bundle);
                        machine.change_state(cx, Box::new(next));
                    }
                    CraftMode::WeaponTinkering => {
                        let next = BotTinkeringState::new(cx, bundle);
                        machine.change_state(cx, Box::new(next));
                    }
                    _ => {}
                },
                _ => {
                    let next = BotTradingState::new(cx, bundle);
                    machine.change_state(cx, Box::new(next));
                }
            }
            return;
        }
        if self.is_running {
            self.machine.think(cx);
        }
    }

    fn on_event(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        // The child's states subscribed to the game's events themselves.
        self.machine.deliver(cx, event);
    }
}
