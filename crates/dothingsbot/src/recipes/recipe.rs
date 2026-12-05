//! `Lib/Recipes/Recipe.cs` and `RecipeStep.cs` (§4.3.1, §4.3.2): a
//! recipe's steps and its ingredient algebra.
//!
//! An ingredient set is what a customer may bring: set 1 is what the last
//! step alone needs, set 2 the last two steps, …, the last set the whole
//! recipe (an intermediate product counts as an ingredient of the later
//! steps). Tools (`tools.xml`) are never ingredients: the bot uses its own.

use std::rc::Rc;

use super::{IngredientList, ToolLists};
use crate::bot::Ctx;
use crate::game::{BoolKey, Game, GameObject, ObjectId};
use crate::util;

/// One step (`RecipeStep`), with the XML's attributes.
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct RecipeStep {
    pub use_: String,
    pub on: String,
    pub result: String,
    pub skill: String,
    pub difficulty: i32,
    pub success_message: String,
    pub fail_message: String,
    pub success_wcid: i32,
    pub fail_wcid: i32,
    pub success_amount: i32,
    pub fail_amount: i32,
    pub success_destroy_source_amount: i32,
    pub success_destroy_target_amount: i32,
    pub fail_destroy_source_amount: i32,
    pub fail_destroy_target_amount: i32,
}

impl RecipeStep {
    /// `GetUseItem(bundle)`: the first of `items` named as the step's `use`.
    pub fn use_item(&self, game: &mut dyn Game, items: &[ObjectId]) -> Option<GameObject> {
        items
            .iter()
            .filter_map(|id| game.object(*id))
            .find(|o| o.name == self.use_)
    }

    /// `GetTargetItem(bundle, useItem)`: for `DYEABLE_ITEM` the first
    /// dyeable item, else the first item named as the step's `on` that is
    /// not the use item; none without a use item.
    pub fn target_item(
        &self,
        game: &mut dyn Game,
        items: &[ObjectId],
        use_item: Option<&GameObject>,
    ) -> Option<GameObject> {
        let use_item = use_item?;
        let objects: Vec<GameObject> = items.iter().filter_map(|id| game.object(*id)).collect();
        if self.on == "DYEABLE_ITEM"
            && let Some(o) = objects
                .iter()
                .find(|o| o.bool_value(BoolKey::Dyeable, false))
        {
            return Some(o.clone());
        }
        objects
            .into_iter()
            .find(|o| o.name == self.on && o.id != use_item.id)
    }
}

/// A recipe.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Recipe {
    /// Its name.
    pub name: String,
    /// Its steps, in execution order.
    pub steps: Vec<RecipeStep>,
    /// The tool lists it was loaded with (`Recipes.allTools`/`tools`).
    pub tools: Rc<ToolLists>,
}

impl Recipe {
    /// A recipe with no tool lists (every name an ingredient).
    #[must_use]
    pub fn new(name: &str, steps: Vec<RecipeStep>) -> Self {
        Self {
            name: name.to_owned(),
            steps,
            tools: Rc::default(),
        }
    }

    fn is_tool(&self, name: &str) -> bool {
        self.tools.all_tools.iter().any(|t| t == name)
    }

    /// `GetSkillsNeeded`: each skill's highest difficulty, in first-use
    /// order.
    #[must_use]
    pub fn skills_needed(&self) -> Vec<(String, i32)> {
        let mut skills: Vec<(String, i32)> = Vec::new();
        for step in &self.steps {
            match skills.iter_mut().find(|(s, _)| *s == step.skill) {
                Some((_, d)) => {
                    if *d < step.difficulty {
                        *d = step.difficulty;
                    }
                }
                None => skills.push((step.skill.clone(), step.difficulty)),
            }
        }
        skills
    }

    /// `summary()`: the `recipe` command's reply,
    /// `{name} ({skill difficulty …}) Ingredients: {full ingredients}` and
    /// ` (I'm missing tools: …)` when the bot lacks one.
    pub fn summary(&self, cx: &mut Ctx<'_>) -> String {
        let skills: Vec<String> = self
            .skills_needed()
            .iter()
            .map(|(s, d)| format!("{s} {d}"))
            .collect();
        let mut tools: Vec<String> = Vec::new();
        for step in &self.steps {
            if self.is_tool(&step.use_) && !tools.contains(&step.use_) {
                tools.push(step.use_.clone());
            }
            if self.is_tool(&step.on) && !tools.contains(&step.on) {
                tools.push(step.on.clone());
            }
        }
        let mut summary = format!(
            "{} ({}) Ingredients: {}",
            self.name,
            skills.join(" "),
            self.full_ingredients().summary()
        );
        let missing = self.tools_needed_of(cx, &tools);
        if !missing.is_empty() {
            summary.push_str(&format!(" (I'm missing tools: {})", missing.join(", ")));
        }
        summary
    }

    /// `GetSteps(ingredients)`: the last `i` steps (in execution order) for
    /// the first ingredient set `i` the list holds; none when it holds none.
    #[must_use]
    pub fn steps_for(&self, ingredients: &IngredientList) -> Vec<RecipeStep> {
        for (i, set) in self.ingredient_sets().iter().enumerate() {
            if ingredients.contains_all_of(set) {
                let mut steps: Vec<RecipeStep> =
                    self.steps.iter().rev().take(i + 1).cloned().collect();
                steps.reverse();
                return steps;
            }
        }
        Vec::new()
    }

    /// `GetFullIngredients`: every non-tool `use` and `on` of every step,
    /// less one of each earlier step's result.
    #[must_use]
    pub fn full_ingredients(&self) -> IngredientList {
        self.ingredient_sets().pop().unwrap_or_default()
    }

    /// `GetIngredientSets`: walking the steps last to first, the list after
    /// each step.
    #[must_use]
    pub fn ingredient_sets(&self) -> Vec<IngredientList> {
        let mut sets = Vec::new();
        let mut ingredients = IngredientList::default();
        let mut last_step = true;
        for step in self.steps.iter().rev() {
            if !self.is_tool(&step.use_) {
                ingredients.add(&step.use_, 1);
            }
            if !self.is_tool(&step.on) {
                ingredients.add(&step.on, 1);
            }
            if !last_step && ingredients.contains(&step.result) {
                ingredients.remove(&step.result, 1);
            }
            last_step = false;
            sets.push(ingredients.clone());
        }
        sets
    }

    /// `HasAllIngredients`: the list covers some ingredient set.
    #[must_use]
    pub fn has_all_ingredients(&self, ingredients: &IngredientList) -> bool {
        self.ingredient_sets()
            .iter()
            .any(|set| ingredients.contains_all_of(set))
    }

    /// `MatchesIngredients`: the list covers some ingredient set with
    /// exactly as many distinct names.
    #[must_use]
    pub fn matches_ingredients(&self, ingredients: &IngredientList) -> bool {
        self.ingredient_sets().iter().any(|set| {
            ingredients.contains_all_of(set) && ingredients.key_count() == set.key_count()
        })
    }

    /// `GetNeededIngredients`: nothing when some set is covered, else what
    /// the last (whole-recipe) set still lacks.
    #[must_use]
    pub fn needed_ingredients(&self, ingredients: &IngredientList) -> IngredientList {
        let mut results = IngredientList::default();
        for set in self.ingredient_sets() {
            let mut remaining = set.clone();
            for (name, count) in ingredients.entries() {
                let take = count.min(remaining.count_of(name));
                remaining.remove(name, take);
            }
            if remaining.count() == 0 {
                return IngredientList::default();
            }
            results = remaining;
        }
        results
    }

    /// `GetAllToolsNeeded`: the steps' tools that are not among the tools
    /// some recipe uses. Every recipe's tools are among those, so this is
    /// always empty, as in the original.
    pub fn all_tools_needed(&self, cx: &mut Ctx<'_>) -> Vec<String> {
        let _ = cx;
        let used = |name: &str| self.tools.tools.iter().any(|t| t == name);
        let mut needed = Vec::new();
        for step in &self.steps {
            if self.is_tool(&step.use_) && !used(&step.use_) {
                needed.push(step.use_.clone());
            }
            if self.is_tool(&step.on) && !used(&step.on) {
                needed.push(step.on.clone());
            }
        }
        needed
    }

    /// `GetToolsNeeded(List<string>)`: the tools the bot does not carry
    /// (main pack or one side pack deep).
    pub fn tools_needed_of(&self, cx: &mut Ctx<'_>, tools: &[String]) -> Vec<String> {
        let me = cx.my_id();
        tools
            .iter()
            .filter(|t| !util::has_item(cx.game, me, t))
            .cloned()
            .collect()
    }

    /// `GetToolsNeeded(IngredientList)`: the tools of the steps for these
    /// ingredients that the bot does not carry (each step's, repeats kept).
    pub fn tools_needed_for(&self, cx: &mut Ctx<'_>, ingredients: &IngredientList) -> Vec<String> {
        let me = cx.my_id();
        let mut needed = Vec::new();
        for step in self.steps_for(ingredients) {
            if self.is_tool(&step.use_) && !util::has_item(cx.game, me, &step.use_) {
                needed.push(step.use_.clone());
            }
            if self.is_tool(&step.on) && !util::has_item(cx.game, me, &step.on) {
                needed.push(step.on.clone());
            }
        }
        needed
    }
}
