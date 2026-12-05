//! DoThingsBot for OpenAC: trevis's DoThingsBot, a Decal tinker, buff,
//! craft and portal bot for Asheron's Call, as an OpenAC WebAssembly
//! plugin. Strangers operate it by `/tell`; it keeps its settings and data
//! in the original's files, byte for byte.
//!
//! The game is reached through one trait, [`game::Game`], implemented over
//! the plugin SDK ([`game::HostGame`]) and by a fake in the tests
//! ([`game::fake::FakeGame`]); everything else is plain logic:
//!
//! - [`plugin`]: the plugin entry, events, the 50 ms think;
//! - [`bot`]: start, stop, the think loop, queue dispatch and job resume,
//!   login and logoff, and [`bot::Ctx`], what every state works with;
//! - [`fsm`]: the state machine with the original's two-tick switches;
//! - [`states`]: the states, one file per original class;
//! - [`commands`]: the customer commands, the queue, `/dtb`;
//! - [`chat`]: tells parsed into commands, the throttled outbound queue;
//! - [`config`], [`settings_file`], [`xml`]: `config.xml` as MagTools'
//!   `SettingsFile` read and wrote it;
//! - [`bundle`], [`player_data`]: a job and the customer files;
//!   [`lenient_json`]: how Newtonsoft read them;
//! - [`stats`], [`announcements`], [`components`]: stats and spam;
//! - [`gifts`]: thanks for gifts, the message log;
//! - [`storage`], [`util`]: file layout, logs, .NET text of numbers;
//! - slice B modules: [`spells`], [`buffs`] (B1); [`salvage`], [`recipes`]
//!   (B2); [`portals`], [`lost_items`], [`monster_detector`] (B3);
//!   [`window`] (B4).

pub mod announcements;
pub mod bot;
pub mod buffs;
pub mod bundle;
pub mod chat;
pub mod commands;
pub mod components;
pub mod config;
pub mod fsm;
pub mod game;
pub mod gifts;
pub mod lenient_json;
pub mod lost_items;
pub mod monster_detector;
pub mod player_data;
pub mod plugin;
pub mod portals;
pub mod recipes;
pub mod salvage;
pub mod settings_file;
pub mod spells;
pub mod states;
pub mod stats;
pub mod storage;
pub mod util;
pub mod window;
pub mod xml;

pub use plugin::DoThingsBotPlugin;

openac_plugin::export_plugin!(DoThingsBotPlugin);
