---
updated: 2026-11-10
area: business
---

# AWS hosting costs for the sync server (Frankfurt)

**Summary:** For 100 bands storing scores only (Phase 2a), the AWS bill in Frankfurt
(eu-central-1) is about **$40 a month** using Lightsail: one 2 GB instance, a 1 GB managed
Postgres, a 100 GB object-storage bucket, snapshots and email. That is about $0.40 per band.
Audio (M6 and Phase 3) is the cost that can grow: storage is cheap, but **download traffic beyond
the free allowances costs $0.09/GB**, so audio needs storage caps and compressed playback copies.
Payment fees (Paddle: 5% + $0.50 per transaction) cost more per band than AWS does.

**Used by:** `docs/PLAN.md` §4.1 (pricing sketch)

**Related:** [competitor-subscription-prices](competitor-subscription-prices.md) (what the market charges),
[open-source-hosted-business](open-source-hosted-business.md) (the business model this prices),
[loro-crdt](loro-crdt.md) (measured size of a song as a document)

## Findings

### AWS list prices, Frankfurt (eu-central-1), on-demand, USD

Primary source: the AWS Price List bulk API,
`https://pricing.us-east-1.amazonaws.com/offers/v1.0/aws/<service>/current/eu-central-1/index.json`
(publication dates 2026-11-03/04). Monthly = hourly × 730.

| Item | Price | Confidence |
|---|---|---|
| Lightsail instance 1 GB with public IPv4 | $0.0094/h ≈ **$6.86/month** | verified, price list, 2026-11-09 |
| Lightsail instance 2 GB with public IPv4 | $0.01612/h ≈ **$11.77/month** | verified, price list, 2026-11-09 |
| Lightsail instance 4 GB with public IPv4 | $0.03225/h ≈ $23.54/month | verified, price list, 2026-11-09 |
| Lightsail managed DB, 1 GB standard | $0.0202/h ≈ **$14.72/month** | verified, price list, 2026-11-09 |
| Lightsail managed DB, 1 GB high availability / 2 GB standard | $0.0403/h ≈ $29.43/month | verified, price list, 2026-11-09 |
| Lightsail object storage bundles | **$1 (5 GB), $3 (100 GB), $5 (250 GB)** per month; $0.0245/GB above the quota | verified, price list, 2026-11-09 |
| Lightsail snapshots | $0.05/GB-month | verified, price list, 2026-11-09 |
| Lightsail transfer above a bundle's quota | $0.09/GB | verified, price list, 2026-11-09 |
| S3 Standard storage | **$0.0245/GB-month** (first 50 TB) | verified, price list, 2026-11-09 |
| Data transfer out to the internet (EC2, S3, …) | **first 100 GB/month free (all regions combined)**, then $0.09/GB up to 10 TB | verified, price list (AWSDataTransfer), 2026-11-09 |
| SES outbound email | $0.0001 per recipient ($0.10 per 1,000) | verified, price list, 2026-11-09 |
| RDS PostgreSQL db.t4g.micro single-AZ | ≈ $0.019/h ≈ $14/month; multi-AZ ≈ $0.037/h | reported: [Spare Cores](https://sparecores.com/database/aws/db.t4g.micro), [Bytebase](https://www.bytebase.com/dbcost/rds/instance/db.t4g.micro/), 2026-11-09 |
| Public IPv4 address (EC2, RDS, …) | $0.005/h ≈ $3.60/month each, since 2024-02-01 | verified: [AWS News Blog](https://aws.amazon.com/blogs/aws/new-aws-public-ipv4-address-charge-public-ip-insights), 2026-11-09 |
| CloudFront | 1 TB/month transfer out and 10 M requests always free on pay-as-you-go (since Dec 2021); the newer flat-rate "Free" plan is a separate 100 GB offer | reported: [AWS CloudFront pricing](https://aws.amazon.com/cloudfront/pricing/pay-as-you-go), [AWS blog on flat-rate plans](https://aws.amazon.com/blogs/networking-and-content-delivery/introducing-flat-rate-pricing-plans-with-no-overages), 2026-11-09 |

- Lightsail prices are bundles: the instance price includes the IPv4 address, SSD and a monthly
  transfer quota, which makes the bill predictable. **unverified**: the size of the transfer quota
  per bundle in Frankfurt (the price list only says "above bundle quota"); check the Lightsail
  pricing page.
- Lightsail added larger managed-database bundles (up to 8 vCPU, 32 GB) in January 2026.
  **reported**: [AWS What's New](https://aws.amazon.com/about-aws/whats-new/2026/01/larger-managed-database-bundles-lightsail), 2026-11-09

### Payment provider

- **Paddle** (merchant of record: collects and files VAT, issues invoices): **5% + $0.50 per
  transaction**, no monthly fee; custom pricing reportedly for products under $10. Lemon Squeezy
  charges the same headline rate. Stripe is 2.9% + $0.30 but is not merchant of record (VAT is
  then our job). **reported**: [Spendflo](https://spendflo.com/vendors/paddle),
  [refgrow](https://refgrow.com/tools/saas-payment-fees),
  [dev.to comparison](https://dev.to/jettfu/stripe-vs-paddle-vs-lemon-squeezy-fee-comparison-2026-2c77),
  2026-11-09. Confirm on paddle.com before signing up.
- On a €5 monthly payment the fixed $0.50 alone is ~9%; on a yearly payment it is negligible.
  (Arithmetic.)

### Cost model, 100 bands (own estimate, 2026-11-09)

Assumptions, all ours: 4–5 members per band; 50 songs per band; ~10 MB per song including CRDT
history and snapshots (the benchmark song is 1.3 MB of XML, PLAN §6); ~30 notification emails per
member per month; 1 USD ≈ €0.86 (**unverified**, rounded).

**Phase 2a, scores only**

| Item | $/month |
|---|---|
| Lightsail 2 GB app server | 11.77 |
| Lightsail Postgres 1 GB | 14.72 |
| Lightsail bucket 100 GB (≈ 50 GB of songs + backups) | 3.00 |
| Snapshots (~40 GB) | 2.00 |
| SES (~15,000 emails) | 1.50 |
| DNS (Route 53 zone, **unverified** $0.50) | 0.50 |
| Staging server, Lightsail 1 GB (optional) | 6.86 |
| **Total** | **≈ 40 (≈ €35)** |

**Audio added (M6 / Phase 3)**: 15 GB per band stored (1.5 TB) ≈ $37; members download ~5 GB each
per month ≈ 2 TB, of which 1 TB is free via CloudFront and the rest at roughly $0.085–0.09/GB
(**unverified** for CloudFront Europe) ≈ $90. **≈ $125 more, ≈ $1.25 per band.** Serving
compressed playback copies (Opus) instead of WAV/FLAC cuts the traffic by roughly 5–10×.

**Non-AWS fixed costs** (rough estimates, **not researched**): domain, business mailbox, legal
texts (imprint, privacy policy), Windows code signing, tax advisor: ≈ €60/month together.

## Dead ends

- Third-party aggregator pages for Lightsail gave US prices only; the AWS bulk price-list JSON
  per region is the reliable source and is small enough to download (S3 0.5 MB, Lightsail
  0.2 MB, AWSDataTransfer 1.5 MB). (2026-11-09)
- The Lightsail price-list JSON has no `productFamily` attribute; filter by the description text.
  (2026-11-09)
- An older table claiming $0.02/GB egress for Frankfurt is outdated; the price list says $0.09.
  (2026-11-09)

## Open questions

- Lightsail transfer quota per bundle in Frankfurt; CloudFront Europe price per GB.
- Does Paddle charge its 5% on the price including VAT? (Assumed yes in the model.)
- Real storage per song over its life. First measurement (spike S1, 2026-11-10, own,
  `docbench`; details in [loro-crdt](loro-crdt.md)): the benchmark song as a document
  snapshot with its history is 687 KB, 374 KB deflated; about 5,000 further edits added
  roughly 200 KB; one note change is a 145-byte update. So scores are far below the 10 MB per
  song assumed above, which leaves that figure to versions, comments and attachments; audio
  stays the cost driver. Still unknown: growth over months of real editing.

## Changelog

- 2026-11-09: created (hosting cost and break-even question for the business model, PLAN §4.1)
- 2026-11-10: first measured document size per song (spike S1) under open questions
