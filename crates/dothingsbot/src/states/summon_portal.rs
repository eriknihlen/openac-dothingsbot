//! `BotSummonPortalState` (`BotSummonPortalState.cs`, §4.4.5): faces the
//! tie's (or the gem's) heading, announces the portal, then casts the tie
//! spell (157 primary, 2648 secondary) or uses the gem, and finishes.
//!
//! Headings: the settings are compass degrees, 0 north, 90 east, clockwise
//! (`Config.cs:58`, `:390`, `:394`), as Decal's `FaceHeading` took them;
//! the host's `face_heading` takes the same ("a compass heading (degrees
//! clockwise from north)", `openac-plugin` `game_navigation.rs`), so they
//! pass through unchanged.
//!
//! Kept from the original: the 20 s timeout changes state without
//! returning, so the same think may still finish the job (§9 22); a cast
//! is never checked for success.

use crate::bot::Ctx;
use crate::bundle::{BundleRef, CraftMode, EquipMode};
use crate::config::PortalGem;
use crate::fsm::{Machine, State};
use crate::game::{CombatMode, GameObject};
use crate::portals;
use crate::spells;
use crate::states::equip::BotEquipItemsState;
use crate::states::finish::BotFinishState;
use crate::stats;

/// How long a summon may take (`:70`).
pub const TIMEOUT_MS: i64 = 20_000;
/// How often it acts (`:79`).
const THINK_INTERVAL_MS: i64 = 2000;

/// `BotSummonPortalState`.
#[derive(Debug)]
pub struct BotSummonPortalState {
    bundle: BundleRef,
    portal_gem_object: Option<GameObject>,
    bail_early: bool,
    last_thought: i64,
    first_thought: i64,
    did_cast_spell: bool,
}

impl BotSummonPortalState {
    /// `new BotSummonPortalState(itemBundle)`: the clocks start now.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            portal_gem_object: None,
            bail_early: false,
            last_thought: cx.now,
            first_thought: cx.now,
            did_cast_spell: false,
        }
    }

    fn owner(&self) -> String {
        self.bundle.borrow().owner()
    }

    fn announce(cx: &mut Ctx<'_>, owner: &str, message: &str) {
        cx.tell(owner, message);
        cx.say(message);
    }

    fn enter_gem(&mut self, cx: &mut Ctx<'_>) -> Result<(), String> {
        let owner = self.owner();
        let command = self.bundle.borrow().portal_command().to_owned();
        let commands = cx.bot.config.portal_gem_commands()?;
        let Some(gem) = commands
            .into_iter()
            .find(|(k, _)| *k == command)
            .map(|(_, g)| g)
        else {
            cx.tell(
                &owner,
                "Invalid portal gem command... something went wrong.",
            );
            self.bail_early = true;
            return Ok(());
        };
        let PortalGem { name, heading, .. } = gem;
        // `WorldFilter.GetByName`: any object the client knows.
        let Some(object) = cx.game.objects().into_iter().find(|o| o.name == name) else {
            cx.tell(&owner, &format!("Sorry, I am out of {name}"));
            self.bail_early = true;
            return Ok(());
        };
        self.portal_gem_object = Some(object);
        cx.game.face_heading(f64::from(heading));
        Self::announce(cx, &owner, &format!("I am using a {name}."));
        Ok(())
    }

    /// `UsePortalGem`.
    fn use_portal_gem(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.game.is_busy() {
            return;
        }
        let Some(gem) = self.portal_gem_object.clone() else {
            // The original read the missing gem's id and threw.
            cx.exception(
                "BotSummonPortalState.UsePortalGem",
                "Object reference not set to an instance of an object.",
            );
            return;
        };
        cx.game.use_item(gem.id);
        let owner = self.owner();
        stats::add_player_portal_summoned(cx, &owner, &gem.name);
        self.finished(machine, cx);
    }

    /// `CastSummonPortal`.
    fn cast_summon_portal(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let primary = self.bundle.borrow().craft_mode() == CraftMode::PrimaryPortal;
        if !self.did_cast_spell {
            if !cx.ensure_combat_state(CombatMode::Magic) {
                return;
            }
            if !spells::ensure_enough_stamina(cx, true) {
                return;
            }
            if !spells::ensure_enough_mana(cx, true) {
                return;
            }
            let spell = if primary {
                portals::PRIMARY_PORTAL_SPELL
            } else {
                portals::SECONDARY_PORTAL_SPELL
            };
            let me = cx.my_id();
            cx.game.cast(spell, me);
            self.did_cast_spell = true;
        } else {
            if !cx.ensure_combat_state(CombatMode::Peace) {
                return;
            }
            let location = portals::tie_location(cx, primary);
            let owner = self.owner();
            stats::add_player_portal_summoned(cx, &owner, &location);
            self.finished(machine, cx);
        }
    }

    /// `Finished`: equip Idle, then `BotFinishState`.
    fn finished(&self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.bundle.borrow_mut().set_equip_mode(EquipMode::Idle);
        let next = BotFinishState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }
}

impl State for BotSummonPortalState {
    fn name(&self) -> &'static str {
        "BotSummonPortalState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        let mode = self.bundle.borrow().craft_mode();
        match mode {
            CraftMode::PrimaryPortal | CraftMode::SecondaryPortal => {
                let primary = mode == CraftMode::PrimaryPortal;
                let heading = portals::tie_heading(cx, primary);
                cx.game.face_heading(f64::from(heading));
                let location = portals::tie_location(cx, primary);
                let owner = self.owner();
                Self::announce(
                    cx,
                    &owner,
                    &format!("I am summoning a portal to {location}."),
                );
            }
            _ => {
                // A gem list with two commands differing only in case threw
                // out of `Enter`; the state stayed, with no gem.
                if let Err(e) = self.enter_gem(cx) {
                    cx.exception("BotSummonPortalState.Enter", &e);
                }
            }
        }
    }

    fn exit(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        let heading = *cx.bot.config.v.bot.default_heading.get();
        cx.game.face_heading(f64::from(heading));
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.first_thought > TIMEOUT_MS {
            cx.ensure_combat_state(CombatMode::Peace);
            let owner = self.owner();
            cx.tell(
                &owner,
                "Something went wrong, I was unable to summon the portal.",
            );
            self.bundle.borrow_mut().set_equip_mode(EquipMode::Idle);
            let next = BotEquipItemsState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
            // No return in the original (§9 22).
        }
        if cx.now - self.last_thought > THINK_INTERVAL_MS {
            self.last_thought = cx.now;
            if self.bail_early {
                self.finished(machine, cx);
                return;
            }
            let mode = self.bundle.borrow().craft_mode();
            if matches!(mode, CraftMode::PrimaryPortal | CraftMode::SecondaryPortal) {
                self.cast_summon_portal(machine, cx);
            } else {
                self.use_portal_gem(machine, cx);
            }
        }
    }
}
