// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the app's help lives: the handbook (plan §18.1) at docs.taktloft.com, which keeps every
// version (#256). A link from the app opens the page of the app's own version, so it describes
// what the app does; a build that is no release (a nightly, a development build) opens `next`,
// the handbook of `main`. A page that the version's handbook doesn't have goes on to the latest
// version: the handbook's 404 page does that (handbook/astro.config.mjs), not the app, so it
// needs no network request here and works for every link.

/** The one place that knows the handbook's address. */
export const HANDBOOK = "https://docs.taktloft.com";

/** A release's version number (`1.2.3`, `1.2.3-rc1`). Builds that aren't a release carry
 *  `0.0.0` (the workspace's placeholder) or none (the browser). */
const RELEASE = /^(?!0\.0\.0$)\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/;

let appVersion = "";

/** Tells the help links which version the app is (`Config.version`), once at start. */
export function setAppVersion(version: string): void {
  appVersion = version;
}

/** The address of a handbook page, `how-to/lyrics` or `/how-to/lyrics/`, for `version` (the
 *  app's by default); nothing for the home page. A section after `#` (`how-to/lyrics#keys`). */
export function handbookUrl(page = "", version = appVersion): string {
  const folder = RELEASE.test(version) ? `v${version}` : "next";
  const [name = "", section] = page.split("#");
  const path = name.replace(/^\/+|\/+$/g, "");
  return `${HANDBOOK}/${folder}/${path ? `${path}/` : ""}${section ? `#${section}` : ""}`;
}

/** Opens a handbook page: in a tab of the browser, in the desktop app in the system browser
 *  (the app lets nothing else open a window, `popout_window` in apps/desktop). `version`: the
 *  handbook of another version (the update's "What's new"). */
export function openHandbook(page = "", version = appVersion): void {
  window.open(handbookUrl(page, version), "_blank", "noopener");
}
