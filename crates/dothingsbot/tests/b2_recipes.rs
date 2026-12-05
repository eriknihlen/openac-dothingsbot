//! The craft bot's data and ingredient algebra on the shipped
//! `recipes.xml` and `tools.xml` (§4.3.1–§4.3.4), the `recipe`/`tool`
//! replies, and the recipe check at trade accept.

mod b2_common;
mod common;

use dothingsbot::bundle::CraftMode;
use dothingsbot::game::ObjectClass;
use dothingsbot::recipes::{self, IngredientList};

use b2_common::{dyeable, game, owned, running, told_bob, validate};
use common::send_tell;

fn list(entries: &[(&str, i32)]) -> IngredientList {
    let mut l = IngredientList::default();
    for (n, c) in entries {
        l.add(n, *c);
    }
    l
}

#[test]
fn the_shipped_files_load_399_recipes_and_27_tools() {
    let mut game = game();
    let bot = running(&mut game);
    assert!(common::echoes(&game).contains(&"Loaded 399 recipes.".to_owned()));
    let r = &bot.shared.recipes;
    assert_eq!(r.recipes.len(), 399);
    assert_eq!(r.all_tools.len(), 27);
    assert!(r.is_tool("Baking Pan"));
    // Every tool a recipe names is among the used tools, so a recipe
    // never lacks one "for good" (`GetAllToolsNeeded` is always empty).
    assert!(r.tools.iter().all(|t| r.all_tools.contains(t)));
    let aqua = recipes::find_by_name(r, Some("AQUA VITAE (15)"))
        .unwrap()
        .expect("case-insensitive");
    let step = &aqua.steps[0];
    assert_eq!(step.use_, "Concentrated Aqua Incanta");
    assert_eq!(step.difficulty, 50);
    assert_eq!(step.success_amount, 15);
    assert_eq!(step.success_wcid, 24683);
    // A step without messages reads "Unknown" (it can never complete).
    let arrow = recipes::find_by_name(r, Some("Wrapped Bundle of Chorizite Arrowheads"))
        .unwrap()
        .unwrap();
    let last = arrow.steps.last().unwrap();
    assert_eq!(last.success_message, "Unknown");
    assert_eq!(last.success_amount, 1);
    assert_eq!(last.fail_amount, 1);
}

#[test]
fn the_ingredient_sets_keep_dotnet_dictionary_order() {
    let mut game = game();
    let bot = running(&mut game);
    let cake = recipes::find_by_name(&bot.shared.recipes, Some("Wedding Cake"))
        .unwrap()
        .unwrap();
    let sets: Vec<String> = cake
        .ingredient_sets()
        .iter()
        .map(IngredientList::summary)
        .collect();
    assert_eq!(
        sets,
        [
            "Wedding Cake Figures, Cake",
            "Wedding Cake Figures, Cake Batter",
            "Wedding Cake Figures, Batter, Flour",
            "Wedding Cake Figures, Dough, Flour, Egg",
            // Water takes the slot Dough's removal freed.
            "Wedding Cake Figures, Water, Flour x2, Egg",
        ]
    );
    assert_eq!(
        cake.full_ingredients().summary(),
        "Wedding Cake Figures, Water, Flour x2, Egg"
    );
    // A customer may bring an intermediate product.
    let steps = cake.steps_for(&list(&[("Wedding Cake Figures", 1), ("Cake Batter", 1)]));
    let uses: Vec<&str> = steps.iter().map(|s| s.use_.as_str()).collect();
    assert_eq!(uses, ["Baking Pan", "Wedding Cake Figures"]);
    assert!(cake.matches_ingredients(&list(&[("Wedding Cake Figures", 1), ("Cake Batter", 1)])));
    // An extra name breaks the exact match but not "has all".
    let extra = list(&[("Wedding Cake Figures", 1), ("Cake Batter", 1), ("Rock", 1)]);
    assert!(!cake.matches_ingredients(&extra));
    assert!(cake.has_all_ingredients(&extra));
    assert_eq!(
        cake.needed_ingredients(&list(&[("Wedding Cake Figures", 1), ("Flour", 1)]))
            .summary(),
        "Water, Flour, Egg"
    );
    assert_eq!(cake.needed_ingredients(&extra).count(), 0);
}

#[test]
fn recipe_and_tool_replies() {
    let mut game = game();
    let mut bot = running(&mut game);
    b2_common::configure(&mut bot, &mut game, |c, g, l| {
        c.set(g, l, |v| &mut v.craft_bot.enabled, true);
    });
    send_tell(&mut bot, &mut game, "Bob", "recipe wedding cake");
    send_tell(&mut bot, &mut game, "Bob", "tool baking pan");
    send_tell(&mut bot, &mut game, "Bob", "tool spoon");
    game.add_object(owned(500, "Baking Pan", ObjectClass::Misc));
    send_tell(&mut bot, &mut game, "Bob", "recipe Wedding Cake");
    assert_eq!(
        told_bob(&bot, &game),
        [
            "Wedding Cake (Cooking 100) Ingredients: Wedding Cake Figures, Water, Flour x2, Egg (I'm missing tools: Baking Pan)",
            "baking pan can be purchased from Grocer Riku Ryu at 61.8S, 81.8E in Mayoi",
            "Unable to find a tool with the name 'spoon'",
            "Wedding Cake (Cooking 100) Ingredients: Wedding Cake Figures, Water, Flour x2, Egg",
        ]
    );
}

fn accept_reason(items: &[dothingsbot::game::GameObject]) -> (bool, Option<String>) {
    let mut game = game();
    let mut bot = running(&mut game);
    let (bundle, refused) = validate(&mut bot, &mut game, CraftMode::Crafting, items);
    assert_eq!(refused, None);
    game.clear_actions();
    let valid = bot.with(&mut game, |_, cx| {
        bundle.borrow_mut().check_is_valid_final(cx)
    });
    let reason = bundle.borrow().invalid_reason();
    (valid, reason)
}

fn stack(id: i32, name: &str, count: i32) -> dothingsbot::game::GameObject {
    owned(id, name, ObjectClass::Misc)
        .with_long(dothingsbot::game::LongKey::StackCount, count)
        .with_long(dothingsbot::game::LongKey::StackMax, 100)
}

#[test]
fn the_trade_is_checked_as_a_recipe_when_it_holds_no_salvage() {
    assert_eq!(
        accept_reason(&[
            stack(1, "Concentrated Aqua Incanta", 1),
            stack(2, "Pyreal Mote", 1)
        ]),
        (true, None)
    );
    assert_eq!(
        accept_reason(&[owned(1, "Wedding Cake Figures", ObjectClass::Misc)]),
        (
            false,
            Some(
                "I am missing the following ingredients to make Wedding Cake: Water, Flour x2, Egg"
                    .to_owned()
            )
        )
    );
    assert_eq!(
        accept_reason(&[owned(1, "Rock", ObjectClass::Misc), stack(2, "Pebble", 3)]),
        (
            false,
            Some(
                "I don't know how to make anything with those ingredients: Rock, Pebble x3"
                    .to_owned()
            )
        )
    );
    assert_eq!(
        accept_reason(&[dyeable(1, "Shirt"), dyeable(2, "Pants")]),
        (
            false,
            Some("You already added a Dyeable item, please only add one at a time.".to_owned())
        )
    );
    let (valid, reason) = accept_reason(&[stack(1, "Flour", 1)]);
    assert!(!valid);
    let reason = reason.unwrap();
    assert!(
        reason.starts_with("If you had more ingredients, I could make the following: "),
        "{reason}"
    );
    assert!(
        reason.ends_with(
            " more)\nTell me 'recipe Wedding Cake' for more information about a recipe."
        ),
        "{reason}"
    );
    assert_eq!(
        reason,
        "If you had more ingredients, I could make the following: Wedding Cake, Olthoi Toast, Olthoi Pumpkin Pie, Nanner Cream Pie, Chocolate Cookie (+124 more)
Tell me 'recipe Wedding Cake' for more information about a recipe."
    );
}

#[test]
fn a_comment_in_a_data_file_is_logged_and_its_recipe_dropped() {
    let mut game = game();
    game.data.insert(
        "Resources/recipes.xml".to_owned(),
        br#"<recipes>
	<recipe name="Good"><step use="A" on="B" result="C" /></recipe>
	<!-- a note -->
	<recipe name="Broken"><!-- inside --><step use="A" on="B" result="C" /></recipe>
	<recipe><step use="A" on="B" result="C" /></recipe>
	<recipe name="Defaults"><step use="A" on="B" difficulty="x" /></recipe>
</recipes>"#
            .to_vec(),
    );
    let bot = running(&mut game);
    let names: Vec<&str> = bot
        .shared
        .recipes
        .recipes
        .iter()
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(names, ["Good", "Defaults"]);
    let d = &bot.shared.recipes.recipes[1].steps[0];
    assert_eq!(
        (d.result.as_str(), d.difficulty, d.success_amount),
        ("Unknown", 1, 1)
    );
    let echoes = common::echoes(&game);
    assert!(echoes.contains(&"Loaded 2 recipes.".to_owned()));
    assert_eq!(
        echoes
            .iter()
            .filter(|e| *e == "Error: Object reference not set to an instance of an object.")
            .count(),
        2
    );
}

#[test]
fn recipe_and_tool_with_no_words_fail_as_the_original_did() {
    const NULL: &str = "Error: Object reference not set to an instance of an object.";
    let mut game = game();
    let mut bot = running(&mut game);
    b2_common::configure(&mut bot, &mut game, |c, g, l| {
        c.set(g, l, |v| &mut v.craft_bot.enabled, true);
    });
    game.clear_actions();
    // FindByName(null) threw on the first recipe: logged, no reply.
    send_tell(&mut bot, &mut game, "Bob", "recipe");
    assert!(told_bob(&bot, &game).is_empty());
    let nulls = |game: &dothingsbot::game::fake::FakeGame| {
        common::echoes(game).iter().filter(|e| *e == NULL).count()
    };
    assert_eq!(nulls(&game), 1);
    // GetToolLocation(null) threw at each named tools.xml entry, caught
    // there; then the tool was not found.
    send_tell(&mut bot, &mut game, "Bob", "tool");
    assert_eq!(nulls(&game), 1 + 27);
    assert_eq!(
        told_bob(&bot, &game),
        ["Unable to find a tool with the name ''"]
    );
}
