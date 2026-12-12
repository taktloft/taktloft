---
updated: 2026-12-12
area: platforms, legal
---

# Windows code signing

**Summary:** Signing the installer with a certificate from a certificate authority (CA) tells
Windows who published it; SmartScreen warnings fade only as the signed file gains reputation
(since March 2024 EV certificates no longer skip that). There is no free CA for this (no Let's
Encrypt equivalent). Cheapest routes: Microsoft's Artifact Signing (formerly Trusted Signing),
about $9.99/month, but individuals only in the US and Canada; a commercial OV certificate with
cloud signing, roughly $130-510/year; SignPath Foundation (free, for OSI-licensed public
projects, but the publisher then reads "SignPath Foundation").

**Used by:** #251 (Windows code signing), #250 (Release workflow)

**Related:** [tauri-webview](tauri-webview.md) (installers, NSIS), [github-actions](github-actions.md)
(Release workflow runs on GitHub runners), [aws-hosting-costs](aws-hosting-costs.md) (code signing
was a placeholder in the fixed costs)

## Findings

- **How it works:** the publisher signs the file with a private key; the certificate (issued
  after the CA checked the publisher's identity) is embedded with a timestamp. Windows shows
  the verified publisher name instead of "Unknown publisher". Standard X.509/Authenticode
  mechanism. **reported**: [Microsoft: code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options), checked 2026-12-12
- **SmartScreen:** reputation is built by real-world downloads of the signed file; EV certificates
  are "same as OV since 2024" (the instant bypass is gone, dated March 2024 by SSL.com). A signed
  but new file can still warn for a while. **reported**: [Microsoft: code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options); [SSL.com EV](https://www.ssl.com/products/software-integrity/code-signing/ev/), checked 2026-12-12.
  This means #251's "fresh machine installs without a SmartScreen block" may not hold on day one
  for any certificate type.
- **Private key storage:** since June 2023 the CA/Browser Forum requires OV/EV keys on a hardware
  token or HSM; a cloud HSM (e.g. SSL.com eSigner) satisfies it, so CI can sign without a USB
  token. **reported**: same Microsoft page, checked 2026-12-12
- **Prices of certificates:** OV about $150-300/year, EV $400+/year (Microsoft's range);
  SSL.com EV $349/year; comparison sites put OV with cloud signer for an individual outside
  the US/Canada at about $310-510. **reported**: Microsoft page; SSL.com; [shattered.io comparison](https://shattered.io/code-signing-certificate-azure-artifact-signing-vs-ssl-com-digicert-sectigo-2026/), checked 2026-12-12
- **Artifact Signing (formerly Trusted Signing, Azure):** Basic $9.99/month (5,000 signatures,
  one certificate profile per type), Premium $99.99/month (100,000 signatures); overage $0.005 per
  signature; billing starts when the account is created, not pro rata. The official pricing page
  rendered without figures in the search tool, so the numbers come from several third-party
  guides. **reported**: [innFactory](https://innfactory.de/en/cloud/azure/products/artifact-signing/), [gdgsoft](https://www.gdgsoft.com/faq/azure-trusted-signing-cost-effective-exe-code-signing), [Azure pricing page](https://azure.microsoft.com/en-us/pricing/details/artifact-signing/), checked 2026-12-12
- **Artifact Signing eligibility:** organizations in the US, Canada, EU, UK (one guide: needs a
  verifiable history of 3+ years); **individual developers only in the US and Canada** (Microsoft
  quickstart as quoted by third parties). The owner is an individual in Germany, so the individual
  route is probably closed; an organization route would need a registered business.
  **reported**, country lists vary between sources, checked 2026-12-12
- **SignPath Foundation:** free certificate for open-source projects: OSI-approved licence (one
  guide: no dual licensing), public repository, signed artifacts built in GitHub Actions,
  MFA for all members, a published code-signing policy with the wording "Free code signing
  provided by SignPath.io, certificate by SignPath Foundation". The certificate belongs to the
  Foundation, so it is the displayed publisher. No liability for signed software.
  **reported**: [SignPath open source](https://about.signpath.io/product/open-source), example policies of other projects, checked 2026-12-12
- **Taktloft is GPL-3.0-or-later** (CLAUDE.md), which is OSI-approved, but the repository is
  private for now; SignPath needs it public.
- **Tauri:** a custom `signCommand` for the Windows bundle exists in Tauri's config (so signing
  with any cloud tool can run during the build). **unverified**: from memory of Tauri docs, not
  re-read for this note. `nsExec` (used by our NSIS hooks) isn't on Tauri's list of signed NSIS
  plugins ([tauri-webview](tauri-webview.md)); check what that means for a signed installer.

## Dead ends

- WebSearch returned no dollar figures from the official Azure pricing page (rendered blank);
  prices are from third-party guides (2026-12-12). Open the page in a browser to confirm.
- No vendor's own terms were read in full; SignPath's terms page is marked partly draft.

## Open questions

- Is the owner (individual in Germany) eligible for any Artifact Signing route, or does it need
  a registered business? Check Microsoft's current quickstart.
- Does SignPath accept a project that is private today; do we publish the repository first?
- Which route fits the Release workflow's $12/month runner budget ([github-actions](github-actions.md)):
  all of them sign in seconds, so signing adds negligible minutes.

## Changelog

- 2026-12-12: created from web searches while explaining #251 (no vault note on signing existed;
  [tauri-webview](tauri-webview.md) listed it as not researched)
