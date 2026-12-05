//! Slice B2: the craft bot's data (`Lib/Recipes/Recipes.cs`, §4.3.1,
//! §4.3.2): `Resources/tools.xml` and `Resources/recipes.xml`, read at
//! each start, and the lookups the dispatcher and the craft state use.
//!
//! Stub: the signatures slice A calls; the bodies are B2's.

mod ingredients;
mod recipe;

pub use ingredients::IngredientList;
pub use recipe::{Recipe, RecipeStep};

use crate::bot::Ctx;

/// The loaded tools and recipes (`Recipes`' statics).
#[derive(Debug, Default)]
pub struct Recipes {
    /// Every recipe, in file order.
    pub recipes: Vec<Recipe>,
    /// Every tool name in `tools.xml`.
    pub all_tools: Vec<String>,
    /// The tools some recipe uses.
    pub tools: Vec<String>,
}

/// `Recipes.Init`: loads `tools.xml` and `recipes.xml` and echoes
/// `Loaded {n} recipes.`
pub fn init(cx: &mut Ctx<'_>) {
    let _ = cx;
}

/// `Recipes.FindByName`: case-insensitive exact name.
#[must_use]
pub fn find_by_name<'r>(recipes: &'r Recipes, name: &str) -> Option<&'r Recipe> {
    let _ = (recipes, name);
    None
}

/// `Recipes.GetToolLocation`: the tool's `whereToAcquire`, empty when
/// unknown.
pub fn tool_location(cx: &mut Ctx<'_>, tool: &str) -> String {
    let _ = (cx, tool);
    String::new()
}

/// `Recipes.FindByIngredients`: exact matches, else partial ones (echoes
/// `Finding recipes for ingredients: …`).
pub fn find_by_ingredients(cx: &mut Ctx<'_>, ingredients: &IngredientList) -> Vec<Recipe> {
    let _ = (cx, ingredients);
    Vec::new()
}
