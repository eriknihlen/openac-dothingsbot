//! `BotBuffState` (§4.1.7): buffing a customer.
//!
//! Enter: finds the customer (the last Player object with the owner's
//! name; none → `BotFinishState`), then builds the spell list: a resumed
//! job's saved `buffIds`; a TreeStats fetch for `buff`; or, for each
//! requested profile, the best targeted spell of each of its families at
//! most `LimitBuffLevel`. Every 300 ms it casts the next spell not cast
//! nor skipped, at most once a second, giving a spell up after 16
//! attempts; banes only for a customer carrying a shield (unless
//! `AlwaysEnableBanes`), retried once after the warning; a customer
//! further than 30 m away or gone ends it; `cancel` from the owner ends
//! it. Done: peace mode, the summary told (only when something was cast),
//! `BotFinishState`.
//!
//! Kept as the original: the summary with both fizzles and components
//! reads `… time and  and burned: …` (§9 #7); before the first cast
//! attempt any `You cast ` line counts as a cast; the spell list left is
//! saved to the customer's file after every cast, so a crash resumes it.

use crate::bot::Ctx;
use crate::buffs::BuffProfile;
use crate::buffs::treestats::TreeStatsFetch;
use crate::bundle::{BundleRef, EquipMode};
use crate::chat;
use crate::fsm::{Machine, State};
use crate::game::{BotEvent, CombatMode, ObjectClass, ObjectId};
use crate::spells;
use crate::states::finish::BotFinishState;
use crate::stats;
use crate::util::{self, OrderedMap};

/// Think at most this often, milliseconds.
const THINK_MS: i64 = 300;
/// At most one cast this often, milliseconds.
const CAST_INTERVAL_MS: i64 = 1000;
/// A spell is given up after more attempts than this.
const MAX_CAST_ATTEMPTS: i32 = 15;
/// The customer must stay this close, metres.
const MAX_DISTANCE_M: f64 = 30.0;

/// The burned-components line's prefix.
const COMPONENTS_PREFIX: &str = "The spell consumed the following components: ";

/// `BotBuffState`.
#[derive(Debug)]
pub struct BotBuffState {
    bundle: BundleRef,
    skipped_enchantments: Vec<i32>,
    buff_ids: Vec<i32>,
    casted_enchantments: Vec<Option<String>>,
    casting_spell_name: Option<String>,
    started_buffing: i64,
    fizzle_counter: i32,
    burned_components: OrderedMap<String, i32>,
    target_id: ObjectId,
    waiting_for_tree_stats_data: bool,
    tree_stats: Option<TreeStatsFetch>,
    done_casting: bool,
    has_warned_about_shield: bool,
    retried_banes: bool,
    last_thought: i64,
    last_casted: i64,
    cast_count: i32,
    profile_count: i32,
    listening: bool,
}

impl BotBuffState {
    /// `new BotBuffState(itemBundle)`: the job type becomes `buff`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        bundle.borrow_mut().set_job_type("buff");
        Self {
            bundle,
            skipped_enchantments: Vec::new(),
            buff_ids: Vec::new(),
            casted_enchantments: Vec::new(),
            casting_spell_name: Some(String::new()),
            started_buffing: cx.now,
            fizzle_counter: 0,
            burned_components: OrderedMap::new(),
            target_id: 0,
            waiting_for_tree_stats_data: false,
            tree_stats: None,
            done_casting: false,
            has_warned_about_shield: false,
            retried_banes: false,
            last_thought: cx.now,
            last_casted: cx.now,
            cast_count: 0,
            profile_count: 0,
            listening: false,
        }
    }

    /// The spells to cast (the job's list, cast ones included).
    #[must_use]
    pub fn buff_ids(&self) -> &[i32] {
        &self.buff_ids
    }

    fn owner(&self) -> String {
        self.bundle.borrow().owner()
    }

    /// `SaveBuffState`: the spells not yet cast nor skipped saved to the
    /// customer's file.
    fn save_buff_state(&mut self, cx: &mut Ctx<'_>) {
        let mut ids = Vec::new();
        for &id in &self.buff_ids {
            let name = spells::name_from_id(cx, id);
            if self.casted_enchantments.contains(&name) || self.skipped_enchantments.contains(&id) {
                continue;
            }
            ids.push(id);
        }
        let mut b = self.bundle.borrow_mut();
        if let Some(d) = b.player_data.as_mut() {
            d.buff_ids = ids;
        }
        b.save_player_data(cx);
    }

    /// `AddProfile(buffProfile)`.
    fn add_profile(&mut self, cx: &mut Ctx<'_>, profile: &BuffProfile) {
        let limit = *cx.bot.config.v.buff_bot.limit_buff_other_level.get();
        let mut has_spells = false;
        for &family in &profile.family_ids {
            let Some(spell) = spells::best_known_spell_by_class(cx, family, false, limit) else {
                cx.echo(&format!(
                    "I dont know any spell for: {}",
                    spells::family_to_string(family)
                ));
                continue;
            };
            if !self.buff_ids.contains(&spell.id) {
                self.buff_ids.push(spell.id);
                has_spells = true;
            }
        }
        if has_spells {
            self.profile_count += 1;
        }
    }

    fn think_casting(&mut self, cx: &mut Ctx<'_>) -> Result<(), String> {
        if !cx.ensure_combat_state(CombatMode::Magic) {
            return Ok(());
        }
        if !spells::try_ensure_enough_stamina(cx, true)? {
            return Ok(());
        }
        if !spells::try_ensure_enough_mana(cx, true)? {
            return Ok(());
        }
        let owner = self.owner();
        let too_far = match cx.game.object(self.target_id) {
            None => true,
            Some(_) => {
                let me = cx.my_id();
                cx.game
                    .distance(me, self.target_id)
                    .is_none_or(|d| d > MAX_DISTANCE_M)
            }
        };
        if too_far {
            cx.tell(&owner, "You moved too far away, cancelling your buffs.");
            self.done_casting = true;
            return Ok(());
        }
        let always_banes = *cx.bot.config.v.buff_bot.always_enable_banes.get();
        let mut has_shield = false;
        if !always_banes {
            has_shield = cx.game.objects().iter().any(|o| {
                o.container == self.target_id
                    && (o.name.contains("Buckler") || o.name.contains("Shield"))
            });
        }
        for spell_id in self.buff_ids.clone() {
            let spell_name = spells::name_from_id(cx, spell_id);
            if self.casted_enchantments.contains(&spell_name)
                || self.skipped_enchantments.contains(&spell_id)
            {
                continue;
            }
            if self.cast_count > MAX_CAST_ATTEMPTS {
                self.cast_count = 0;
                self.casted_enchantments.push(spell_name);
                return Ok(());
            }
            self.casting_spell_name.clone_from(&spell_name);
            if !always_banes && spell_name.as_deref().unwrap_or_default().contains(" Bane") {
                if !has_shield && !self.has_warned_about_shield {
                    self.has_warned_about_shield = true;
                    cx.tell(
                        &owner,
                        "I cannot cast banes on you since you do not have a shield equipped.",
                    );
                }
                if !has_shield {
                    self.skipped_enchantments.push(spell_id);
                    continue;
                }
            }
            if cx.now - self.last_casted > CAST_INTERVAL_MS {
                self.last_casted = cx.now;
                cx.game.cast(spell_id, self.target_id);
                self.cast_count += 1;
            }
            return Ok(());
        }
        if self.has_warned_about_shield && !self.retried_banes {
            self.retried_banes = true;
            self.skipped_enchantments.clear();
            return Ok(());
        }
        self.done_casting = true;
        Ok(())
    }

    fn think_done(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if !cx.ensure_combat_state(CombatMode::Peace) {
            return;
        }
        self.bundle.borrow_mut().set_equip_mode(EquipMode::Idle);
        let owner = self.owner();
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let seconds = util::round_half_even((cx.now - self.started_buffing) as f64 / 1000.0) as i32;
        let count = self.casted_enchantments.len();
        let mut response = format!(
            "This session took {} to cast {count} buff{}",
            util::friendly_time_secs(u64::try_from(seconds).unwrap_or(0), false),
            if count == 1 { "" } else { "s" }
        );
        stats::add_player_time_spent_buffing(cx, &owner, seconds);
        stats::add_player_profiles_casted(cx, &owner, self.profile_count);
        let burned = !self.burned_components.is_empty();
        response.push_str(if self.fizzle_counter > 0 || burned {
            ","
        } else {
            "."
        });
        if self.fizzle_counter > 0 {
            let end = if burned { " and " } else { "." };
            response.push_str(&format!(
                " I fizzled {} time{}{end}",
                self.fizzle_counter,
                if self.fizzle_counter == 1 { "" } else { "s" }
            ));
        }
        if burned {
            let components: Vec<String> = self
                .burned_components
                .iter()
                .map(|(name, n)| format!("{name} *{n}"))
                .collect();
            response.push_str(&format!(
                "{}burned: {}.",
                if self.fizzle_counter > 0 {
                    " and "
                } else {
                    " I "
                },
                components.join(", ")
            ));
        }
        let (total_time, total_buffs) = {
            let b = self.bundle.borrow();
            b.player_data
                .as_ref()
                .map_or((0, 0), |d| (d.total_time_spent_buffing, d.total_buffs_cast))
        };
        response.push_str(&format!(
            " Your overall stats: Buffs: {total_buffs}, Time: {}",
            util::friendly_time_secs(total_time, false)
        ));
        if count > 0 {
            cx.tell(&owner, &response);
        }
        let next = BotFinishState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }
}

impl State for BotBuffState {
    fn name(&self) -> &'static str {
        "BotBuffState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let owner = self.owner();
        for o in cx.game.objects() {
            if o.name == owner && o.object_class == ObjectClass::Player {
                self.target_id = o.id;
            }
        }
        let player = if self.target_id == 0 {
            None
        } else {
            cx.game.object(self.target_id)
        };
        let Some(player) = player else {
            let next = BotFinishState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
            return;
        };
        self.bundle.borrow_mut().set_owner(&player.name);
        let owner = player.name.clone();
        let (was_paused, profiles) = {
            let b = self.bundle.borrow();
            (b.was_paused, b.buff_profiles().to_owned())
        };
        if was_paused {
            self.buff_ids = self
                .bundle
                .borrow()
                .player_data
                .as_ref()
                .map(|d| d.buff_ids.clone())
                .unwrap_or_default();
            let n = self.buff_ids.len();
            cx.tell(
                &owner,
                &format!(
                    "I am resuming your buffing session, I still have {n} buff{} left to cast on you",
                    if n == 1 { "" } else { "s" }
                ),
            );
        } else if profiles == "treestats" {
            self.waiting_for_tree_stats_data = true;
            self.tree_stats = Some(TreeStatsFetch::start(cx, &player.name));
        } else {
            let mut invalid: Vec<String> = Vec::new();
            let mut valid: Vec<String> = Vec::new();
            for profile in profiles.split(' ') {
                if !cx.bot.buffs.is_valid_profile(profile) {
                    invalid.push(profile.to_owned());
                    continue;
                }
                if !valid.iter().any(|v| v == profile) {
                    valid.push(profile.to_owned());
                    let Some(found) = cx.bot.buffs.get_profile(profile).cloned() else {
                        // An alias left over from an earlier load names a
                        // profile no longer loaded: the original's null
                        // reference ended Enter here, before it listened.
                        cx.exception(
                            "BotBuffState.Enter",
                            "Object reference not set to an instance of an object.",
                        );
                        return;
                    };
                    self.add_profile(cx, &found);
                }
            }
            if !invalid.is_empty() {
                cx.tell(
                    &owner,
                    &format!(
                        "The following profiles were invalid: {}",
                        invalid.join(", ")
                    ),
                );
            }
            cx.tell(
                &owner,
                &format!(
                    "Casting {} buffs on you ({})",
                    self.buff_ids.len(),
                    valid.join(", ")
                ),
            );
            self.save_buff_state(cx);
        }
        self.listening = true;
    }

    fn exit(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.listening = false;
        let heading = f64::from(*cx.bot.config.v.bot.default_heading.get());
        cx.game.face_heading(heading);
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.last_thought <= THINK_MS {
            return;
        }
        self.last_thought = cx.now;
        if self.waiting_for_tree_stats_data
            && let Some(fetch) = self.tree_stats.as_mut()
        {
            fetch.poll(cx.now);
            let Some(result) = fetch.result().cloned() else {
                return;
            };
            self.waiting_for_tree_stats_data = false;
            let owner = self.owner();
            if !result.profile.is_valid() {
                self.done_casting = true;
                cx.tell(
                    &owner,
                    "I was unable to load your profile from treestats. Try telling me 'profiles' to see what I can buff you with.",
                );
                return;
            }
            self.add_profile(cx, &result.profile);
            let last_updated = result.character.as_ref().map_or_else(
                || "unknown".to_owned(),
                |c| c.updated_at.clone().unwrap_or_default(),
            );
            cx.tell(
                &owner,
                &format!(
                    "Casting {} buffs on you, based on your treestats character profile (last updated {last_updated}).",
                    self.buff_ids.len()
                ),
            );
            self.save_buff_state(cx);
        }
        if self.done_casting {
            self.think_done(machine, cx);
        } else if let Err(e) = self.think_casting(cx) {
            cx.exception("BotBuffState.Think", &e);
        }
    }

    fn on_event(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        if let Some(fetch) = self.tree_stats.as_mut() {
            fetch.on_event(event);
        }
        if !self.listening {
            return;
        }
        let BotEvent::Chat { text, .. } = event else {
            return;
        };
        let owner = self.owner();
        if chat::is_player_tell(text) {
            let player = chat::source_of_chat(text);
            let command = chat::message_from_chat(text);
            if player == owner && command.as_deref() == Some("cancel") {
                cx.tell(&player, "Ok, cancelling your current buff queue.");
                self.done_casting = true;
                return;
            }
        }
        let casting = self.casting_spell_name.clone().unwrap_or_default();
        if text.starts_with(&format!("You cast {casting}")) {
            stats::add_player_buffs_casted(cx, &owner, 1);
            self.casted_enchantments
                .push(self.casting_spell_name.take());
            self.casting_spell_name = Some(String::new());
            self.cast_count = 0;
            self.last_casted = cx.now - 60_000;
            self.save_buff_state(cx);
        } else if text.starts_with("Your spell fizzled.") {
            self.fizzle_counter += 1;
            stats::add_player_fizzle(cx, &owner);
        } else if text.starts_with(COMPONENTS_PREFIX) {
            let components = text.replace(COMPONENTS_PREFIX, "");
            for component in components.trim().split(',') {
                let name = component.trim();
                stats::add_player_burned_component(cx, &owner, name, 1);
                self.burned_components.inc(name.to_owned(), 1);
            }
        }
    }
}
