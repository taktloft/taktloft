<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Security policy

Taktloft is in early development and has no released version yet. Fixes go into `main`; there
are no older versions to patch.

## Reporting a vulnerability

Please report it **privately**, not as a public issue: on the repository's **Security** tab
choose **Report a vulnerability** (GitHub's private vulnerability reporting). Say what you
found, how to reproduce it (a minimal song file, if a file triggers it) and what you think
the impact is. You will get an answer as soon as the maintainer can give one; this is a small
project, so there is no guaranteed response time.

## What counts

Taktloft opens files from other people and loads plugins, so the interesting cases are:

- A crafted song file (`.tlft`, `.gp`, `.gpx`, `.gp5`, `.gp4`, `.gp3`, `.tg`, `.mid`, `.mscz`, `.musicxml`, `.mxl`) that crashes the app, hangs it, reads
  or writes files it shouldn't, or runs code.
- Problems in how Taktloft hosts plugins, downloads sounds or instruments, or handles
  its own data folder.
- Anything in the future server (accounts, sharing) once it exists.

Not in scope: bugs inside a third-party plugin you chose to load, and attacks that already
need full control of your computer.
