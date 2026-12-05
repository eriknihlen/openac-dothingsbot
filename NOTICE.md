# Notice

DoThingsBot for OpenAC is a port of **DoThingsBot** by trevis
(<https://gitlab.com/trevis/dothingsbot>, with contributions by Schubaal),
the Decal tinker, buff, craft and portal bot for Asheron's Call, to a
WebAssembly plugin for OpenAC (<https://github.com/eriknihlen/OpenAC>).
It is ported from DoThingsBot's `master` branch at commit `fb678d5`
(release 2.0.0.7, 2024-08-23).

DoThingsBot is free software released under the GNU General Public License,
version 3. This port is a modified version of it and is released under the
same licence (`LICENSE`, GPL-3.0-only). The port keeps DoThingsBot's
commands, chat replies, state machine, buff profiles, recipes and data
files, and reads and writes its settings and data files in the same formats,
so a DoThingsBot installation can be copied over.

The settings file (`config.xml`) is read and written as Mag-nus's MagTools
`SettingsFile` does; DoThingsBot ships that code under the GNU Lesser
General Public License, version 2.1 (`LICENSE-LGPL-2.1`). Its port in this
repository is distributed under the GPL-3.0 as section 3 of the LGPL-2.1
allows.

The plugin is built on the OpenAC plugin SDK (MIT).

## Changes from the original

The port replaces Decal, Virindi Views and Windows mechanisms with OpenAC's
plugin API (see `README.md`, "Differences"). The modifications were made
in 2026 by Erik Nihlén and contributors.
