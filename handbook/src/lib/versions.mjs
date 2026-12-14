// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the version dropdown and the version banner know (#596). The site publishes one handbook
// per release (#595); each is a frozen build that doesn't know about the versions that came
// after it, so both read `/versions.json` at runtime:
//
//   { latest: {version, path} | null, prerelease: {version, path} | null, next: {path},
//     stable: [{version, series, path}] }
//
// Plain functions on that data; only `loadVersions` touches the browser.

let loaded;

/** `/versions.json` of the site, read once per page (the dropdown and the banner share it).
 *  Resolves to `null` when there is none (a local build, a host without it, offline). */
export function loadVersions() {
  loaded ??= fetch("/versions.json")
    .then((response) => (response.ok ? response.json() : null))
    .catch(() => null);
  return loaded;
}

const trimSlashes = (path) => path.replace(/\/+$/, "");

/** Which version a build is, from the base it was built for: "" is the site root (the latest
 *  stable version), "/next" is `main`, "/v1.2.3" a release. */
export function currentVersion(base, versions) {
  const folder = trimSlashes(base);
  if (folder === "/next") return { kind: "next" };
  const match = /^\/v(.+)$/.exec(folder);
  const version = match ? match[1] : versions?.latest?.version;
  if (!version) return { kind: "latest", version: undefined };
  if (version === versions?.latest?.version) return { kind: "latest", version };
  if (version === versions?.prerelease?.version) return { kind: "prerelease", version };
  return { kind: "old", version };
}

/** The entries of the dropdown, in this order: the latest stable version, the release
 *  candidate (while it is ahead), `next`, then one entry per older minor series. Each entry is
 *  `{id, version?, path}`; `labels` turns it into the text (`latest`, `prerelease`, `next`
 *  and `old` templates with `{version}`). A build of an older patch version that isn't one of
 *  the series entries gets an entry of its own, so the dropdown can show where you are. */
export function entries(versions, current, base = "") {
  if (!versions) return [];
  const list = [];
  if (versions.latest) list.push({ id: "latest", version: versions.latest.version, path: versions.latest.path });
  if (versions.prerelease) list.push({ id: "prerelease", version: versions.prerelease.version, path: versions.prerelease.path });
  if (versions.next) list.push({ id: "next", path: versions.next.path });
  for (const entry of versions.stable ?? []) {
    if (entry.version === versions.latest?.version) continue;
    list.push({ id: "old", version: entry.version, path: entry.path });
  }
  if (list.length < 2) return [];
  if (current.kind === "old" && !list.some((entry) => entry.version === current.version)) {
    list.push({ id: "old", version: current.version, path: `${trimSlashes(base)}/` });
  }
  return list;
}

/** Which entry of `entries()` is the page being read. */
export function selected(list, current) {
  if (current.kind === "next" || current.kind === "latest") return list.find((entry) => entry.id === current.kind);
  return list.find((entry) => entry.version === current.version);
}

/** The pages to try when going to another version, best first: the same page, then the home
 *  page of the same language, then the home page of the version. `pathname` is the page being
 *  read and `base` the one it was built for. */
export function candidates(pathname, base, targetPath, hash = "") {
  const rest = pathname.startsWith(trimSlashes(base)) ? pathname.slice(trimSlashes(base).length) : pathname;
  const page = rest.startsWith("/") ? rest : `/${rest}`;
  const target = trimSlashes(targetPath);
  const result = [`${target}${page}${hash}`];
  if (/^\/de(?=\/|$)/.test(page)) result.push(`${target}/de/`);
  result.push(`${target}/`);
  return [...new Set(result)];
}

/** The first of `paths` that exists on the site (a HEAD request), else the last one. */
export async function firstThatExists(paths) {
  for (const path of paths.slice(0, -1)) {
    try {
      if ((await fetch(path, { method: "HEAD" })).ok) return path;
    } catch {
      // Offline or blocked: fall through to the next one.
    }
  }
  return paths[paths.length - 1];
}

/** What the banner says: `null` on the latest stable version, else the kind of notice and the
 *  version to point to (`latest`, if there is one). */
export function banner(versions, current) {
  if (!versions || current.kind === "latest") return null;
  const latest = versions.latest?.version;
  if (current.kind === "next") return { kind: "next", latest };
  if (current.kind === "prerelease") return { kind: "prerelease", version: current.version, latest };
  return latest ? { kind: "old", version: current.version, latest } : null;
}

/** Fills the `{version}` of a template. */
export const fill = (template, version) => template.replaceAll("{version}", version ?? "");
