---
updated: 2026-11-15
area: tooling
---

# Claude Code: sending files from a session to the phone app

**Summary:** A Claude Code session can only hand a file (audio, image, report) to the person's
Claude app with its `SendUserFile` tool when the session runs as a thread of a Claude Code
*project*. A plain cloud or Remote Control session refuses with "this session is not on a
project thread". Projects are a public beta on Pro, Max and Ultra plans, started at
claude.ai/code, in the desktop app's Code tab or in the mobile app. Files a thread produces
land in the project's Library. Outside a project, the fallback is to commit and push the file
to a branch.

**Related:** [github-actions](github-actions.md) (CI artifacts as another way to get build output)

## Findings

- In a cloud session started from the phone app (not in a project), `SendUserFile` with a
  0.2 MB WAV returned "not delivered: this session is not on a project thread, so it has
  nowhere to place a file". **verified**: own test, 2026-11-15
- "A project is one ongoing conversation where Claude coordinates a stream of related work …
  it starts a thread for each task"; each thread is usually a cloud session, or a local one
  via Remote Control ("Work locally" in the + menu). An existing cloud session can be moved
  with "Continue in project" from the sidebar menu. **verified**:
  [Claude projects docs](https://code.claude.com/docs/en/claude-projects.md), checked 2026-11-15
- "Files a thread produced are also in the project's Library" (Library button beside
  Threads in the project header). The docs don't say how the mobile app shows them.
  **verified**: [Claude projects docs](https://code.claude.com/docs/en/claude-projects.md), checked 2026-11-15
- Projects are "in public beta on Pro, Max, and Ultra plans and rolling out gradually", not
  yet on Team or Enterprise; usable at claude.ai/code, desktop Code tab and mobile app.
  **verified**: [Claude projects docs](https://code.claude.com/docs/en/claude-projects.md), checked 2026-11-15
- Remote Control and cloud-session docs only cover files going *to* Claude (attach a photo or
  file in the app); nothing about files coming back. **verified**:
  [Remote Control](https://code.claude.com/docs/en/remote-control),
  [Claude Code on the web](https://code.claude.com/docs/en/claude-code-on-the-web), checked 2026-11-15
- Users report `SendUserFile` problems: images as blank cards in the iOS app and web
  (issue 86475), tool missing in `claude remote-control` server-mode sessions (67631), .apk
  files as grey non-clickable boxes on Android (64134). **reported**:
  [claudeissues.com 86475](https://claudeissues.com/issue/86475-remote-control-senduserfile-images-render-as-blank-inert-cards-in-ios-app-and-cl),
  [67631](https://claudeissues.com/issue/67631-senduserfile-not-available-in-remote-control-server-mode-sessions),
  [64134](https://claudeissues.com/issue/64134-bug-remote-control-android-version-always-fails-to-deliver-apk-files), checked 2026-11-15

## Dead ends

- No official page documents `SendUserFile` itself (2026-11-15).
- docs.rs `ai-agent` "send_user_file" is an unrelated third-party crate (2026-11-15).

## Open questions

- Does an audio file sent from a project thread play inside the mobile app, or only download?
  Test by sending one from a project thread.

## Changelog

- 2026-11-15: created (owner wanted test audio sent to the phone app; delivery failed outside a project)
