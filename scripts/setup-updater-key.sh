#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# One-time setup of the key that signs the app's updates (#252). Run it once, as the repository's
# owner, on your own computer (needs node, and `gh` logged in with the right to set secrets):
#
#   scripts/setup-updater-key.sh [key file]        (default: ~/.tauri/taktloft-updater.key)
#
# It makes a key pair with the Tauri CLI, stores the private key as the repository secret
# TAURI_SIGNING_PRIVATE_KEY (the Release workflow signs the installers with it) and puts the public
# key into apps/desktop/tauri.conf.json (`plugins.updater.pubkey`), which every installed app
# trusts from then on. Commit that change in a pull request; releases published after it can be
# updated to from the app. The key has no password: GitHub keeps the secret encrypted, and a
# password in a second secret next to it would protect nothing more.
#
# KEEP THE PRIVATE KEY FILE: GitHub never shows a secret again. Whoever has it can sign updates
# that every installed app accepts, and without it no app can be updated any more: a new key
# means everybody installs once by hand. Put it into a password manager, and never in the
# repository (the file is outside it).
#
# Running it again refuses while the key file exists; to replace a key (lost, or leaked: then
# say so in the release notes) move the file away first.

set -euo pipefail
cd "$(dirname "$0")/.."

key="${1:-$HOME/.tauri/taktloft-updater.key}"
if [ -e "$key" ] || [ -e "$key.pub" ]; then
    echo "setup-updater-key: $key exists already; it is the key the app trusts. Move it away to make a new one." >&2
    exit 1
fi
command -v gh >/dev/null || { echo "setup-updater-key: gh is not installed" >&2; exit 1; }

[ -x apps/desktop/node_modules/.bin/tauri ] || npm ci --ignore-scripts --prefix apps/desktop
mkdir -p "$(dirname "$key")"
apps/desktop/node_modules/.bin/tauri signer generate --ci -w "$key" >/dev/null
chmod 600 "$key"

# The secret first: if gh can't set it, the repository stays as it was.
if ! gh secret set TAURI_SIGNING_PRIVATE_KEY < "$key"; then
    echo "setup-updater-key: the secret could not be set. The key pair stays in $key; set the secret yourself (Settings → Secrets and variables → Actions → TAURI_SIGNING_PRIVATE_KEY, the content of that file) and put $key.pub into apps/desktop/tauri.conf.json." >&2
    exit 1
fi

node -e '
const fs = require("fs");
const file = "apps/desktop/tauri.conf.json";
const text = fs.readFileSync(file, "utf8");
if (!/"pubkey": "[^"]*"/.test(text)) throw new Error("no plugins.updater.pubkey in " + file);
const key = fs.readFileSync(process.argv[1], "utf8").trim();
fs.writeFileSync(file, text.replace(/"pubkey": "[^"]*"/, () => `"pubkey": "${key}"`));
' "$key.pub"

echo
echo "Done. The private key is in $key (back it up now) and in the repository secret."
echo "The public key is in apps/desktop/tauri.conf.json: commit it in a pull request."
