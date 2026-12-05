# Parity checklist

One row per subsection of the behaviour spec (`2026-12-05-dothingsbot-spec.md`
in the ProjectAC documentation; § numbers below are its sections). Status:
**done** (ported and tested), **stub** (the module or state exists with its
name and transitions, the body is its slice's), **n/a** (nothing to port).
Tests are in `crates/dothingsbot/tests/` (file :: test name prefix).

## §2 Chat command surface

| § | Behaviour | Slice | Status | Test |
|---|---|---|---|---|
| 2.1 | Inbound parsing: tells → commands, local `whereto`, gifts regex | A | done | `chat.rs` :: `a_tell_becomes_a_command…`, `names_outside…`, `whereto_in_local_chat…`; `commands.rs` :: `messages_and_gifts…` |
| 2.2 | Job dispatch rules: idle-or-replayed, queue replies, unknown commands | A | done | `commands.rs` :: `a_job_while_busy…`, `unknown_commands…`; `states.rs` :: `the_owner_of_a_running_job…` |
| 2.3 | Customer commands (every row; buff, recipe, tool, recipes, comps, profiles call B1/B2 data) | A | done (B data stubbed) | `commands.rs` :: `every_command…`, `gates_answer…`, `remove_never_removes…`, `whereto_names…`, `the_skills_job_runs…` |
| 2.4 | Commands consumed by job states | B1–B3 | stub | — |
| 2.5 | Operator `/dtb` commands | A | done | `commands.rs` :: `operator_commands…` |
| 2.6 | Outbound pipeline: 3 s quiet, 500 ms / 8 per 9 s, duplicates, commands first, spam format | A | done | `chat.rs` :: `the_outbound_queue…`, `a_duplicate…`, `a_line_break…`, `a_command_goes_out_first…`, `spam_becomes…` |
| 2.7 | Help texts, infinites line | A | done | `commands.rs` :: `every_command…`, `help_topics…` |

## §3 State machine

| § | Behaviour | Slice | Status | Test |
|---|---|---|---|---|
| 3.1 | Two-tick switches, pending replaced, `IsOrWillBeInState`, timers on the tick | A | done | `fsm.rs` (all) |
| 3.2 | `ItemBundle` | A | done | `states.rs`, `commands.rs` (through jobs) |
| 3.3 | Queue, dispatch on idle, `queue.xml`, job resume | A | done (resume order: listing) | `commands.rs` :: `the_skills_job_runs…`, `the_queue_file_comes_back…` |
| 3.4 | `BotIdleState` | A | done | `states.rs` :: `idle_re_equips…`, `idle_walks_back…` |
| 3.4 | `BotStartState` | A | done | `states.rs` :: `start_routes_each_job_kind`, `an_ownerless_job_buffs_first` |
| 3.4 | `EquipItemsState` | A | done | `states.rs` :: `equip_unwields…`, `an_empty_set…` |
| 3.4 | `BotCheckSkillsState` | A | done | `commands.rs` :: `the_skills_job_runs…` |
| 3.4 | `BotFinishState` | A | done | `states.rs` :: `finish_saves_unpauses…` |
| 3.4 | `BotCheckStolenItemsState` (dead code) | A | done | — |
| 3.4 | `BotBuffingState`, `BotBuffing_EnsureBuffedState`, `BotBuffing_FinishedState`, `BotBuffState` | B1 | stub | — |
| 3.4 | `BotTradingState` and its five children | B3 | stub | — |
| 3.4 | Tinkering, crafting, infinites states | B2 | stub | — |
| 3.4 | `BotSummonPortalState` | B3 | stub | — |
| 3.4 | `BotStickyState` | A | done (client walk) | `states.rs` :: `idle_walks_back…` |
| 3.5 | Transition graph | A (wiring) | done for A states; B targets wired | `states.rs` |
| 3.6 | End-to-end flows | all | skills, lost items (none): done | `commands.rs`, `states.rs` |

## §4 Bot modes

| § | Behaviour | Slice | Status | Test |
|---|---|---|---|---|
| 4.1 | Buffing: families, profiles, spell choice, recovery, TreeStats, customer buffs | B1 | stub | — |
| 4.2 | Tinkering: item validation (in `bundle.rs`, A), salvage tables, states | A/B2 | validation done, tables stub | — |
| 4.3 | Crafting: data files, ingredient algebra, validation, state, pause | B2 (validation flow A) | stub | — |
| 4.4 | Portals (`whereto` is A) | B3 | stub; `whereto` done | `commands.rs` :: `whereto_names…` |
| 4.5 | Infinites | B2 | stub | — |
| 4.6 | Lost items (`GetStolenItems` A; scan B3) | A/B3 | stolen items done; scan stub | `states.rs` :: `lost_items_with_nothing…` |
| 4.7 | Small helpers: combat mode, face heading, stop moving, distances | A | done | `states.rs` |
| 4.8 | Sticky spot (distance formula kept, walk by navigation) | A | done | `states.rs` :: `the_sticky_distance…`, `idle_walks_back…` |
| 4.9 | Components | A (for B1) | done | `states.rs` :: `finish_saves…` |
| 4.10 | Skills report | A | done | `commands.rs` :: `the_skills_job_runs…` |
| 4.11 | Stats (session, global, player), `stats` replies, announcements, durations | A | done | `files.rs` :: `stats_json…`; `commands.rs` :: `messages_and_gifts…` |
| 4.12 | Job bundle and player data: load, save, active/pause/unpause | A | done | `files.rs` :: `player_files…`; `states.rs` :: `start_routes…`, `finish_saves…` |
| 4.13 | Gifts and messages | A | done | `commands.rs` :: `messages_and_gifts…` |
| 4.14 | Dangerous monster logoff | B3 | stub | — |

## §6 Files

| § | Behaviour | Slice | Status | Test |
|---|---|---|---|---|
| 6.1 | File layout (data root keys, layered resources) | A | done | `files.rs`, `commands.rs` |
| 6.2 | `config.xml` bytes, write-back quirks, decimals | A | done | `files.rs` :: `a_fresh_config…`, `changes_are_validated…`, `an_existing_file…`, `a_file_written_with_decimal_commas…` |
| 6.3 | Every setting: path, description, default, validators | A | done | `files.rs` :: `a_fresh_config…` (golden) |
| 6.4 | Folders at login | A | done | — |
| 6.5 | `queue.xml` | A | done | `files.rs` :: `queue_xml…` |
| 6.6 | Resource files shipped byte-exact (profiles written by B4's editor) | A/B4 | shipped; editor stub | — |
| 6.7 | `stats.json` | A | done | `files.rs` :: `stats_json…` |
| 6.8 | Player files | A | done | `files.rs` :: `player_files…` |
| 6.9 | Text logs: debug, gifts, messages, exceptions | A | done | `fsm.rs` :: `change_state_is_logged…`; `commands.rs` :: `messages_and_gifts…` |

## §7 User interface

| § | Behaviour | Slice | Status | Test |
|---|---|---|---|---|
| 7.1 | Main window | B4 | stub | — |
| 7.2 | Buff profile manager | B4 | stub | — |
| 7.3 | Stats window | B4 | stub | — |
