//! `BotBuffing_EnsureBuffedState` (§3.4, §4.1.4, §4.1.6): the bot buffs
//! itself with the bot profile of the job (`idle`, `buff`, `tinker`,
//! `crafting`; all of them for a force-buff), recasting every spell that
//! runs out within `BuffRefreshTime` minutes (every spell for a
//! force-buff), keeping stamina and mana up on the way.
//!
//! Every 300 ms: done → peace mode (unless buffing a customer next), the
//! time counted, `BotBuffing_FinishedState`. Otherwise magic mode, stamina
//! and mana, then the first wanted family whose best self spell needs it is
//! cast, once the last cast finished (the server's use-done) or 2 s passed.
//! While a cast is under way, with `FastCastSelfBuffs`, a Creature or Life
//! spell is cut short with the stop key ([`Ctx::stop_moving`], every think
//! as the original did).
//!
//! Kept as the original: a cast is recorded by the chat line starting
//! `You cast {spell}`, and before the first cast that is `You cast ` (any
//! cast line counts); a family with no castable spell echoes
//! `I don't know any spell for family: {FAMILY}` once and is skipped.

use crate::bot::Ctx;
use crate::bundle::{BundleRef, CraftMode};
use crate::fsm::{Machine, State};
use crate::game::{Attribute, BotEvent, CombatMode, skill};
use crate::spells::{self, Family, school};
use crate::states::buffing_finished::BotBuffingFinishedState;
use crate::util::OrderedMap;
use crate::{buffs, stats};

/// Think at most this often, milliseconds.
const THINK_MS: i64 = 300;
/// A cast older than this no longer holds the next one, milliseconds.
const CAST_WAIT_MS: i64 = 2000;

/// `BotBuffing_EnsureBuffedState`.
#[derive(Debug)]
pub struct BotBuffingEnsureBuffedState {
    bundle: BundleRef,
    wanted_spells: Vec<Family>,
    done_casting: bool,
    needs_buffs: bool,
    ready_to_cast: bool,
    current_skill_level: i32,
    last_thought: i64,
    first_thought: i64,
    casted_spells: Vec<String>,
    currently_casting: String,
    started_casting: Option<i64>,
    spell_cache: OrderedMap<Family, String>,
}

impl BotBuffingEnsureBuffedState {
    /// `new BotBuffing_EnsureBuffedState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            wanted_spells: Vec::new(),
            done_casting: false,
            needs_buffs: false,
            ready_to_cast: true,
            current_skill_level: 0,
            last_thought: cx.now,
            first_thought: cx.now,
            casted_spells: Vec::new(),
            currently_casting: String::new(),
            started_casting: None,
            spell_cache: OrderedMap::new(),
        }
    }

    /// Whether `Enter` found anything to refresh (unused by the original
    /// beyond that; kept for the tests).
    #[must_use]
    pub fn needs_buffs(&self) -> bool {
        self.needs_buffs
    }

    /// `GetSkillLevel`: Focus + Self + the three buffing schools' skills.
    fn skill_level(cx: &mut Ctx<'_>) -> i32 {
        let g = &mut *cx.game;
        g.effective_attribute(Attribute::Focus)
            .wrapping_add(g.effective_attribute(Attribute::Self_))
            .wrapping_add(g.effective_skill(skill::CREATURE_ENCHANTMENT))
            .wrapping_add(g.effective_skill(skill::ITEM_ENCHANTMENT))
            .wrapping_add(g.effective_skill(skill::LIFE_MAGIC))
    }

    /// `RefreshWantedSpells`.
    fn refresh_wanted_spells(&mut self, cx: &mut Ctx<'_>) {
        self.wanted_spells.clear();
        let (force, owned, mode) = {
            let b = self.bundle.borrow();
            (b.force_buff_mode(), b.has_owner(), b.craft_mode())
        };
        if force {
            let tinkering = *cx.bot.config.v.tinkering.enabled.get();
            let buffing = *cx.bot.config.v.buff_bot.enabled.get();
            self.wanted_spells
                .extend(buffs::bot_profile_families(cx, "idle"));
            if tinkering {
                self.wanted_spells
                    .extend(buffs::bot_profile_families(cx, "tinker"));
            }
            // The crafting profile on the tinkering setting (§9 #25).
            if tinkering {
                self.wanted_spells
                    .extend(buffs::bot_profile_families(cx, "crafting"));
            }
            if buffing {
                self.wanted_spells
                    .extend(buffs::bot_profile_families(cx, "buff"));
            }
        } else if owned {
            let profile = match mode {
                CraftMode::Buff => "buff",
                CraftMode::Crafting => "crafting",
                _ => "tinker",
            };
            self.wanted_spells
                .extend(buffs::bot_profile_families(cx, profile));
        } else {
            self.wanted_spells
                .extend(buffs::bot_profile_families(cx, "idle"));
        }
    }

    /// `GetBestAvailableSpell`: the family's best self spell's name
    /// (cached); none the first time a family has no castable spell (then
    /// echoed and marked done), `unknown` after.
    fn best_available_spell(&mut self, cx: &mut Ctx<'_>, family: Family) -> Option<String> {
        if let Some(name) = self.spell_cache.get(&family) {
            return Some(name.clone());
        }
        let best = spells::best_known_spell_by_class(cx, family, true, spells::NO_LEVEL_LIMIT);
        let family_text = spells::family_to_string(family);
        let name = match best {
            Some(spell) => spell.name,
            None if !self.casted_spells.contains(&family_text) => {
                cx.echo(&format!("I don't know any spell for family: {family_text}"));
                self.casted_spells.push(family_text);
                return None;
            }
            None => "unknown".to_owned(),
        };
        self.spell_cache.insert(family, name.clone());
        Some(name)
    }

    fn think_now(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) -> Result<(), String> {
        if self.done_casting {
            let mode = self.bundle.borrow().craft_mode();
            if mode != CraftMode::Buff && !cx.ensure_combat_state(CombatMode::Peace) {
                return Ok(());
            }
            let seconds = i32::try_from((cx.now - self.first_thought) / 1000).unwrap_or(i32::MAX);
            stats::add_time_spent_self_buffing(cx, seconds);
            let next = BotBuffingFinishedState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
            return Ok(());
        }
        if !cx.ensure_combat_state(CombatMode::Magic) {
            return Ok(());
        }
        if !spells::try_ensure_enough_stamina(cx, self.ready_to_cast)?
            || !spells::try_ensure_enough_mana(cx, self.ready_to_cast)?
        {
            self.ready_to_cast = false;
            return Ok(());
        }
        self.refresh_wanted_spells(cx);
        let level = Self::skill_level(cx);
        if self.current_skill_level != level {
            self.spell_cache = OrderedMap::new();
            self.current_skill_level = level;
        }
        if self
            .started_casting
            .is_none_or(|t| cx.now - t > CAST_WAIT_MS)
        {
            self.ready_to_cast = true;
        }
        let force = self.bundle.borrow().force_buff_mode();
        for family in self.wanted_spells.clone() {
            if family == spells::family::UNKNOWN {
                continue;
            }
            let enchantment = self.best_available_spell(cx, family);
            if enchantment
                .as_ref()
                .is_some_and(|e| self.casted_spells.contains(e))
            {
                continue;
            }
            if self
                .casted_spells
                .contains(&spells::family_to_string(family))
            {
                continue;
            }
            if spells::does_spell_need_refresh(cx, enchantment.as_deref()) || force {
                let spell_id = spells::id_from_name(cx, enchantment.as_deref());
                let spell = cx.game.spell(spell_id);
                if !self.ready_to_cast {
                    if *cx.bot.config.v.bot.fast_cast_self_buffs.get() {
                        let Some(spell) = spell else {
                            return Err(spells::NO_RECOVERY_SPELL.to_owned());
                        };
                        if spell.school == school::CREATURE || spell.school == school::LIFE {
                            cx.stop_moving();
                        }
                    }
                    return Ok(());
                }
                self.ready_to_cast = false;
                self.currently_casting = enchantment.unwrap_or_default();
                self.started_casting = Some(cx.now);
                let me = cx.my_id();
                cx.game.cast(spell_id, me);
                return Ok(());
            }
        }
        self.done_casting = true;
        Ok(())
    }
}

impl State for BotBuffingEnsureBuffedState {
    fn name(&self) -> &'static str {
        "BotBuffing_EnsureBuffedState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.refresh_wanted_spells(cx);
        self.current_skill_level = Self::skill_level(cx);
        if self.bundle.borrow().force_buff_mode() {
            self.needs_buffs = true;
        } else {
            for family in self.wanted_spells.clone() {
                let name = self.best_available_spell(cx, family);
                if spells::does_spell_need_refresh(cx, name.as_deref()) {
                    self.needs_buffs = true;
                    break;
                }
            }
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.last_thought <= THINK_MS {
            return;
        }
        self.last_thought = cx.now;
        if let Err(e) = self.think_now(machine, cx) {
            cx.exception("BotBuffing_EnsureBuffedState.Think", &e);
        }
    }

    fn on_event(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        match event {
            BotEvent::UseDone => self.ready_to_cast = true,
            BotEvent::Chat { text, .. } => {
                if text.starts_with(&format!("You cast {}", self.currently_casting)) {
                    self.casted_spells.push(self.currently_casting.clone());
                    stats::add_self_buffs_casted(cx, 1);
                    self.currently_casting.clear();
                } else if text.starts_with("Your spell fizzled.") {
                    stats::add_fizzle(cx);
                }
            }
            _ => {}
        }
    }
}
