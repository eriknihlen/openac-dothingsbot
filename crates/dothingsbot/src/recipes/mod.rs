//! The craft bot's data (`Lib/Recipes/Recipes.cs`, §4.3.1, §4.3.2):
//! `Resources/tools.xml` and `Resources/recipes.xml`, read at each start,
//! and the lookups the dispatcher and the craft state use.

mod ingredients;
mod recipe;

use std::rc::Rc;

pub use ingredients::IngredientList;
pub use recipe::{Recipe, RecipeStep};

use crate::bot::Ctx;
use crate::bundle::ItemBundle;
use crate::storage;
use crate::xml::{Document, Element, Node};
use openac_plugin_compat::number::{NumberStyles, parse_i32};

/// .NET's message for a null dereference, which the original logged when
/// a data file held a node it did not expect.
const NULL_REFERENCE: &str = "Object reference not set to an instance of an object.";

/// The tool names (`Recipes.allTools` and `Recipes.tools`), shared by every
/// recipe loaded with them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToolLists {
    /// Every tool name in `tools.xml`.
    pub all_tools: Vec<String>,
    /// The tools some recipe uses, in first-use order.
    pub tools: Vec<String>,
}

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

impl Recipes {
    /// `Recipes.allTools.Contains(name)`.
    #[must_use]
    pub fn is_tool(&self, name: &str) -> bool {
        self.all_tools.iter().any(|t| t == name)
    }
}

/// A resource parsed, or the reason it could not be (as the exception's
/// message).
fn load_resource(cx: &mut Ctx<'_>, name: &str) -> Result<Document, String> {
    let Some(text) = storage::read_resource_text(cx.game, name) else {
        return Err(format!(
            "Could not find file '{}{name}'.",
            storage::RESOURCES
        ));
    };
    Document::parse(&text)
}

/// `Recipes.Init`: loads `tools.xml` and `recipes.xml`, echoes
/// `Loaded {n} recipes.`, and notes which tools the recipes use.
///
/// When `tools.xml` cannot be read the original's start failed with the
/// exception; here it is logged and the bot starts with no recipes.
pub fn init(cx: &mut Ctx<'_>) {
    cx.bot.recipes = Recipes::default();
    match load_resource(cx, "tools.xml") {
        Ok(doc) => {
            let mut all_tools = Vec::new();
            if let Some(root) = doc.root() {
                for node in &root.children {
                    match node {
                        Node::Element(e) => {
                            if let Some(name) = e.attribute("name") {
                                all_tools.push(name.to_owned());
                            }
                        }
                        _ => cx.exception("Recipes.Init", NULL_REFERENCE),
                    }
                }
            }
            cx.bot.recipes.all_tools = all_tools;
        }
        Err(e) => {
            cx.exception("Recipes.Init", &e);
            return;
        }
    }
    let loaded = load_recipes(cx);
    cx.echo(&format!("Loaded {} recipes.", loaded.len()));
    let mut tools: Vec<String> = Vec::new();
    for recipe in &loaded {
        for step in &recipe.steps {
            if cx.bot.recipes.is_tool(&step.use_) && !tools.contains(&step.use_) {
                tools.push(step.use_.clone());
            }
            if cx.bot.recipes.is_tool(&step.on) && !tools.contains(&step.on) {
                tools.push(step.on.clone());
            }
        }
    }
    cx.bot.recipes.tools = tools;
    let lists = Rc::new(ToolLists {
        all_tools: cx.bot.recipes.all_tools.clone(),
        tools: cx.bot.recipes.tools.clone(),
    });
    cx.bot.recipes.recipes = loaded
        .into_iter()
        .map(|mut r| {
            r.tools = lists.clone();
            r
        })
        .collect();
}

/// `Int32.TryParse(text)` or the default.
fn int_or(text: Option<&str>, default: i32) -> i32 {
    text.and_then(|t| parse_i32(t, NumberStyles::INTEGER))
        .unwrap_or(default)
}

/// One `<step …/>` (any element under a recipe).
fn parse_step(e: &Element) -> RecipeStep {
    let text = |name: &str| e.attribute(name).unwrap_or("Unknown").to_owned();
    RecipeStep {
        use_: text("use"),
        on: text("on"),
        result: text("result"),
        skill: text("skill"),
        difficulty: int_or(e.attribute("difficulty"), 1),
        success_message: text("successMessage"),
        fail_message: text("failMessage"),
        success_wcid: int_or(e.attribute("successWCID"), 0),
        fail_wcid: int_or(e.attribute("failWCID"), 0),
        success_amount: int_or(e.attribute("successAmount"), 1),
        fail_amount: int_or(e.attribute("failAmount"), 1),
        success_destroy_source_amount: int_or(e.attribute("successDestroySourceAmount"), 0),
        success_destroy_target_amount: int_or(e.attribute("successDestroyTargetAmount"), 0),
        fail_destroy_source_amount: int_or(e.attribute("failDestroySourceAmount"), 0),
        fail_destroy_target_amount: int_or(e.attribute("failDestroyTargetAmount"), 0),
    }
}

/// `Recipes.LoadRecipes`: every named recipe element of `recipes.xml`; a
/// recipe holding anything but elements is dropped (the original's null
/// dereference, logged).
fn load_recipes(cx: &mut Ctx<'_>) -> Vec<Recipe> {
    let doc = match load_resource(cx, "recipes.xml") {
        Ok(doc) => doc,
        Err(e) => {
            cx.exception("Recipes.LoadRecipes", &e);
            return Vec::new();
        }
    };
    let mut recipes = Vec::new();
    let Some(root) = doc.root() else {
        return recipes;
    };
    for node in &root.children {
        let Node::Element(e) = node else {
            cx.exception("Recipes.LoadRecipes", NULL_REFERENCE);
            continue;
        };
        let Some(name) = e.attribute("name") else {
            continue;
        };
        let mut steps = Vec::new();
        let mut broken = false;
        for child in &e.children {
            match child {
                Node::Element(step) => steps.push(parse_step(step)),
                _ => {
                    broken = true;
                    break;
                }
            }
        }
        if broken {
            cx.exception("Recipes.LoadRecipes", NULL_REFERENCE);
            continue;
        }
        recipes.push(Recipe::new(name, steps));
    }
    recipes
}

/// `Recipes.FindByName`: case-insensitive exact name.
///
/// # Errors
/// No name (the command had no words): the original's `name.ToLower()`
/// threw on the first recipe (none when there are no recipes).
pub fn find_by_name<'r>(
    recipes: &'r Recipes,
    name: Option<&str>,
) -> Result<Option<&'r Recipe>, String> {
    let Some(name) = name else {
        return if recipes.recipes.is_empty() {
            Ok(None)
        } else {
            Err(NULL_REFERENCE.to_owned())
        };
    };
    let name = name.to_lowercase();
    Ok(recipes
        .recipes
        .iter()
        .find(|r| r.name.to_lowercase() == name))
}

/// `Recipes.GetToolLocation`: the tool's `whereToAcquire` (case-insensitive
/// name, `tools.xml` read again), empty when unknown. With no name (the
/// command had no words) each named entry's comparison threw and was
/// logged.
pub fn tool_location(cx: &mut Ctx<'_>, tool: Option<&str>) -> String {
    let doc = match load_resource(cx, "tools.xml") {
        Ok(doc) => doc,
        Err(e) => {
            cx.exception("Recipes.GetToolLocation", &e);
            return String::new();
        }
    };
    let tool = tool.map(str::to_lowercase);
    let Some(root) = doc.root() else {
        return String::new();
    };
    for node in &root.children {
        let Node::Element(e) = node else {
            cx.exception("Recipes.GetToolLocation", NULL_REFERENCE);
            continue;
        };
        let Some(name) = e.attribute("name") else {
            continue;
        };
        let Some(tool) = tool.as_deref() else {
            cx.exception("Recipes.GetToolLocation", NULL_REFERENCE);
            continue;
        };
        if name.to_lowercase() == tool {
            return e.attribute("whereToAcquire").unwrap_or_default().to_owned();
        }
    }
    String::new()
}

/// `Recipes.FindByPartialIngredients`: recipes whose full ingredients hold
/// every name of the list (all of them for an empty list).
#[must_use]
pub fn find_by_partial_ingredients(recipes: &Recipes, ingredients: &IngredientList) -> Vec<Recipe> {
    recipes
        .recipes
        .iter()
        .filter(|r| {
            let full = r.full_ingredients();
            ingredients.entries().all(|(name, _)| full.contains(name))
        })
        .cloned()
        .collect()
}

/// `Recipes.FindByIngredients`: echoes `Finding recipes for ingredients:
/// {names}`; the recipes that match exactly, else the partial matches.
pub fn find_by_ingredients(cx: &mut Ctx<'_>, ingredients: &IngredientList) -> Vec<Recipe> {
    cx.echo(&format!(
        "Finding recipes for ingredients: {}",
        ingredients.names().join(", ")
    ));
    let results: Vec<Recipe> = cx
        .bot
        .recipes
        .recipes
        .iter()
        .filter(|r| r.matches_ingredients(ingredients))
        .cloned()
        .collect();
    if results.is_empty() {
        return find_by_partial_ingredients(&cx.bot.recipes, ingredients);
    }
    results
}

/// `Recipes.FindByItemBundle`: by the bundle's ingredients.
pub fn find_by_item_bundle(cx: &mut Ctx<'_>, bundle: &ItemBundle) -> Vec<Recipe> {
    let ingredients = bundle.ingredient_list(cx);
    find_by_ingredients(cx, &ingredients)
}
