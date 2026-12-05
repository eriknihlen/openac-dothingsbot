//! `BotCraftingState` (§4.3.5, §4.3.6): identifies the customer's items,
//! finds the recipe (asking the customer to pick when several fit), runs
//! every step with the bot's own tools, answers the craft questions (asking
//! the customer unless they said `always`, or at 100 % when the craft
//! bot's skip setting is on), stacks what it makes, and gives everything
//! back. A long session can hit its time limit or pause for a tinker,
//! buff or lost-items job and resume later.
//!
//! Kept as the original: every object created during the session is taken
//! as the customer's (gifts and loot too); `go`, `always`, `cancel` and
//! the recipe numbers are taken from anyone; the prompt reads `I have a
//! …'. Respond with …` (a stray quote); the time-limit message multiplies
//! the limit by 1000; a step without a success message never completes.

use openac_plugin_compat::number::{NumberStyles, parse_i32};

use crate::bot::{Ctx, Shared};
use crate::bundle::{BundleRef, CraftMode};
use crate::commands;
use crate::fsm::{Machine, State};
use crate::game::{BotEvent, LongKey, ObjectChange, ObjectId};
use crate::recipes::{self, Recipe, RecipeStep};
use crate::states::finish::BotFinishState;
use crate::states::tinkering_try_success::{CRAFT_CONFIRMATION, parse_percent_confirmation};
use crate::states::trading::BotTradingState;
use crate::util;

const NULL_REFERENCE: &str = "Object reference not set to an instance of an object.";

/// `BotCraftingState`.
#[derive(Debug)]
pub struct BotCraftingState {
    bundle: BundleRef,
    is_running: bool,
    /// Subscribed to its events (from `enter` to `exit`).
    listening: bool,
    last_action: i64,
    action_count: i32,
    steps: Option<Vec<RecipeStep>>,
    needs_choice: bool,
    loaded_recipes: bool,
    recipe: Option<Recipe>,
    recipes: Vec<Recipe>,
    should_craft: bool,
    is_crafting: bool,
    should_pause: bool,
    stack_these: Vec<ObjectId>,
    items_awaiting_identity: Vec<ObjectId>,
    waiting_for_item: String,
    needs_confirmation: bool,
    needs_yes_click: bool,
    got_crafting_success_dialog_at: i64,
    skip_confirmations: bool,
    first_thought: i64,
    last_thought: i64,
    finished_at: i64,
    did_finish: bool,
}

impl BotCraftingState {
    /// `new BotCraftingState(itemBundle)`: the job type becomes `craft`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        bundle.borrow_mut().set_job_type("craft");
        Self {
            bundle,
            is_running: false,
            listening: false,
            last_action: cx.now,
            action_count: 0,
            steps: None,
            needs_choice: false,
            loaded_recipes: false,
            recipe: None,
            recipes: Vec::new(),
            should_craft: false,
            is_crafting: false,
            should_pause: false,
            stack_these: Vec::new(),
            items_awaiting_identity: Vec::new(),
            waiting_for_item: String::new(),
            needs_confirmation: false,
            needs_yes_click: false,
            got_crafting_success_dialog_at: cx.now,
            skip_confirmations: false,
            first_thought: cx.now,
            last_thought: cx.now,
            finished_at: cx.now,
            did_finish: false,
        }
    }

    fn owner(&self) -> String {
        self.bundle.borrow().owner()
    }

    /// The `1) Name 2) Name …` choices.
    fn recipe_choices(&self) -> Vec<String> {
        self.recipes
            .iter()
            .enumerate()
            .map(|(i, r)| format!("{}) {}", i + 1, r.name))
            .collect()
    }

    fn set_player_recipe(&self, name: &str) {
        if let Some(d) = self.bundle.borrow_mut().player_data.as_mut() {
            name.clone_into(&mut d.recipe);
        }
    }

    /// `FindRecipes`.
    fn find_recipes(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.loaded_recipes = true;
        self.recipes = {
            let b = self.bundle.borrow();
            recipes::find_by_item_bundle(cx, &b)
        };
        let ingredients = self.bundle.borrow().ingredient_list(cx);
        self.bundle
            .borrow_mut()
            .set_recipe_ingredient_list(&ingredients);
        let owner = self.owner();
        if self.recipes.len() > 1 {
            self.needs_choice = true;
            let choices = self.recipe_choices();
            cx.tell(
                &owner,
                "I am able to make multiple recipes with those ingredients.  Please respond with a number from the following list of recipes to make: ",
            );
            cx.tell(&owner, &choices.join(" "));
        } else if self.recipes.len() == 1 {
            let recipe = self.recipes[0].clone();
            self.set_player_recipe(&recipe.name);
            self.recipe = Some(recipe);
            self.should_craft = true;
        } else {
            cx.tell(
                &owner,
                "Something went wrong and I don't know a recipe for that I guess... ",
            );
            self.bail(machine, cx);
        }
    }

    /// `ShouldPause`.
    fn should_pause_now(&self, cx: &Ctx<'_>) -> bool {
        let limit = *cx
            .bot
            .config
            .v
            .craft_bot
            .limit_crafting_sessions_to_seconds
            .get();
        if limit > 0 && cx.now - self.first_thought > i64::from(limit) * 1000 {
            return true;
        }
        *cx.bot.config.v.craft_bot.pause_session_for_other_jobs.get()
            && higher_priority_job_queued(cx.bot)
    }

    /// `DoPause`.
    fn do_pause(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let limit = *cx
            .bot
            .config
            .v
            .craft_bot
            .limit_crafting_sessions_to_seconds
            .get();
        let owner = self.owner();
        if limit > 0 && cx.now - self.first_thought > i64::from(limit) * 1000 {
            // `(ulong)(limit * 1000)` seconds: a thousand times too long.
            #[allow(clippy::cast_sign_loss)]
            let seconds = limit.wrapping_mul(1000) as u64;
            let friendly = util::friendly_time_secs(seconds, false);
            cx.echo(&format!(
                "Crafting session has hit its time limit of {friendly}"
            ));
            cx.tell(
                &owner,
                &format!(
                    "Your crafting session has hit the session time limit of {friendly}, please come pick up your items."
                ),
            );
            self.bail(machine, cx);
            return;
        }
        if *cx.bot.config.v.craft_bot.pause_session_for_other_jobs.get()
            && higher_priority_job_queued(cx.bot)
        {
            cx.tell(
                &owner,
                "I am pausing your crafting job for a higher priority job, I'll message you when your job is finished.",
            );
            self.bundle.borrow_mut().pause(cx);
            let next = BotFinishState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
            self.is_running = false;
        }
    }

    /// `Bail`: give back what is left, or close the job.
    fn bail(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.should_craft = false;
        self.is_running = false;
        let has_items = !self.bundle.borrow().items().is_empty();
        if has_items {
            self.bundle
                .borrow_mut()
                .set_craft_mode(CraftMode::GiveBackItems);
            let next = BotTradingState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        } else {
            let next = BotFinishState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        }
    }

    fn on_command(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, command: &str) {
        self.last_action = cx.now;
        let owner = self.owner();
        if command == "cancel" {
            cx.tell(&owner, "I am cancelling this crafting session.");
            cx.click_no();
            self.bail(machine, cx);
            return;
        }
        if self.needs_confirmation {
            if command == "go" {
                self.needs_confirmation = false;
                cx.click_yes();
            } else if command == "always" {
                self.skip_confirmations = true;
                self.needs_confirmation = false;
                cx.click_yes();
            }
        } else if self.needs_choice {
            let choices = self.recipe_choices();
            if let Some(choice) = parse_i32(command, NumberStyles::INTEGER)
                && choice >= 1
                && usize::try_from(choice).is_ok_and(|c| c <= self.recipes.len())
            {
                self.needs_choice = false;
                let recipe = self.recipes[usize::try_from(choice - 1).unwrap_or(0)].clone();
                self.set_player_recipe(&recipe.name);
                self.recipe = Some(recipe);
                self.should_craft = true;
                return;
            }
            let me = cx.my_name();
            cx.tell(
                &owner,
                &format!(
                    "Invalid choice, please respond with a number from this list: eg '/tell {me}, 1'"
                ),
            );
            cx.tell(&owner, &choices.join(" "));
        }
    }

    fn on_chat(&mut self, cx: &mut Ctx<'_>, text: &str) {
        let Some(step) = self.bundle.borrow_mut().current_recipe_step(cx) else {
            return;
        };
        if text.starts_with(&step.success_message) {
            cx.debug(&format!("Got Success Message: {}", step.success_message));
            let mut b = self.bundle.borrow_mut();
            if step.success_destroy_source_amount > 0 {
                b.recipe_ingredients
                    .remove(&step.use_, step.success_destroy_source_amount);
            }
            if step.success_destroy_target_amount > 0 {
                b.recipe_ingredients
                    .remove(&step.on, step.success_destroy_target_amount);
            }
            b.recipe_ingredients.add(&step.result, step.success_amount);
            if !b.recipe_steps.is_empty() {
                b.recipe_steps.remove(0);
            }
            self.is_crafting = false;
            self.last_thought = cx.now + 300;
        } else if text.starts_with(&step.fail_message) {
            cx.debug(&format!("Got Fail Message: {}", step.fail_message));
            let summary = {
                let mut b = self.bundle.borrow_mut();
                if step.fail_destroy_source_amount > 0 {
                    b.recipe_ingredients
                        .remove(&step.use_, step.fail_destroy_source_amount);
                }
                if step.fail_destroy_target_amount > 0 {
                    b.recipe_ingredients
                        .remove(&step.on, step.fail_destroy_target_amount);
                }
                self.waiting_for_item.clear();
                if !b.recipe_steps.is_empty() {
                    b.recipe_steps.remove(0);
                }
                b.recipe_ingredients.summary()
            };
            self.is_crafting = false;
            self.last_thought = cx.now;
            let owner = self.owner();
            cx.tell(&owner, &format!("RecipeIngredients now: {summary}"));
        }
        let steps_left = self.bundle.borrow().has_recipe_steps_left();
        if self.is_running && !steps_left && self.should_pause_now(cx) {
            self.should_pause = true;
        }
    }

    fn on_confirmation(&mut self, cx: &mut Ctx<'_>, text: &str) {
        cx.echo(&format!("I got: {text}"));
        let Some((msg, percent)) = parse_percent_confirmation(text) else {
            cx.echo(&format!("Did not match: {text}"));
            return;
        };
        {
            let mut b = self.bundle.borrow_mut();
            b.success_chance_full_string.clone_from(&msg);
            b.success_chance = percent;
        }
        if self.skip_confirmations
            || (percent >= 100.0
                && *cx
                    .bot
                    .config
                    .v
                    .craft_bot
                    .skip_max_success_confirmation
                    .get())
        {
            self.needs_confirmation = false;
            self.needs_yes_click = true;
            self.got_crafting_success_dialog_at = cx.now;
        } else {
            self.needs_confirmation = true;
            let owner = self.owner();
            cx.tell(
                &owner,
                &format!("I {msg}'. Respond with 'go', 'always', or 'cancel'."),
            );
        }
    }

    fn on_created(&mut self, cx: &mut Ctx<'_>, id: ObjectId) {
        // Called for its side effect (the steps recomputed), as the original.
        let _ = self.bundle.borrow_mut().current_recipe_step(cx);
        let Some(new) = cx.game.object(id) else {
            return;
        };
        if cx.bot.recipes.is_tool(&new.name) {
            return;
        }
        let items = self.bundle.borrow().items();
        if items.contains(&id) {
            return;
        }
        if let Some(d) = self.bundle.borrow_mut().player_data.as_mut() {
            d.item_ids.push(id);
        }
        self.bundle.borrow_mut().save_player_data(cx);
        let items = self.bundle.borrow().items();
        for item in items {
            if cx.game.object(item).is_some_and(|o| o.name == new.name) {
                self.stack_these.push(id);
            }
        }
    }

    /// One stacking move, when one is due (true: the pass ends here).
    fn stack(&mut self, cx: &mut Ctx<'_>) -> bool {
        let items = self.bundle.borrow().items();
        for stack_this in self.stack_these.clone() {
            let Some(this) = cx.game.object(stack_this) else {
                continue;
            };
            for stack_to in &items {
                let Some(to) = cx.game.object(*stack_to) else {
                    continue;
                };
                if to.name == this.name
                    && to.id != this.id
                    && to.long(LongKey::StackMax, 0) - to.long(LongKey::StackCount, 0)
                        >= this.long(LongKey::StackCount, 0)
                {
                    let slot = to.long(LongKey::Slot, 0);
                    let Shared { stacker, log, .. } = &mut *cx.bot;
                    stacker.try_stack_item_to(cx.game, log, &to, &this, slot);
                    return true;
                }
            }
        }
        false
    }

    fn finish_now(&mut self, cx: &Ctx<'_>) {
        self.did_finish = true;
        self.finished_at = cx.now;
    }

    /// The pass every 300 ms.
    fn craft(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if !self.should_craft {
            return;
        }
        let owner = self.owner();
        if self.steps.is_none() {
            let Some(recipe) = self.recipe.clone() else {
                cx.exception("BotCraftingState.Think", NULL_REFERENCE);
                return;
            };
            self.bundle.borrow_mut().set_recipe(cx, recipe.clone());
            let ingredients = self.bundle.borrow().ingredient_list(cx);
            self.steps = Some(recipe.steps_for(&ingredients));
            let ingredients = self.bundle.borrow().ingredient_list(cx);
            let tools = recipe.tools_needed_for(cx, &ingredients);
            if !tools.is_empty() {
                let display = tools.join(", ");
                if tools.len() > 1 {
                    cx.tell(
                        &owner,
                        &format!(
                            "I am missing the tools '{display}' in order to craft '{}'.  For information on where to get a tool, tell me 'tool {}'",
                            recipe.name, tools[0]
                        ),
                    );
                } else {
                    let location = recipes::tool_location(cx, Some(&tools[0]));
                    cx.tell(
                        &owner,
                        &format!(
                            "I am missing the tools '{display}' in order to craft '{}'.  {location}",
                            recipe.name
                        ),
                    );
                }
                self.bail(machine, cx);
                return;
            }
            if !self.bundle.borrow().was_paused {
                cx.tell(
                    &owner,
                    &format!("I will craft the following recipe: {}", recipe.name),
                );
            }
        }
        if self.is_crafting || cx.game.is_busy() {
            return;
        }
        if self.stack(cx) {
            return;
        }
        if self.should_pause {
            self.do_pause(machine, cx);
            return;
        }
        let step = self.bundle.borrow_mut().current_recipe_step(cx);
        let Some(step) = step else {
            self.finish_now(cx);
            return;
        };
        let (use_is_tool, on_is_tool) = (
            cx.bot.recipes.is_tool(&step.use_),
            cx.bot.recipes.is_tool(&step.on),
        );
        let (has_use, has_on) = {
            let b = self.bundle.borrow();
            (
                b.recipe_ingredients.contains(&step.use_),
                b.recipe_ingredients.contains(&step.on),
            )
        };
        if !use_is_tool && !has_use {
            cx.debug(&format!("I ran out of {}.", step.use_));
            self.finish_now(cx);
            return;
        }
        if !on_is_tool && !has_on {
            cx.debug(&format!("I ran out of {}.", step.on));
            self.finish_now(cx);
            return;
        }
        let items = self.bundle.borrow().items();
        let use_item = if use_is_tool {
            util::get_inventory_item_by_name(cx.game, &step.use_)
        } else {
            step.use_item(cx.game, &items)
        };
        let target_item = if on_is_tool {
            util::get_inventory_item_by_name(cx.game, &step.on)
        } else {
            step.target_item(cx.game, &items, use_item.as_ref())
        };
        let (Some(use_item), Some(target_item)) = (use_item, target_item) else {
            if cx.now - self.last_action > 10_000 {
                cx.tell(
                    &owner,
                    &format!(
                        "Something went wrong, could not find items to work on... {} {}",
                        step.use_, step.on
                    ),
                );
                self.bail(machine, cx);
            }
            return;
        };
        let shown = |b: bool| if b { "True" } else { "False" };
        cx.debug(&format!(
            "Using {}({}) on {}({}) to get {}",
            step.use_,
            shown(use_item.has_id_data),
            step.on,
            shown(target_item.has_id_data),
            step.result
        ));
        self.waiting_for_item.clone_from(&step.result);
        cx.game.apply_item(use_item.id, target_item.id);
        self.is_crafting = true;
        self.last_action = cx.now;
        self.action_count += 1;
    }
}

/// A tinkering, buffing or lost-items job waits in the queue.
fn higher_priority_job_queued(shared: &Shared) -> bool {
    commands::has_tinkering_job_in_queue(shared)
        || commands::has_buffing_job_in_queue(shared)
        || commands::has_lost_items_job_in_queue(shared)
}

impl State for BotCraftingState {
    fn name(&self) -> &'static str {
        "BotCraftingState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.listening = true;
        self.is_running = true;
        cx.click_no();
        let was_paused = self.bundle.borrow().was_paused;
        if was_paused {
            self.should_craft = true;
            let name = self
                .bundle
                .borrow()
                .player_data
                .as_ref()
                .map(|d| d.recipe.clone())
                .unwrap_or_default();
            self.recipe = recipes::find_by_name(&cx.bot.recipes, Some(&name))
                .ok()
                .flatten()
                .cloned();
            self.bundle.borrow_mut().recipe = self.recipe.clone();
            if self.recipe.is_none() {
                // The original's null recipe failed here; the recipes are
                // looked up again on the next pass.
                cx.exception("BotCraftingState.Enter", NULL_REFERENCE);
                return;
            }
            let valid = self.bundle.borrow().valid_recipe_ingredients(cx);
            self.bundle.borrow_mut().set_recipe_ingredient_list(&valid);
            self.loaded_recipes = true;
        } else {
            let items = self.bundle.borrow().items();
            for id in items {
                let Some(o) = cx.game.object(id) else {
                    cx.exception("BotCraftingState.Enter", NULL_REFERENCE);
                    return;
                };
                if !o.has_id_data {
                    self.items_awaiting_identity.push(o.id);
                    cx.game.request_id(o.id);
                }
            }
            if self.items_awaiting_identity.is_empty() {
                self.find_recipes(machine, cx);
            }
        }
    }

    fn exit(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>) {
        self.is_running = false;
        self.listening = false;
    }

    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        if !self.listening {
            return;
        }
        match event {
            BotEvent::Command(command) => self.on_command(machine, cx, &command.command),
            BotEvent::Chat { text, .. } => self.on_chat(cx, text),
            BotEvent::ServerConfirmation(c) if c.kind == CRAFT_CONFIRMATION => {
                self.on_confirmation(cx, &c.text);
            }
            BotEvent::ObjectCreated { id } => self.on_created(cx, *id),
            BotEvent::ObjectChanged {
                id,
                change: ObjectChange::IdentReceived,
            } => {
                if let Some(at) = self.items_awaiting_identity.iter().position(|i| i == id) {
                    self.items_awaiting_identity.remove(at);
                }
            }
            _ => {}
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if !self.is_running {
            return;
        }
        if self.did_finish && cx.now - self.finished_at > 2000 {
            let owner = self.owner();
            let elapsed = util::friendly_time_ms(cx.now - self.first_thought, false);
            cx.tell(
                &owner,
                &format!(
                    "Your craft session has finished, I crafted {} items in {elapsed}.",
                    self.action_count
                ),
            );
            self.bail(machine, cx);
            return;
        }
        if self.did_finish {
            return;
        }
        if cx.now - self.last_action > 15_000 {
            let owner = self.owner();
            cx.tell(&owner, "The crafting request timed out.");
            self.bail(machine, cx);
            return;
        }
        if !self.items_awaiting_identity.is_empty() {
            return;
        }
        if !self.loaded_recipes {
            self.find_recipes(machine, cx);
        }
        if self.needs_yes_click {
            if cx.now - self.got_crafting_success_dialog_at > 100 {
                self.needs_yes_click = false;
                cx.click_yes();
            } else {
                return;
            }
        }
        if cx.now - self.last_thought > 300 {
            self.last_thought = cx.now;
            self.craft(machine, cx);
        }
    }
}
