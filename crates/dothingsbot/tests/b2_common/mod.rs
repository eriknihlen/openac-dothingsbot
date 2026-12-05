//! Helpers for the tinkering, crafting and infinites tests: a fake game
//! holding the shipped resources, items as the bot sees them, and a job
//! started straight in a state.
#![allow(dead_code)]

use dothingsbot::bot::{Ctx, DoThingsBot, Shared};
use dothingsbot::bundle::{BundleRef, CraftMode, ItemBundle};
use dothingsbot::fsm::{Machine, StateBox};
use dothingsbot::game::fake::FakeGame;
use dothingsbot::game::{
    BoolKey, BotEvent, Confirmation, DoubleKey, GameObject, LongKey, ObjectClass, ObjectId,
};

use crate::common::{self, ME};

/// The customer's id.
pub const BOB: ObjectId = 0x5000_0B0B;

/// The shipped `Resources/` files, as the plugin folder carries them.
pub fn load_shipped(game: &mut FakeGame) {
    let root = format!("{}/../../package/Resources", env!("CARGO_MANIFEST_DIR"));
    for name in ["tools.xml", "recipes.xml", "buffitems.xml"] {
        let bytes = std::fs::read(format!("{root}/{name}")).expect("shipped resource");
        game.shipped.insert(format!("Resources/{name}"), bytes);
    }
}

/// A fake game with the bot `Bot` and the shipped resources.
pub fn game() -> FakeGame {
    let mut game = common::game();
    load_shipped(&mut game);
    game
}

/// A bot running on `game`, the customer Bob standing next to it.
pub fn running(game: &mut FakeGame) -> DoThingsBot {
    game.add_object(GameObject {
        id: BOB,
        name: "Bob".to_owned(),
        object_class: ObjectClass::Player,
        ..GameObject::default()
    });
    game.distances.push(((ME, BOB), 1.0));
    common::running(game)
}

/// An identified object in the bot's pack.
pub fn owned(id: ObjectId, name: &str, class: ObjectClass) -> GameObject {
    GameObject {
        id,
        name: name.to_owned(),
        object_class: class,
        container: ME,
        is_owned: true,
        has_id_data: true,
        ..GameObject::default()
    }
}

/// A salvage bag: material, workmanship (the bag's average).
pub fn salvage(id: ObjectId, material: i32, workmanship: f64) -> GameObject {
    owned(id, "Salvage", ObjectClass::Salvage)
        .with_long(LongKey::Material, material)
        .with_long(LongKey::UsesRemaining, 100)
        .with_double(DoubleKey::SalvageWorkmanship, workmanship)
}

/// A loot item: class, material, workmanship, tinkers.
pub fn loot(
    id: ObjectId,
    name: &str,
    class: ObjectClass,
    material: i32,
    workmanship: i32,
    tinkered: i32,
) -> GameObject {
    owned(id, name, class)
        .with_long(LongKey::Material, material)
        .with_long(LongKey::Workmanship, workmanship)
        .with_long(LongKey::NumberTimesTinkered, tinkered)
        .with_double(DoubleKey::SalvageWorkmanship, f64::from(workmanship))
}

/// A dyeable item.
pub fn dyeable(id: ObjectId, name: &str) -> GameObject {
    owned(id, name, ObjectClass::Clothing).with_bool(BoolKey::Dyeable, true)
}

/// Bob's job in `mode` with these items (already traded: no checks).
pub fn job(
    bot: &mut DoThingsBot,
    game: &mut FakeGame,
    mode: CraftMode,
    items: &[GameObject],
) -> BundleRef {
    for o in items {
        game.add_object(o.clone());
    }
    bot.with(game, |_, cx| {
        let mut bundle = ItemBundle::for_player(cx, "Bob");
        bundle.set_craft_mode(mode);
        for o in items {
            bundle.add_world_object(cx, o, true);
        }
        let bundle = bundle.into_ref();
        cx.bot.current_bundle = Some(bundle.clone());
        bundle
    })
}

/// Bob's job validated item by item, as the trade adds them; the reason of
/// the first refused item, if any.
pub fn validate(
    bot: &mut DoThingsBot,
    game: &mut FakeGame,
    mode: CraftMode,
    items: &[GameObject],
) -> (BundleRef, Option<String>) {
    for o in items {
        game.add_object(o.clone());
    }
    bot.with(game, |_, cx| {
        let mut bundle = ItemBundle::for_player(cx, "Bob");
        bundle.set_craft_mode(mode);
        let mut reason = None;
        for o in items {
            if !bundle.add_world_object(cx, o, false) {
                reason = bundle.invalid_reason();
                break;
            }
        }
        (bundle.into_ref(), reason)
    })
}

/// Moves the top-level machine to the state `make` builds.
pub fn start_in(
    bot: &mut DoThingsBot,
    game: &mut FakeGame,
    make: impl FnOnce(&mut Ctx<'_>) -> StateBox,
) {
    bot.with(game, |m: &mut Machine, cx| {
        let state = make(cx);
        m.change_state(cx, state);
    });
}

/// Changes a setting.
pub fn configure(
    bot: &mut DoThingsBot,
    game: &mut FakeGame,
    f: impl FnOnce(
        &mut dothingsbot::config::Config,
        &mut dyn dothingsbot::game::Game,
        &mut dothingsbot::util::Log,
    ),
) {
    bot.with(game, |_, cx| {
        let Shared { config, log, .. } = &mut *cx.bot;
        f(config, cx.game, log);
    });
}

/// Ticks until the top-level state is `name` (at most `max` ticks).
pub fn tick_until(bot: &mut DoThingsBot, game: &mut FakeGame, name: &str, max: usize) {
    for _ in 0..max {
        if bot.machine.is_in_state(name) {
            return;
        }
        common::tick(bot, game, 1);
    }
    assert!(
        bot.machine.is_in_state(name),
        "never reached {name}; in {:?}",
        bot.machine.current_name()
    );
}

/// Every line the bot said, sent or still queued.
pub fn said(bot: &DoThingsBot, game: &FakeGame) -> Vec<String> {
    let mut lines = game.submitted();
    lines.extend(common::pending(bot));
    lines
}

/// The tells to Bob, without the `/tell Bob, ` prefix.
pub fn told_bob(bot: &DoThingsBot, game: &FakeGame) -> Vec<String> {
    said(bot, game)
        .into_iter()
        .filter_map(|l| l.strip_prefix("/tell Bob, ").map(str::to_owned))
        .collect()
}

/// The server asks a craft question: it is open and the bot hears it.
pub fn ask(bot: &mut DoThingsBot, game: &mut FakeGame, context: u32, text: &str) {
    let question = Confirmation {
        context_id: context,
        kind: 5,
        text: text.to_owned(),
    };
    game.dialog = Some(question.clone());
    bot.on_event(game, &BotEvent::ServerConfirmation(question));
}

/// A chat line in the window.
pub fn chat(bot: &mut DoThingsBot, game: &mut FakeGame, text: &str, color: u32) {
    bot.on_event(
        game,
        &BotEvent::Chat {
            text: text.to_owned(),
            color,
        },
    );
}

/// Sets a value in the shared state.
pub fn shared<R>(
    bot: &mut DoThingsBot,
    game: &mut FakeGame,
    f: impl FnOnce(&mut Shared) -> R,
) -> R {
    bot.with(game, |_, cx| f(cx.bot))
}
