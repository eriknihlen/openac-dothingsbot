# DoThingsBot for OpenAC

A port of **DoThingsBot** by trevis (with contributions by Schubaal) to an
[OpenAC](https://github.com/eriknihlen/OpenAC) WebAssembly plugin.
DoThingsBot turns a character into an unattended service bot that other
players use by `/tell`: it buffs them, tinkers their loot, crafts recipes,
summons portals, hands out infinite rations, leather and dye, and gives
lost items back.

This is a faithful port: the same commands, the same replies, the same
state machine and the same settings and data files, byte for byte, so a
DoThingsBot installation can be copied over. Its known quirks are kept too
(see below).

Original: <https://gitlab.com/trevis/dothingsbot> (release 2.0.0.7, commit
`fb678d5`). Licence: GPL-3.0, as the original (`LICENSE`, `NOTICE.md`).

## Requirements

OpenAC 0.2.23 or later (plugin API 1.16).

## Install

Install it from the OpenAC launcher's plugin list, or unzip a release into
the client's plugins folder. Then, in game:

- `/config UseCraftSuccessDialog on` if you run the tinker or craft bot
  (the bot reads the success chance from that question and refuses to start
  without it, as DoThingsBot did);
- `/dtb start` to start the bot, `/dtb stop` to stop it.

## Moving from DoThingsBot

On first login the plugin prints the folder its data lives in. Copy into it:

- the whole old `Documents\Decal Plugins\DoThingsBot\` folder's contents
  (the `<Server>\<Character>\` folders with `config.xml`, `queue.xml`,
  `stats.json`, `users\`, logs);
- from the old install folder (`C:\Games\Decal Plugins\DoThingsBot\` by
  default), the `Resources\BuffProfiles\` and `Resources\BotProfiles\`
  folders, and `recipes.xml`, `tools.xml`, `buffitems.xml` if you edited
  them, into a `Resources\` folder there.

Copy them while logged out to character selection, or with the bot
stopped (`/dtb stop`) and then log out and back in. The plugin reads its
settings, stats, queue and profiles at login, and a running bot writes its
own stats and queue back over the files, so files copied in while a
character is logged in are not seen, or are overwritten, until the next
login.

The plugin reads a resource from that folder first and falls back to the
copy it ships with. Item ids in `config.xml` and the player files are
server ids, valid on the same server.

## Differences

- The bot's think runs on the client's tick, so the window may be
  minimized and the bot runs headless too.
- Yes/no questions (the craft and rare confirmations, the "No" on a stale
  popup) are answered directly, not by mouse clicks; as a click did, an
  answer goes only to a question still open.
- `reset` closes the session gracefully instead of killing the client.
- The sticky spot is walked back to with the client's navigation instead of
  held movement keys (after the same turn toward the spot); the walk ends
  within half the maximum distance, and one that ends short of the spot
  (blocked, no route) is started again a second later where the original
  kept pressing forward. Fast-cast and "stop" use the client's stop.
- No update checker: the launcher updates plugins.
- The Main tab has no "do not minimize" notice and no link to the original's
  issues page: neither applies to this port.
- The "Open log file" buttons copy the path to the clipboard and say so.
- Echoes are not offered to other plugins as commands; the `/dtb` verb is
  always consumed, also in the forms the original passed on.
- `about` reports this port's version and credits trevis, without the link
  to the original's download page.
- Log timestamps always use `/` as the date separator.
- The decimal separator, which the original took from the machine's
  culture, is taken from `config.xml`: the first setting whose value is a
  decimal number (`1.4` or `1,4`) decides. It is used to write decimals
  into the file, to read the decimal box on the Nav page (with `,` as the
  separator, `.` groups thousands, as .NET read it) and for decimals in
  echoes, tells and the windows. While `config.xml` holds no decimal
  number (no file yet at the first login, or a file whose decimal settings
  are all whole numbers) the separator is `.`; a new file is written with
  `RecompVendorSellRate` `1.4`, so a new installation keeps `.` also on a
  machine whose culture uses `,`, until that value is edited to `1,4`.
  Decimals in `config.xml` are read with either separator.
- After logging out to character selection and back in, the original
  handled every tell twice (it subscribed to chat again on each login);
  the port handles each tell once.
- Logging in discards the job states left from the previous login. The
  original kept them subscribed to chat and the game's events, so after
  logging out and back in, a trade state of the old session could still
  answer a `cancel` or a trade closing.
- A buff profile that includes itself, directly or through other profiles,
  crashed the original; the port skips that include.
- A `stats.json` that holds only `null` (or nothing) is logged and the
  stats start fresh; the original loaded no stats object at all.
- An object named like a focus or tool the bot looks for, which the client
  knows but whose container it does not (on the ground, in someone else's
  pack), made the original's item check throw out of whatever asked: a
  buff job's start then never listened to its casts, a `recipe` reply was
  not sent, a self-buff check was cut short. The port counts such an
  object as not carried and goes on.
- A missing `tools.xml` is logged and the bot starts with no recipes; the
  original failed to start.
- Windows: the stats window draws as soon as it is opened (the original
  waited for the next refresh while the bot was stopped); the stamina
  slider's label always keeps its `%`; after "Add Selected Gem" the gem list
  does not scroll to the new row (plugin lists cannot be scrolled from
  code); in the profile manager a family moved back to the left list always
  shows again (the original sometimes hid it until reopened), and with no
  buff profiles at all the window shows nothing (the original hung).

## Known issues inherited from DoThingsBot

Kept on purpose (a fix would be a separate change):

1. `remove` never takes anyone out of the queue; it always answers "You
   aren't in line!".
2. Anyone, not only the customer, can say `cancel`, `go`, `always`, a recipe
   number or a dye colour to someone else's job.
3. `dye` without dyes answers that it has no infinite leather.
4. `whereto` with the secondary portal's extra command names the primary
   location.
5. After general `help` an empty tell is sent when the bot has no infinites.
6. Tinker and craft prompts read "I I have a …'. Respond with …" (a doubled
   "I" and a stray quote).
7. The buff summary with fizzles and burned components reads "… and  and
   burned: …".
8. `stats global` starts "(Global) Runtime: " with no runtime.
9. `/dtb buff X with Y` does not print the profiles.
10. The craft time-limit message shows the limit a thousand times too long.
11. The tinker tab's "skip confirmation at 100%" does nothing (100% is always
    accepted), and the maximum imbue chance is 38% with or without Charmed
    Smith.
12. While waiting for the tinker confirmation the salvage is applied again
    every two seconds.
13. Traded items that were already identified are not added to the job.
14. A trade is validated by what is in it, not the command: a `tinker`
    without salvage is checked as a recipe and the other way round.
15. Unrecognised items are accepted in a trade; a buff item whose spell is
    already on the bot is still used.
16. Clothing can never be tinkered.
17. A rations timeout leaves the bot stuck until it is restarted.
18. Choosing a dye the bot does not have still goes ahead with it.
19. A resumed job other than craft or tinker can get stuck after
    self-buffing.
20. Opening a trade tries once more after giving up.
21. The portal timeout repeats its state change every tick.
22. Equipping skips items once a command is five seconds old, and an empty
    equipment set unequips nothing.
23. After a craft job the idle re-equip waits the tinker delay.
24. Force-buff includes the crafting self-buffs when tinkering is enabled.
25. The sticky-spot distance is right only inside one landblock (the 100 m
    cap hides most of it).
26. The dangerous-monster logoff logs out before its announcement is sent.
27. A portal-gem low count of 0 can produce an empty low-component warning.
28. Stats for players other than the current customer are lost, except
    portals and donations.
29. Shared buff sub-profiles change their cast order depending on load
    order; a single `unknown` profile exists and the Armor single is hidden
    by the `armor` alias.
30. An existing `config.xml` gains only one missing setting per login.
31. A command arriving while the queue is not empty forgets the current
    job, so "I am already helping you" and the owner's unknown-command
    silence can fail.
32. Crafting counts every new object (gifts, loot) as the customer's.
33. Recipe steps without a success message never complete (the session
    times out).
34. The bot-profile editor lists `buff`, `idle` and `tinker`, not
    `crafting`; the main tab's craft checkbox follows the portal setting.
35. The "missing ingredients" reason runs the missing tools on without a
    separator.
36. Equipment and infinite items unknown at login are dropped from the
    settings, and the list then shows items after the dropped one again
    (`[unknown, B, C]` lists B, C, C) until it changes.
37. Removing a portal gem from the list can remove the wrong entry when the
    list has invalid or duplicate entries.
38. Without a stamina or mana recovery spell, buffing stalls.
39. When a job is cancelled or times out during a trade, the stopped trade
    step keeps listening: the next trade's close can still tell the old
    customer that their trade was cancelled.
40. After 180 seconds the tinkering step stops being run, so the bot stays
    in it until someone says `cancel`.
41. With `,` as the decimal separator, the Nav page's distance box shows its
    value with `.` but reads it back with `,`, so leaving the box holding
    `1.5` sets 15.
42. A queued job whose command fails (two portal gem commands that differ
    only in case make every portal gem lookup fail) stays at the head of
    the queue and is tried again every second, logging each time; the
    queue behind it waits.

## Building

`pwsh -NoProfile -File scripts\check.ps1` formats, lints, tests, builds the
`.wasm` and assembles the plugin folder in `target\package`.
`tools\golden\run.ps1` regenerates the golden files from the original's own
code (Windows PowerShell 5.1).
`pwsh -NoProfile -File scripts\package.ps1 <out> [plugincheck]` then packs it,
with the licences, into the release zip (OpenAC's `plugincheck` checks it).
