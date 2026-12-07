# Parity checklist

One row per subsection of the port's behaviour specification (kept with
the maintainers' notes; § numbers below are its sections). Status:
**done** (ported and tested), **stub** (the module or state exists with its
name and transitions, the body is its slice's), **n/a** (nothing to port).
Tests are in `crates/dothingsbot/tests/` (file :: test name prefix).

## §2 Chat command surface

| § | Behaviour | Slice | Status | Test |
|---|---|---|---|---|
| 2.1 | Inbound parsing: tells → commands, local `whereto`, gifts regex | A | done | `chat.rs` :: `a_tell_becomes_a_command…`, `names_outside…`, `whereto_in_local_chat…`; `commands.rs` :: `messages_and_gifts…` |
| 2.2 | Job dispatch rules: idle-or-replayed, queue replies, unknown commands | A | done | `commands.rs` :: `a_job_while_busy…`, `unknown_commands…`; `states.rs` :: `the_owner_of_a_running_job…` |
| 2.3 | Customer commands (every row; buff, recipe, tool, recipes, comps, profiles call B1/B2 data) | A | done (B data stubbed) | `commands.rs` :: `every_command…`, `gates_answer…`, `remove_never_removes…`, `whereto_names…`, `the_skills_job_runs…` |
| 2.4 | Commands consumed by job states (B3: `cancel` in trading, from any player; B1: `cancel` in buffing, from the owner only; B2: tinker `cancel`/`go`, craft `cancel`/`go`/`always`/numbers, dye colours, from any player) | B1–B3 | done | `b3_trading.rs` :: `cancel_declines…`; `b1_states.rs` :: `the_owner_can_cancel…`; `b2_tinkering.rs` :: `cancel_while_asked…`, `a_low_chance_asks…`; `b2_crafting.rs` :: `several_recipes_are_offered…`, `the_customer_is_asked…`; `b2_infinites.rs` :: `several_dyes…` |
| 2.5 | Operator `/dtb` commands | A | done | `commands.rs` :: `operator_commands…` |
| 2.6 | Outbound pipeline: 3 s quiet, 500 ms / 8 per 9 s, duplicates, commands first, spam format | A | done | `chat.rs` :: `the_outbound_queue…`, `a_duplicate…`, `a_line_break…`, `a_command_goes_out_first…`, `spam_becomes…` |
| 2.7 | Help texts, infinites line | A | done | `commands.rs` :: `every_command…`, `help_topics…` |

## §3 State machine

| § | Behaviour | Slice | Status | Test |
|---|---|---|---|---|
| 3.1 | Two-tick switches, pending replaced, `IsOrWillBeInState`, timers on the tick | A | done | `fsm.rs` (all) |
| 3.2 | `ItemBundle` | A | done | `states.rs`, `commands.rs` (through jobs); `binding_objects.rs` (a customer's rare in the trade window is told by its underlay) |
| 3.3 | Queue, dispatch on idle, `queue.xml`, job resume | A | done (resume newest first by last write, whole seconds) | `commands.rs` :: `the_skills_job_runs…`, `the_queue_file_comes_back…` |
| 3.4 | `BotIdleState` | A | done | `states.rs` :: `idle_re_equips…`, `idle_turns_to_the_sticky_spot…`, `a_blocked_walk…` |
| 3.4 | `BotStartState` | A | done | `states.rs` :: `start_routes_each_job_kind`, `an_ownerless_job_buffs_first` |
| 3.4 | `EquipItemsState` | A | done | `states.rs` :: `equip_unwields…`, `an_empty_set…` |
| 3.4 | `BotCheckSkillsState` | A | done | `commands.rs` :: `the_skills_job_runs…` |
| 3.4 | `BotFinishState` | A | done | `states.rs` :: `finish_saves_unpauses…` |
| 3.4 | `BotCheckStolenItemsState` (dead code) | A | done | — |
| 3.4 | `BotBuffingState`, `BotBuffing_EnsureBuffedState`, `BotBuffing_FinishedState`, `BotBuffState` | B1 | done | `b1_states.rs` (all) |
| 3.4 | `BotTradingState` and its five children (180 s timeout, open with 3 tries + one more, identify, accept, invalid item restart, partner vs own reset, give back, 90/120/20 s timeouts; a stopped child keeps listening as an orphan; the bot's own accept raised from each own acceptance the host reports; the server's close reason logged) | B3 | done | `b3_trading.rs` (all) |
| 3.4 | Tinkering (wrapper and six children; a stopped child stays subscribed, as the original), crafting, infinites states | B2 | done | `b2_tinkering.rs`, `b2_crafting.rs`, `b2_infinites.rs` (all) |
| 3.4 | `BotSummonPortalState` | B3 | done (stamina/mana checks are B1's) | `b3_portals.rs` (all) |
| 3.4 | `BotStickyState` | A | done (client walk) | `states.rs` :: `idle_turns_to_the_sticky_spot…`, `a_blocked_walk…` |
| 3.5 | Transition graph | A (wiring) | done for A states; B targets wired | `states.rs` |
| 3.6 | End-to-end flows | all | skills, lost items, portal spell, portal gem, rations/leather trade legs: done | `commands.rs`, `states.rs` |

## §4 Bot modes

| § | Behaviour | Slice | Status | Test |
|---|---|---|---|---|
| 4.1 | Buffing: families, profiles (NTFS listing order, include reversal), spell choice, recovery, rare timer, TreeStats (5 s timeout on the bot tick), customer buffs | B1 | done | `b1_buffing.rs` (all); `b1_states.rs` (all) |
| 4.2 | Tinkering: item validation (in `bundle.rs`, A), salvage tables and names, order (.NET quicksort), states, the craft question (38 % lone imbue, 100 % never asked) | A/B2 | done | `b2_salvage.rs` (all); `b2_tinkering.rs` (all) |
| 4.3 | Crafting: data files, ingredient algebra (.NET Dictionary order), validation, `recipe`/`tool` replies, state, pause, time limit, resume | B2 (validation flow A) | done | `b2_recipes.rs` (all); `b2_crafting.rs` (all) |
| 4.4 | Portals: spells 157/2648, headings (compass degrees, unchanged for `face_heading`), gems, low-gem warning, `whereto` (A) | B3 | done | `b3_portals.rs` (all); `commands.rs` :: `whereto_names…` |
| 4.5 | Infinites: rations, leather, dye (choose and apply) | B2 | done | `b2_infinites.rs` (all) |
| 4.6 | Lost items (`GetStolenItems` A; scan B3: first tick after login, button, 10 per 100 ms, rows for B4) | A/B3 | done | `states.rs` :: `lost_items_with_nothing…`; `b3_background.rs` :: `the_first_tick_scans…`, `the_scan_estimate…`, `the_scan_waits…`; `b3_trading.rs` :: `lostitems_trades_back…` |
| 4.7 | Small helpers: combat mode, face heading, stop moving, distances | A | done | `states.rs` |
| 4.8 | Sticky spot (distance formula kept, walk by navigation) | A | done | `states.rs` :: `the_sticky_distance…`, `idle_turns_to_the_sticky_spot…`, `a_blocked_walk…` |
| 4.9 | Components | A (for B1) | done | `states.rs` :: `finish_saves…` |
| 4.10 | Skills report | A | done | `commands.rs` :: `the_skills_job_runs…` |
| 4.11 | Stats (session, global, player), `stats` replies, announcements, durations | A | done | `files.rs` :: `stats_json…`; `commands.rs` :: `messages_and_gifts…` |
| 4.12 | Job bundle and player data: load, save, active/pause/unpause | A | done | `files.rs` :: `player_files…`; `states.rs` :: `start_routes…`, `finish_saves…` |
| 4.13 | Gifts and messages | A | done | `commands.rs` :: `messages_and_gifts…` |
| 4.14 | Dangerous monster logoff | B3 | done | `b3_background.rs` :: `a_dangerous_monster…`, `distance_zero…` |

## §6 Files

| § | Behaviour | Slice | Status | Test |
|---|---|---|---|---|
| 6.1 | File layout (data root keys, layered resources) | A | done | `files.rs`, `commands.rs` |
| 6.2 | `config.xml` bytes, write-back quirks, decimals | A | done | `files.rs` :: `a_fresh_config…`, `changes_are_validated…`, `an_existing_file…`, `a_file_written_with_decimal_commas…` |
| 6.3 | Every setting: path, description, default, validators | A | done | `files.rs` :: `a_fresh_config…` (golden) |
| 6.4 | Folders at login | A | done | — |
| 6.5 | `queue.xml` | A | done | `files.rs` :: `queue_xml…` |
| 6.6 | Resource files shipped byte-exact; profiles read layered, the editor's file written byte-exact (B1 model, B4 window) | A/B1/B4 | done | `b1_buffing.rs` :: `the_editor_writes_the_shipped…`, `a_profile_file_parses…`, `the_data_root_overrides…`; `b4_profiles.rs` :: `a_new_profile_is_built…` |
| 6.7 | `stats.json` | A | done | `files.rs` :: `stats_json…` |
| 6.8 | Player files | A | done | `files.rs` :: `player_files…` |
| 6.9 | Text logs: debug, gifts, messages, exceptions | A | done | `fsm.rs` :: `change_state_is_logged…`; `commands.rs` :: `messages_and_gifts…` |

## §7 User interface

| § | Behaviour | Slice | Status | Test |
|---|---|---|---|---|
| 7.1 | Main window: every tab and sub-tab, checkboxes and text boxes two-way bound (commit on leaving the box; a bad number stays, the sticky distance reverts), sliders, equipment and infinites lists (unknown ids dropped with the original's echoes), portal gems (checks in order), Nav sticky point, announcements, Messages/Gifts logs with the confirm popup, Lost Items (B3's rows), low component boxes; the craft box following the portal setting (original's binding); the minimize notice and issues link left out (owner, 2026-12-05); Open log file copies the path to the clipboard and echoes (plan decision) | B4 | done | `b4_main.rs` (all) |
| 7.2 | Buff profile manager: buff and bot modes, dropdown, add new, aliases, both lists with icons, `> ` selection, `>>>`/`<<<`, arrows, filters, save (over B1's `buffs::editor`) | B4 | done | `b4_profiles.rs` (all) |
| 7.3 | Stats window: Session/Global/Character tabs, nine blocks, lists keeping their row order until the tab or character changes, header/row/tab echoes without prefix, 1 s redraw while shown and running, switch to a job's owner | B4 | done | `b4_stats.rs` (all) |
