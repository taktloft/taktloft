---
updated: 2026-12-12
area: platforms, legal
---

# Windows code signing

**Summary:** Signing tells Windows who published an installer; SmartScreen warnings fade only
as the certificate gains reputation (EV no longer skips that since 2024). No free CA exists (no
Let's Encrypt equivalent), and prices are per year, not per signature. For an individual
developer in the EU (as of 2026-12-12): Microsoft's Artifact Signing is closed (individuals US/Canada only);
SignPath Foundation needs a project with an established reputation; the cheapest route is
**Certum's Open Source Code Signing in the cloud, €49/year** (individuals, public project, no
commercial distribution; CI use unclear). The **Microsoft Store** signs MSIX packages for free.
Otherwise a standard individual OV certificate costs about €130–210/year.

**Used by:** #251 (Windows code signing), #250 (Release workflow)

**Related:** [tauri-webview](tauri-webview.md) (installers, NSIS), [github-actions](github-actions.md), [tauri-updater](tauri-updater.md) (the separate update signature)
(Release workflow)

## Findings

### How it works and why it costs money

- The publisher signs the file with a private key; the certificate (issued after the CA checked
  the publisher's identity) and a timestamp are embedded. Windows shows the verified publisher
  instead of "Unknown publisher". **reported**: [Microsoft: code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options), checked 2026-12-12
- **SmartScreen:** reputation is built by real-world downloads; EV is "same as OV since 2024"
  (instant bypass gone, March 2024 per SSL.com). A newly signed file can still warn for a while,
  so #251's "no SmartScreen block on a fresh machine" may not hold on day one. A certificate
  carries reputation across releases; an unsigned file's reputation is per file hash and starts
  over with every release (the latter **unverified**, widely stated). **reported**: Microsoft page above; [SSL.com EV](https://www.ssl.com/products/software-integrity/code-signing/ev/), checked 2026-12-12
- **Key storage:** since June 2023 the CA/Browser Forum requires keys on a hardware token or HSM
  (a cloud HSM counts), so a key file in a repository secret is not allowed. **reported**: Microsoft page above, checked 2026-12-12
- **Validity:** since 2026-02-27 a code-signing certificate is valid at most 459 days; 2–3-year
  products need (free) reissues. **reported**: [Certum shop](https://shop.certum.eu/standard-code-signing-in-the-cloud.html), checked 2026-12-12
- Why it is expensive: the price pays for manual identity validation and the HSM, charged per
  year; signature counts don't matter except for Artifact Signing. (Our reading of the above.)

### Options for an individual developer in the EU

- **Certum Open Source Code Signing in the cloud (SimplySign):** €49 gross on the shop page
  (certum.eu's offer page says "from €25"; conflict unresolved), 1 year. Individuals only; the
  project "must be publicly available" and show the subscriber's relationship to it; a utility
  bill and an ID check are required. Publisher shows the person's name with "Open Source
  Developer". **Revoked if Certum finds it signs "software distributed commercially".**
  5,000 signatures/month. Signing needs the SimplySign desktop app and an access code from the
  phone app; non-interactive CI use is not documented. **verified**: [shop page](https://shop.certum.eu/open-source-code-signing-on-simplysign.html), [required documents](https://support.certum.eu/en/code-signing-required-documents/), [offer page](https://www.certum.eu/en/cert_offer_code_signing/), checked 2026-12-12
- **Certum Standard Code Signing in the cloud:** from €209 gross (offer page: "from €139"),
  individuals or organizations, no project or commercial restriction. **verified**: [shop page](https://shop.certum.eu/standard-code-signing-in-the-cloud.html), checked 2026-12-12
- **Other OV certificates:** about $150–300/year (Microsoft's range); an individual outside the
  US/Canada with a cloud signer about $310–510 at SSL.com. **reported**: Microsoft page; [shattered.io comparison](https://shattered.io/code-signing-certificate-azure-artifact-signing-vs-ssl-com-digicert-sectigo-2026/), checked 2026-12-12
- **EV:** $349+/year, no SmartScreen advantage any more; only needed for kernel drivers.
  **reported**: SSL.com, Microsoft page, checked 2026-12-12
- **Microsoft Store:** registration is free for individual developers (blog 2025-09-10; an older
  page still names a one-time ~$19). The Store re-signs **MSIX** packages with a Microsoft
  certificate, so no own certificate is needed; **EXE/MSI** installers submitted to the Store
  must be signed by us. Outside the Store an MSIX needs a trusted signature too. Whether Tauri
  can build an MSIX (it builds NSIS and MSI) is not checked. **verified**: [free registration](https://blogs.windows.com/windowsdeveloper/2025/09/10/free-developer-registration-for-individual-developers-on-microsoft-store/), [Store FAQ](https://learn.microsoft.com/en-us/windows/apps/publish/faq/get-started-with-the-microsoft-store), [Win32 via Store](https://learn.microsoft.com/en-us/windows/apps/distribute-through-store/how-to-distribute-your-win32-app-through-microsoft-store), checked 2026-12-12 (from search summaries of these pages)

### Not available

- **Artifact Signing (formerly Trusted Signing, Azure):** Basic $9.99/month (5,000 signatures),
  Premium $99.99/month; public-trust certificates for organizations in the US, Canada, EU, UK,
  but **individuals only in the US and Canada**; a March 2026 Q&A confirms a French individual was
  refused. GA January 2026 hints at "new region availability", no date. **reported**: [quickstart](https://learn.microsoft.com/azure/artifact-signing/quickstart), [Q&A](https://learn.microsoft.com/en-us/answers/questions/5810735/cant-create-a-new-trusted-signing-individual-ident), [GA blog](https://techcommunity.microsoft.com/blog/microsoft-security-blog/simplifying-code-signing-for-windows-apps-artifact-signing-ga/4482789); prices from [innFactory](https://innfactory.de/en/cloud/azure/products/artifact-signing/), checked 2026-12-12
- **SignPath Foundation:** free for OSI-licensed public projects, but the owner found (2026-12-12)
  that it expects proof of an established project reputation, which Taktloft doesn't have yet;
  the publisher would also read "SignPath Foundation". [SignPath open source](https://about.signpath.io/product/open-source)

### Tauri

- Tauri's Windows bundle has a custom `signCommand` that can call any signing tool during the
  build. **unverified** (from memory of Tauri docs). `nsExec`, used by our NSIS hooks, isn't on
  Tauri's list of signed NSIS plugins ([tauri-webview](tauri-webview.md)).

## Dead ends

- WebSearch showed the Azure pricing page without figures; Artifact Signing prices are from
  third-party guides (2026-12-12).
- SignPath Foundation: ruled out for now by the owner (reputation requirement), 2026-12-12.

## Open questions

- What exactly counts as "software distributed commercially" for Certum's open-source
  certificate? Ask Certum before buying it.
- Can SimplySign sign in CI without a phone, or is signing a manual step on the owner's machine
  (fine at a few releases a month)? The "Signtool and Jarsigner" support article may say.
- Can Tauri produce an MSIX for the Store, and would the Store route fit the SoundFont bundle?

## Changelog

- 2026-12-12: created from web searches while explaining #251
- 2026-12-12: added options for an individual developer in the EU (Certum open source and standard,
  Microsoft Store MSIX), confirmed Artifact Signing is closed to EU individuals, SignPath ruled
  out by the owner; restructured
- 2026-12-12: removed links to notes deleted in #547 (vault is public, #546)
- 2026-12-14: linked [tauri-updater](tauri-updater.md) (in-app updates, #252); the note itself was not changed.
