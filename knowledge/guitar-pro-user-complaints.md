---
updated: 2026-11-11
area: users, competitors
---

# What Guitar Pro users complain about

**Summary:** Most Guitar Pro reviews are positive (4–5 stars). The critical ones complain most
about weak built-in sounds and the lack of third-party plugins, fiddly mouse editing, the GP7/8
interface (no dark mode, poor 4K scaling), having only one audio track, and subscriptions.
Input lag and slow opening hardly ever come up, probably because most reviewers work on small
files. Counts are approximate: they show a tendency, not statistics.

**Related:** [guitar-pro-feature-gap](guitar-pro-feature-gap.md) (GP8's full feature set and what we lack), [system-breaking](system-breaking.md) (line breaking in our page view), [competitor-subscription-prices](competitor-subscription-prices.md) (what mySongBook and others charge),
[keyboard-layouts](keyboard-layouts.md) (how shortcuts are made layout-proof)

**Used by:** `docs/PLAN.md` §5.5 (requirements), §4.1 (business principle), §2 (positioning),
§20 (risks)

## Method

About 120 Trustpilot reviews (mostly 2024–2026, pages 1–4, 6 and 8), reviews on Thomann and
Guitar Gear Finder, Arobas support pages, and Arobas's own replies to reviews. All checked
2026-11-08. Statements by Arobas about its own product count as **verified**; reviews count as
**reported**.

## Findings

| # | Complaint | Evidence | Confidence |
|---|---|---|---|
| 1 | Built-in sounds weak or limited; no third-party plugins | Most frequent theme (~9 reviews): "the majority of the midi voices are pretty terrible"; Thomann: "RSE sounds even worse than standard MIDI"; no sound improvement over GP7 | reported |
| 2 | Mouse editing and selection are fiddly | ~9 reviews: "Selecting a specific group of bars is like picking a lock with your mouse cursor"; sticky mixer faders. Arobas confirms a note can't be dragged with the mouse | reported; Arobas statement verified |
| 3 | UI: GP7/8 redesign disliked, no dark mode, poor 4K scaling | ~7 reviews on the redesign, ~4 on dark mode / 4K. Arobas: dark mode is planned; 4K scaling is limited by their UI framework (Qt) | reported; Arobas statements verified |
| 4 | Only one audio track; manual sync is hard | ~6 reviews: "getting the tempo just right is often difficult"; "Only one audio file can be added per Guitar Pro file" | reported |
| 5 | Layout control is unintuitive: line breaks, bar markings, page defaults, chord diagram size | ~5 reviews | reported |
| 6 | Crashes; no session restore | Crash reports on Windows 11; a request to reopen all open files after a crash | reported |
| 7 | Keyboard shortcuts break on non-English keyboard layouts | Trustpilot; Arobas says it is investigating | reported; Arobas statement verified |
| 8 | No different meters per track at the same time (polymeter) | Arobas: "the time signature applies to the entire score" | verified |
| 9 | File interop: no MuseScore import; MIDI export and external-synth playback buggy for years | Trustpilot; Thomann: MIDI issues "reported by email over 4+ years" | reported |
| 10 | Drum entry is awkward for non-guitarists | One Capterra review: Sibelius felt more intuitive for drums | reported, via search summary only |
| 11 | No free viewer; mobile costs extra; no iPhone app | "unless the student buys the full software, I can't even share it with them" | reported |
| 12 | Only shuffle, no adjustable swing | One blog comment | reported |
| 13 | No Linux version | Arobas: not supported, no plans; Wine runs it unreliably | verified ([Arobas: Linux](https://support.guitar-pro.com/hc/en-us/articles/360000415029-GP8-Guitar-Pro-and-Linux-is-Guitar-Pro-compatible-with-Linux)) |
| 14 | Subscriptions disliked | ~8 reviews about the mySongBook subscription; the one-time price is praised | reported |
| 15 | Licences: 5-computer limit with no self-service page; old versions stop working | Arobas support pages; reviews | limit verified ([Arobas: activations](https://support.guitar-pro.com/hc/en-us/articles/360000573165-GP8-How-can-I-manage-my-activation-count)); rest reported |
| 16 | Transcription from audio or PDF wanted | Some users ask for it; count not recorded | reported |

**Rarely mentioned: input lag and slow opening.** Reviewers mostly work on small files; the
problem shows up with full band arrangements like our benchmark song (see
[guitar-pro-8-baseline](guitar-pro-8-baseline.md)). **reported**: absence across the reviews
read, 2026-11-08

## Sources

All checked 2026-11-08:
[Trustpilot](https://www.trustpilot.com/review/www.guitar-pro.com) (pages 1–4, 6, 8),
[Thomann reviews](https://www.thomannmusic.com/arobas_music_guitar_pro_8_reviews.htm),
[Guitar Gear Finder review](https://guitargearfinder.com/reviews/guitar-pro-8-review/),
[Capterra](https://www.capterra.com/p/166265/Guitar-Pro/reviews) (search summaries only),
[Arobas: Linux](https://support.guitar-pro.com/hc/en-us/articles/360000415029-GP8-Guitar-Pro-and-Linux-is-Guitar-Pro-compatible-with-Linux),
[Arobas: activations](https://support.guitar-pro.com/hc/en-us/articles/360000573165-GP8-How-can-I-manage-my-activation-count),
[Arobas blog: dark mode](https://www.guitar-pro.com/blog/p/48507-namm-show-2025-the-prototype-of-the-new-guitar-pro-mobile-app-unveiled).

## Dead ends

- Reddit and the KVR forum block automated reading (2026-11-08).
- Capterra refused access; only search-result summaries were available (2026-11-08).

## Open questions

- What do Reddit (r/GuitarPro, r/Guitar) and KVR users complain about? Needs reading by hand,
  or a source that allows automated access.
- Do drummers and bassists complain about different things than guitarists? The reviews
  rarely say which instrument the reviewer plays.

## Changelog

- 2026-11-08: research done (recorded in `docs/PLAN.md` §5.5 v0.3)
- 2026-11-09: moved into the vault; the plan keeps the requirements and links here
- 2026-11-09: linked to competitor-subscription-prices
- 2026-11-11: links to the notes of spike S2
- 2026-11-25: linked to guitar-pro-feature-gap; reviewed, nothing outdated
