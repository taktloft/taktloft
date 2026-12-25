// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The folder structure of ui/src (#377): which folders there are, in which layer each sits, and
// which layers may import which. The one place that says it; ui/README.md explains it,
// scripts/importrules.mjs (#378, run by `./build.sh check`) holds the code to it.
//
// Highest layer first. A layer may import itself (inside one folder) and the layers in `below`;
// `isolated` layers also keep their folders apart: a panel never imports another panel.
// `paths` are relative to ui/src: a folder ends in `/`, anything else is one file. A file that
// no entry names is `core` if it sits flat in src/ and an error otherwise (a new folder needs a
// line here).
export const LAYERS = [
  {
    name: "entry", // composes everything: the start-up and the pieces of the window main.ts wires up
    paths: ["main.ts", "focus.tsx", "lcd.tsx", "songtabs.tsx", "trackheaders.tsx", "landing.tsx", "open.tsx", "main/"],
    below: ["panels", "widgets", "shell", "core", "bridge", "base"],
  },
  {
    name: "panels", // the dockable windows; each in its own folder
    paths: ["inspector/", "mixer/", "automation/", "overview/", "drumgrid/", "instrument/", "tuner/", "pagestyle/", "export/", "search/", "settings/"],
    below: ["widgets", "shell", "core", "bridge", "base"],
    isolated: true,
  },
  { name: "widgets", paths: ["widgets/"], below: ["shell", "core", "bridge", "base"] }, // parts several panels use
  { name: "shell", paths: ["shell/"], below: ["core", "bridge", "base"] }, // the dock, pop-outs, rail; panels know only shell/registry.ts
  { name: "core", paths: ["app/", "view/"], flat: true, below: ["bridge", "base"] }, // app store, editor, view (and its parts in view/), renderer, ...
  { name: "bridge", paths: ["bridge/"], below: ["base"] }, // the engine's side: transport, protocol, api
  { name: "base", paths: ["i18n.ts", "paraglide/"], below: [] },
];
