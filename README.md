# DoThingsBot for OpenAC

**Turn a character into a helper for the whole town.** Other players send it a
`/tell`, and it buffs them, tinkers their loot, crafts for them and opens
portals. A port of trevis's DoThingsBot to
[OpenAC](https://github.com/eriknihlen/OpenAC), the open-source Asheron's Call
client.

[Install](#install) ·
[Move from the old DoThingsBot](#move-from-the-old-dothingsbot) ·
[Differences and known issues](DIFFERENCES.md) ·
[Releases](https://github.com/eriknihlen/openac-dothingsbot/releases) ·
[Discord](https://discord.gg/C8cNvGq7Vd)

## What players can ask for

They stand near the bot and send it a tell, such as `/tell Your Bot, tinker`:

| Tell | What the bot does |
|---|---|
| `buff` | Buffs them to fit their TreeStats profile |
| `profiles` | Lists the buff profiles they can ask for by name |
| `tinker` | Applies their salvage to their item |
| `craft` | Crafts a recipe from what they hand over |
| `whereto`, `primary`, `secondary` | Says where its portals go, and opens one |
| `rations`, `leather`, `dye` | Shares its infinite rations, leather and dye |
| `lostitems` | Gives back what they left with it |
| `help` | Explains all of this, and the other commands |

When several players ask at once, the bot puts them in a queue.

## Install

You need OpenAC 0.2.24 or later.

1. In the OpenAC launcher, open **Plugins**, then **Discover**, and install
   DoThingsBot. Enable it on the same tab.
2. Log in with your bot, and in the DoThingsBot window choose what it offers:
   buffs, crafting, portals, tinkering.
3. For tinkering or crafting, type `/config UseCraftSuccessDialog on`. The bot
   reads the chance of success from that question and does not start without it.
4. Type `/dtb start`. `/dtb stop` stops it.

It works with the game window minimized, or with no window at all.

## Move from the old DoThingsBot

Your settings, statistics, queue and buff profiles work as they are.

1. Log in once. The plugin prints the folder its data lives in.
2. Log out to character selection.
3. Copy into that folder everything in
   `Documents\Decal Plugins\DoThingsBot\`.
4. From the old install folder (by default
   `C:\Games\Decal Plugins\DoThingsBot\`), copy `Resources\BuffProfiles\` and
   `Resources\BotProfiles\` into a `Resources\` folder there. Copy
   `recipes.xml`, `tools.xml` and `buffitems.xml` too if you changed them.
5. Log in again.

Copy only while logged out: the plugin reads the files at login, and a running
bot writes its own over them. Stay on the same server, because the settings
name items by that server's ids.

## Good to know

The port behaves like the original, quirks included.
[DIFFERENCES.md](DIFFERENCES.md) lists what differs on OpenAC and the known
issues that were kept on purpose. Found something else? Open an
[issue](https://github.com/eriknihlen/openac-dothingsbot/issues).

## Build

`pwsh -NoProfile -File scripts\check.ps1` formats, lints, tests, builds the
`.wasm` and puts the plugin folder in `target\package`.
`pwsh -NoProfile -File scripts\package.ps1 <out> [plugincheck]` then packs it,
with the licences, into the release zip (OpenAC's `plugincheck` checks it).
`tools\golden\run.ps1` regenerates the golden files from the original's own
code (Windows PowerShell 5.1).

## Thanks and license

[DoThingsBot](https://gitlab.com/trevis/dothingsbot) is by **trevis**, with
contributions by Schubaal. This port is [GPL-3.0](LICENSE), as the original;
see [NOTICE.md](NOTICE.md).
