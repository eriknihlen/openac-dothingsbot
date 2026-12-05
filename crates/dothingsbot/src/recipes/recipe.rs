//! Slice B2: `Lib/Recipes/Recipe.cs` and `RecipeStep.cs` (§4.3.1, §4.3.2):
//! a recipe's steps and its ingredient algebra.
//!
//! Stub: the signatures slice A calls; the bodies are B2's.

use super::IngredientList;
use crate::bot::Ctx;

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

/// A recipe.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Recipe {
    /// Its name.
    pub name: String,
    /// Its steps, in execution order.
    pub steps: Vec<RecipeStep>,
}

impl Recipe {
    /// `summary()`: the `recipe` command's reply.
    pub fn summary(&self, cx: &mut Ctx<'_>) -> String {
        let _ = cx;
        self.name.clone()
    }

    /// `GetSteps(ingredients)`.
    #[must_use]
    pub fn steps_for(&self, ingredients: &IngredientList) -> Vec<RecipeStep> {
        let _ = ingredients;
        Vec::new()
    }

    /// `GetFullIngredients`.
    #[must_use]
    pub fn full_ingredients(&self) -> IngredientList {
        IngredientList::default()
    }

    /// `HasAllIngredients`.
    #[must_use]
    pub fn has_all_ingredients(&self, ingredients: &IngredientList) -> bool {
        let _ = ingredients;
        false
    }

    /// `GetNeededIngredients`.
    #[must_use]
    pub fn needed_ingredients(&self, ingredients: &IngredientList) -> IngredientList {
        let _ = ingredients;
        IngredientList::default()
    }

    /// `GetAllToolsNeeded`: the tools of all steps the bot does not carry.
    pub fn all_tools_needed(&self, cx: &mut Ctx<'_>) -> Vec<String> {
        let _ = cx;
        Vec::new()
    }
}
