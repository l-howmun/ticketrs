# TicketRS Roadmap

TicketRS is a single-binary, self-hostable open-source event ticketing and mobile QR check-in platform built with **Laravel Rust**, **Inertia.js v3 (React + TypeScript + Tailwind v4)**, and **SQLite WAL / PostgreSQL**.

This roadmap tracks shipped milestones through `v1.8` and upcoming ideas for TicketRS. We intentionally avoid fixed calendar dates and focus on shipping complete, well-tested increments.

---

## Shipped (Foundation)

- **Zero-Oversell Seat Reservations:** Atomic SQL inventory decrements paired with Laravel Rust Durable Workflows (`HoldReservation`) for automatic hold expiry.
- **First-Class Free RSVP & Manual QR Payments:** Instant signed QR passes for free events, plus manual DuitNow / PayNow / PromptPay bank-transfer mode with 1-tap organizer approvals.
- **Mobile-First Door QR Scanner:** Rear-camera portrait scanner with constant-time HMAC-SHA256 (`TK1.*`) verification, atomic single-entry lock, Name Lookup fallback, and 24-hour signed zero-login volunteer URLs.
- **Organizer Auth & Policies:** Email/password + Google, GitHub, and Microsoft OAuth social login, encrypted per-organizer gateway secrets, `EventPolicy` ownership isolation, 1-click event duplication, and CSV attendee export.
- **Self-Hosting Ready:** Single-binary Rust + SQLite WAL (or PostgreSQL), white-label `.env` configuration, Tailwind v4 design tokens (`DESIGN.md`), and a `k6` flash-sale load test.

---

## Shipped — `v0.5` (Weekend-Ready)

Everything an organizer needs to confidently run a real event this weekend:

- [x] **Event Scheduling, Editing & Dynamic Tiers** ([#8](https://github.com/l-howmun/ticketrs/issues/8)): Real date/time + optional end time & timezone picker, full event edit/update, Draft vs. Published toggle, safe event deletion, and dynamic N ticket tiers with safe capacity guards.
- [x] **Cover Images, Social Previews & Manual QR Uploads** ([#9](https://github.com/l-howmun/ticketrs/issues/9)): Event cover banners with OpenGraph (`og:image`, `og:title`, `og:description`) metadata for WhatsApp/Telegram/X sharing, plus DuitNow / PayNow / bank QR image uploads shown directly at checkout.
- [x] **Confirmation Emails, Calendar Invites & Ticket Recovery** ([#10](https://github.com/l-howmun/ticketrs/issues/10)): Automatic confirmation email with QR pass link + `.ics` calendar attachment on order completion, plus a rate-limited *"Resend my ticket"* recovery page.
- [x] **Real Stripe Checkout Integration** ([#11](https://github.com/l-howmun/ticketrs/issues/11)): End-to-end Stripe Checkout Session redirects and verified `Stripe-Signature` webhooks alongside idempotent receipt deduplication.

---

## Shipped — `v1.0` (Public Launch — Zero-Friction Self-Hosting)

Making TicketRS effortless to evaluate, deploy, and share:

- [x] **Pre-Built Container Images & Releases** ([#12](https://github.com/l-howmun/ticketrs/issues/12)): Multi-arch GHCR Docker images (`ghcr.io/l-howmun/ticketrs`) and precompiled release binaries so a $5 VPS starts in seconds without compiling Rust.
- [x] **Single-Container Default** ([#13](https://github.com/l-howmun/ticketrs/issues/13)): Optional in-process background hold/queue runner so hobbyist self-hosters can run one container cleanly.
- [x] **Brand Identity & Docs Refresh** ([#14](https://github.com/l-howmun/ticketrs/issues/14)): SVG logo, GitHub social preview card, live public demo instance, screenshots & QR scanner GIF, and a clear comparison guide in `README.md`.
- [x] **One-Click Deploy Templates** ([#15](https://github.com/l-howmun/ticketrs/issues/15)): Ready-to-use templates for Docker Compose, Coolify, Fly.io, and Railway.

---

## Shipped — `v1.1` (Organizer Operations & Conversion)

Day-to-day organizer workflows that turn first-time testers into recurring event hosts:

- [x] **Order Voiding, Comp Tickets, Manual QR Receipts & Password Reset** ([#27](https://github.com/l-howmun/ticketrs/issues/27)): Void paid orders (atomic seat release + QR invalidation), issue speaker/VIP comp passes from `/dashboard`, attach transfer references/receipts on `manual_qr` orders, and add rate-limited organizer password reset emails.
- [x] **Promo & Early-Bird Discount Codes** ([#28](https://github.com/l-howmun/ticketrs/issues/28)): Percentage, fixed-amount, and 100% comp codes with optional tier scoping, atomic redemption limits, and expiry timestamps.
- [x] **Custom Attendee Registration Questions** ([#29](https://github.com/l-howmun/ticketrs/issues/29)): Configurable per-event fields (`text`, `select`, `checkbox`) validated at checkout, displayed in `/dashboard`, and included in formula-safe `attendees.csv` exports.
- [x] **Sold-Out Waitlist & Queued Attendee Broadcasts** ([#30](https://github.com/l-howmun/ticketrs/issues/30)): Waitlist signup & notifications when seats reopen, plus a queued *"Message Paid Attendees"* broadcast composer dispatched via the embedded worker.

---

## Shipped — `v1.2` (Self-Hosting & Production Readiness)

Hardening day-two operations, multi-replica storage, and white-label flexibility:

- [x] **SMTP, Amazon SES & S3/R2 Storage** ([#38](https://github.com/l-howmun/ticketrs/pull/38)): Native `SmtpTransport` (`STARTTLS`, implicit TLS, plain local SMTP) plus default-enabled `ses` and `s3` Cargo features for S3/Cloudflare R2/MinIO shared media storage.
- [x] **Stripe Expiry & Refund Alert Tracking** ([#38](https://github.com/l-howmun/ticketrs/pull/38)): Persistent `needs_refund_at` / `needs_refund_ref` alerts on late payments with 1-click **Mark Refunded** resolution and bounded Checkout session expiry.
- [x] **Unlimited Scanner Lookup, Pagination & Account Tools** ([#38](https://github.com/l-howmun/ticketrs/pull/38)): Signed `POST /api/events/{event}/attendees/lookup` beyond 200 tickets, server-side dashboard pagination/search, `/dashboard/account` profile/password settings, and `users:create` / `users:reset-password` CLI commands.
- [x] **White-Label Branding & Internationalization** ([#38](https://github.com/l-howmun/ticketrs/pull/38)): Runtime hex-validated `TICKET_BRAND_COLOR`, `TICKET_DEFAULT_CITY`, `TICKET_SHOW_POWERED_BY`, 26 currencies (including zero-decimal `JPY`/`KRW`/`VND`), and `Intl.supportedValuesOf('timeZone')` selection.

---

## Shipped — `v1.3` (UX, Security & Laravel Rust 0.5)

Modernizing accessibility, hardening browser security headers, enabling zero-friction hosted demos, and upgrading the framework core:

- [x] **Modern Web UX, Accessibility & Security Headers** ([#40](https://github.com/l-howmun/ticketrs/pull/40)): Accessible UI primitives (`PasswordInput`, `FileInput`, `CopyButton`, `<dialog>`-based `ConfirmDialog`), keyboard skip link, WAI-ARIA scanner tabs, semantic `<progress>` capacity bars, global `web_security_headers` middleware, and `Clear-Site-Data` on logout (`v1.3.0`).
- [x] **Render Free-Tier Demo & Auto-Seed** ([#39](https://github.com/l-howmun/ticketrs/pull/39), [#41](https://github.com/l-howmun/ticketrs/pull/41)): `render.yaml` Blueprint and guide, idempotent `TICKET_AUTO_SEED` outside production, PaaS env normalization, and Live Sandbox Demo banner/login helper (`v1.3.1`).
- [x] **Laravel Rust `0.5.0` & IPv6 `/64` Rate Limiting** ([#42](https://github.com/l-howmun/ticketrs/pull/42)): Upgraded to `laravel-rust 0.5.0`, keyed login throttling and reservation anti-scalping caps on `request.ip_network()`, added `APP_LOCALE` defaults, and patched `es-toolkit`/`semver` advisories (`v1.3.2`).

---

## Shipped — `v1.4` (Event-Day Operations & Conversion Polish)

Event-day resilience, attendee self-service, flexible tier controls, and real-time organizer integrations:

- [x] **Offline-Resilient Door Scanner (PWA) & Audited Undo Check-In** ([#43](https://github.com/l-howmun/ticketrs/pull/43)): Installable PWA manifest/service worker, signed local pass hash caching, queued offline check-in batch sync, and audited undo check-in from scanner and dashboard.
- [x] **Per-Ticket Attendee Names & Self-Service Transfers** ([#44](https://github.com/l-howmun/ticketrs/pull/44)): Per-ticket attendee editing on paid orders, self-service ticket transfers with HMAC QR rotation (invalidating prior passes), transfer audit trails, and recovery/broadcast routing to transferred holders.
- [x] **Tier Sales Windows, Secret Access Tiers & Shared Event Capacity** ([#45](https://github.com/l-howmun/ticketrs/pull/45)): Scheduled per-tier `sales_start_at` / `sales_end_at` windows (shifted on duplication), hidden invite-only access-code tiers, and event-level shared capacity caps across tiers, comps, reclaims, and waitlists.
- [x] **Automated 24h Pre-Event Reminders & Organizer Webhooks** ([#46](https://github.com/l-howmun/ticketrs/pull/46)): Scheduled `tickets:send-reminders` job with atomic deduplication and `.ics` invites, plus SSRF-hardened HMAC-SHA256 signed outbound organizer webhooks (`order.paid`, `order.voided`, `ticket.checked_in`, `ticket.transferred`, `webhook.test`) with one-time secret display and redelivery.

---

## Shipped — `v1.5` (Community Hubs, Local Payments & Event Scale)

Multi-organizer hubs, native Malaysian payment gateways, recurring event workflows, merchandise add-ons, and analytics exports:

- [x] **Organizer Profile Pages (`/o/{handle}`) & Hub Moderation** ([#59](https://github.com/l-howmun/ticketrs/pull/59)): Public organizer brand pages and optional admin approval gate (`TICKET_REQUIRE_ORGANIZER_APPROVAL`) for multi-organizer community hubs (keeping BYO direct payments).
- [x] **Native ToyyibPay & Billplz Hosted Checkout** ([#60](https://github.com/l-howmun/ticketrs/pull/60)): Native checkout redirects and verified server callbacks for ToyyibPay and Billplz with encrypted per-organizer credentials and optional global `.env` fallbacks.
- [x] **Recurring Event Series** ([#61](https://github.com/l-howmun/ticketrs/pull/61)): Series schedule generator for weekly/recurring meetups and workshops with public series date listings on event pages.
- [x] **Ticket Add-Ons & Merchandise** ([#62](https://github.com/l-howmun/ticketrs/pull/62)): Optional add-ons (t-shirts, lunch vouchers, parking passes) with atomic stock tracking, promo/checkout pricing, cancel/void restoration, duplication/series cloning, and conditional attendee CSV reporting.
- [x] **Check-In & Revenue Analytics Exports** ([#63](https://github.com/l-howmun/ticketrs/pull/63)): Event and dashboard check-in/revenue analytics summaries with formula-safe CSV exports.

---

## Shipped — `v1.6` (Localization, Hub Branding & Conference Scale)

Multi-organizer brand identity, localized public ticketing, multi-track check-in, native mobile wallet passes, and day-two self-hosting ops tools:

- [x] **Self-Hosting Ops CLI, Bare-Metal `systemd` & Dashboard Tabs** ([#66](https://github.com/l-howmun/ticketrs/pull/66)): `doctor` health checks, `db:backup` hot SQLite snapshots, `deploy/setup.sh`, bare-metal `deploy/systemd/` templates, 4-tab event console, and public discovery filters.
- [x] **Per-Organizer Brand Themes & Accent Palettes** ([#67](https://github.com/l-howmun/ticketrs/pull/67)): Organizer-scoped `#RRGGBB` accent colors applied on `/o/{handle}` and each organizer's event, checkout, and ticket pass pages (reusing `TICKET_BRAND_COLOR` validation and WCAG AA contrast selection).
- [x] **Multi-Language Public Box Office** ([#68](https://github.com/l-howmun/ticketrs/pull/68)): Localized public event, checkout, QR pass, and email/reminder copy built on Laravel Rust's `lang/` JSON translation files (`APP_LOCALE` / `APP_FALLBACK_LOCALE`), starting with English (`en`) and Bahasa Melayu (`ms`) plus drop-in community locales.
- [x] **Multi-Session / Track Check-In** ([#69](https://github.com/l-howmun/ticketrs/pull/69)): Optional per-event sessions or tracks with tier admission rules, independent atomic check-in counts, audited undo, offline PWA scanner sync, and conditional attendee CSV columns.
- [x] **Apple & Google Wallet Passes** ([#70](https://github.com/l-howmun/ticketrs/pull/70)): Optional native Apple Wallet (`.pkpass`) and Google Wallet Save JWT pass downloads alongside signed web QR passes for instant lock-screen access at the door.

---

## Shipped — `v1.7` (Custom Domains, Regional Billing, Bulk Tickets & Locales)

Custom organizer domains, HitPay regional checkout, pure-Rust PDF tax invoices, sponsor/group bulk ticket batches, and four community translation packs:

- [x] **Community Translation Packs** ([#76](https://github.com/l-howmun/ticketrs/pull/76)): Bahasa Indonesia (`id`), Simplified Chinese (`zh`), Thai (`th`), and Vietnamese (`vi`) translation packs alongside English (`en`) and Bahasa Melayu (`ms`) with automated key and `:placeholder` parity checks.
- [x] **Custom Organizer Domains** ([#77](https://github.com/l-howmun/ticketrs/pull/77)): Host-header routing mapping organizer custom domains to `/o/{handle}` storefronts while preserving signed pass URLs and enforcing strict tenant isolation across public, invoice, and claim endpoints.
- [x] **HitPay Regional Checkout & PDF Tax Invoices** ([#78](https://github.com/l-howmun/ticketrs/pull/78)): Native HitPay hosted checkout and verified HMAC webhooks alongside Stripe, ToyyibPay, Billplz, and manual QR, plus organizer billing issuer profiles and pure-Rust downloadable PDF receipts / tax invoices.
- [x] **Sponsor & Group Bulk Ticket Purchases** ([#79](https://github.com/l-howmun/ticketrs/pull/79)): Company/sponsor invoicing batches, printable invoice views with organizer billing details, attendee CSV bulk import, and self-service `/claim/{token}` claim links issuing signed QR passes with `.ics` invites.

---

## Shipped — `v1.8` (Team Access, 2FA, Tax Rates, Unicode PDFs & Embeds)

Multi-user event teams, organizer account security, configurable tax invoicing, localized Unicode PDFs, modular scanner localization, and embeddable ticket widgets:

- [x] **Unicode & Localized PDF Invoices + Bulk PDF Downloads** ([#85](https://github.com/l-howmun/ticketrs/pull/85)): Pure-Rust `skrifa`/`subsetter` font subsetting with `/ToUnicode` CMaps, `TICKET_PDF_FONT_PATH`, localization across all 5 non-English locales, and `GET /bulk-invoices/{code}/invoice.pdf`.
- [x] **Cached Custom Domains & Faster CI** ([#82](https://github.com/l-howmun/ticketrs/pull/82), [#83](https://github.com/l-howmun/ticketrs/pull/83), [#86](https://github.com/l-howmun/ticketrs/pull/86), [#87](https://github.com/l-howmun/ticketrs/pull/87)): Memoized custom-domain resolution with TTL invalidation, shared `EventForm`, Vitest frontend unit tests, consolidated integration tests with `mold` + SQLite WAL matrix, and parallel `Rust Lint` CI.
- [x] **Organizer Two-Factor Authentication & Email Verification** ([#88](https://github.com/l-howmun/ticketrs/pull/88)): TOTP 2FA with encrypted secrets, recovery codes, password-confirmation gating, OAuth 2FA challenges, and `MustVerifyEmail` verification links.
- [x] **Event Co-Organizers & Role-Based Permissions** ([#89](https://github.com/l-howmun/ticketrs/pull/89)): Per-event `manager` and `checkin` team memberships enforced via async `EventPolicy` checks with masked finance views for door staff.
- [x] **Localized & Modular Door Scanner** ([#90](https://github.com/l-howmun/ticketrs/pull/90)): Split `Events/Scanner.tsx` into 4 focused components under `resources/js/components/scanner/` with a cookie-backed locale switcher and full parity across all 5 non-English locales.
- [x] **Configurable Event Tax Rates** ([#91](https://github.com/l-howmun/ticketrs/pull/91)): Per-event tax-exclusive and tax-inclusive SST/VAT/GST rates across checkout, promo previews, Stripe Checkout, bulk batches, PDF invoices, cloning, and `orders.csv`.
- [x] **Embeddable Ticket Widget** ([#92](https://github.com/l-howmun/ticketrs/pull/92)): Chrome-free `/embed/events/{event}` widget with scoped iframe security headers, custom-domain isolation, `noindex` metadata, and a copyable snippet card in `/dashboard/events/{event}`.

---

## Exploring (Post-`v1.8`)

All planned `v1.8` items have shipped. Share proposals for future milestones in GitHub Issues or Discussions while keeping our non-goals below in mind.

---

## Non-Goals

To keep TicketRS fast, maintainable, and easy to self-host, we are intentionally **not** building:

- **A consumer social network or Meetup-style discovery marketplace** (social graphs, messaging, reviews, or algorithmic feeds).
- **Platform escrow or split-payout money transmission** (organizers connect their own payment accounts directly via BYO payments).
- **Heavy enterprise ERP / complex reserved stadium seat-map builders** that bloat the single-binary footprint.

---

Have a feature request or want to help build something on this list? Open an issue or join the discussion on GitHub.
