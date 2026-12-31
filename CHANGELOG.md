# Changelog

All notable changes to **TicketRS** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.8.0] - 2026-12-30

### Added
- **Embeddable Ticket Widget ([#92](https://github.com/l-howmun/ticketrs/pull/92)):** Chrome-free `GET /embed/events/{event}` widget for published events with live tier pricing, organizer brand accents, custom-domain isolation, `noindex` metadata, and a copyable iframe snippet card inside the **Checkout & Perks** tab of `/dashboard/events/{event}`. Scoped iframe headers omit `X-Frame-Options` and `frame-ancestors` strictly on `/embed/*` while keeping `SAMEORIGIN` and `frame-ancestors 'self'` everywhere else.
- **Configurable Event Tax Rates ([#91](https://github.com/l-howmun/ticketrs/pull/91)):** Per-event tax/SST/VAT/GST settings (`tax_label`, `tax_rate_bps`, `tax_inclusive`) supporting both tax-exclusive and tax-inclusive pricing across reservations, bulk batches, promo previews, Stripe Checkout exact totals, duplication/series cloning, order & bulk PDF invoices, and conditional `orders.csv` `tax_sen` exports.
- **Event Co-Organizers & Role-Based Permissions ([#89](https://github.com/l-howmun/ticketrs/pull/89)):** Event team memberships (`event_members`) with `manager` and `checkin` roles enforced via async `EventPolicy` checks (`manage_team`, `delete`, `manage`, `manage_finance`, `scan`), team management UI on `/dashboard/events/{event}`, and finance/settings masking for check-in staff.
- **Organizer Two-Factor Authentication & Email Verification ([#88](https://github.com/l-howmun/ticketrs/pull/88)):** TOTP 2FA with encrypted secrets, single-use recovery codes, password-confirmation gating, OAuth 2FA challenges, `MustVerifyEmail` verification links with resend throttling, and a **Security & Verification** card on `/dashboard/account`.
- **Unicode & Localized PDF Invoices + Bulk PDF Downloads ([#85](https://github.com/l-howmun/ticketrs/pull/85)):** Pure-Rust Type0/CIDFontType2 (`/Identity-H`) subsetting and `/ToUnicode` CMap generation via `skrifa`, `subsetter`, and `miniz_oxide` (with `TICKET_PDF_FONT_PATH` and `fonts-dejavu-core` in Docker), full localization across all 5 non-English locales, and `GET /bulk-invoices/{bulk_batch:code}/invoice.pdf`.
- **Frontend Unit Tests ([#87](https://github.com/l-howmun/ticketrs/pull/87)):** Added Vitest unit test suites via `vp test run` (`npm run test:frontend`) covering currency/tax helpers, i18n formatting, and offline scanner queuing.

### Changed
- **Modularized & Localized Door Scanner ([#90](https://github.com/l-howmun/ticketrs/pull/90)):** Split `Events/Scanner.tsx` into four cohesive components under `resources/js/components/scanner/`, added a compact cookie-backed locale switcher, and translated all scanner strings across `lang/{ms,id,zh,th,vi}.json` (459 keys each with full parity).
- **Shared `EventForm` Component ([#87](https://github.com/l-howmun/ticketrs/pull/87)):** Extracted shared event creation/editing form logic into `resources/js/components/EventForm.tsx`.
- **Faster CI & Release Workflow ([#82](https://github.com/l-howmun/ticketrs/pull/82), [#83](https://github.com/l-howmun/ticketrs/pull/83), [#87](https://github.com/l-howmun/ticketrs/pull/87)):** Consolidated integration tests into a single binary, added `mold` linking, `Swatinem/rust-cache@v2`, a parallel `Rust Lint` job (`shared-key`), a `Rust (SQLite WAL)` matrix job alongside PostgreSQL, and dropped the macOS prebuilt binary from `release.yml`.
- Updated `SECURITY.md` supported versions to `1.8.x`, marked `v1.8` shipped in `ROADMAP.md` and `README.md`, and bumped pinned `deploy/` image tag examples and `deploy/setup.sh` default tag to `v1.8.0`.

### Performance
- **Custom-Domain Lookup Cache ([#86](https://github.com/l-howmun/ticketrs/pull/86)):** Memoized and cached custom-domain owner resolution with 5-minute positive / 1-minute negative TTLs and invalidation across account, approval, and console updates.

### Security
- Replaced `ttf-parser` (flagged `RUSTSEC-2026-0192`) with `skrifa`/`subsetter`/`miniz_oxide`, and upgraded `vite-plus` and `nodemon` to clear npm advisories ([#85](https://github.com/l-howmun/ticketrs/pull/85)).
- Removed global `laravel::http::middleware::SecurityHeaders` so `web_security_headers` owns `X-Content-Type-Options: nosniff`, `X-Frame-Options`, and `CSP` consistently across all routes, allowing framing strictly on `/embed/*` ([#92](https://github.com/l-howmun/ticketrs/pull/92)).

## [1.7.1] - 2026-12-29

### Changed
- Upgraded framework dependency from `laravel-rust 0.5.0` to **`laravel-rust 0.7.0`** (bringing built-in 5/min IPv6 `/64` login throttling with JSON `429` responses, updated English pluralization/inflection rules, `ASSET_URL` CDN asset support, `SQS_REGION` override support, a 15-minute `workflow:recover` grace window, and PostgreSQL `inet` defaults for new `ip_address` columns).
- Synced upstream Laravel Rust `.agents/skills/` to `v0.7.0` (including the new `ai-sdk` skill) and documented `ai-sdk` in `AGENTS.md`.
- Bumped pinned `deploy/` image tag examples and `deploy/setup.sh` default tag to `v1.7.1`.

### Security
- Removed the redundant manual 10/min `(email, ip_network)` login pair rate-limit bucket in `src/http/handlers/auth.rs` so logins use Laravel's native 5/min IPv6 `/64` throttling while retaining cross-account per-IP (25/min) and distributed per-email (15/min) brute-force limits.

## [1.7.0] - 2026-12-27

### Added
- **Sponsor & Group Bulk Ticket Purchases ([#79](https://github.com/l-howmun/ticketrs/pull/79)):** New company/sponsor bulk ticket batches (`bulk_batches` table and `BulkBatchesPanel` on `/dashboard/events/{event}`) with invoice tracking, organizer payment/void actions, printable `/bulk-invoices/{code}` invoice pages (displaying organizer billing entity, tax ID, and address when configured), attendee CSV bulk import, and public `/claim/{token}` self-service claim links sending `BulkTicketClaimedMail` with signed QR passes and `.ics` invites.
- **HitPay Regional Checkout & Downloadable PDF Tax Invoices ([#78](https://github.com/l-howmun/ticketrs/pull/78)):** Native HitPay hosted checkout redirects and verified HMAC webhook callbacks (`POST /api/webhooks/hitpay`) with encrypted per-organizer credentials and global `.env` fallbacks, organizer billing issuer profile fields in `/dashboard/account` (`billing_entity_name`, `billing_tax_id`, `billing_address`, `invoice_prefix`), and a pure-Rust PDF 1.4 generator serving downloadable PDF receipts / tax invoices on paid orders (`order_invoices::show`) and linked from `OrderConfirmation` emails.
- **Custom Organizer Domains ([#77](https://github.com/l-howmun/ticketrs/pull/77)):** Optional `organizer_custom_domain` host-header routing mapping verified custom hostnames directly to `/o/{handle}` organizer storefronts while keeping signed URLs intact, enforcing strict tenant isolation across event, order, checkout, pass, waitlist, calendar, invoice, and bulk-claim endpoints, and updating production trusted-host checks.
- **Community Translation Packs ([#76](https://github.com/l-howmun/ticketrs/pull/76)):** Added Bahasa Indonesia (`lang/id.json`), Simplified Chinese (`lang/zh.json`), Thai (`lang/th.json`), and Vietnamese (`lang/vi.json`) translation packs alongside `en` and `ms` (348 localized keys each), backed by automated key and `:placeholder` parity tests in `tests/localization.rs`.

### Changed
- Enforced custom-domain tenant scoping on paid order PDF invoices (`order_invoices::show`), bulk batch invoices (`bulk_batch_invoices::show`), and bulk claim pages/submissions (`bulk_claims::{show,store}`).
- Populated `BulkBatches/Invoice` issuer details from organizer billing profile fields (`billing_entity_name` falling back to `event.organizer_name`, optional `billing_tax_id`, and `billing_address`).
- Extended all 5 translation packs (`ms`, `id`, `zh`, `th`, `vi`) with full parity for HitPay checkout, PDF receipt, and sponsor bulk-claim copy (348 keys each).
- Updated `SECURITY.md` supported version table to `1.7.x`, marked `v1.7` shipped in `ROADMAP.md` and `README.md`, and bumped pinned `deploy/` image tag examples and `deploy/setup.sh` default tag to `v1.7.0`.

### Fixed
- Widened the Stripe webhook timestamp boundary test margin in `tests/stripe_checkout.rs` from `301s` to `305s` to eliminate a 1-second wall-clock flake in CI ([#77](https://github.com/l-howmun/ticketrs/pull/77)).
- Read HitPay configuration lazily inside `orders::show` to keep handler extractors within `clippy::too_many_arguments` limits.

## [1.6.0] - 2026-12-26

### Added
- **Apple & Google Wallet Passes ([#70](https://github.com/l-howmun/ticketrs/pull/70)):** Optional native Apple Wallet (`.pkpass` archives with pure-Rust + `aws-lc-rs` DER PKCS#7/CMS detached signatures and branded PNG icons) and Google Wallet (RS256 Save JWT) pass downloads alongside signed web QR passes, hidden when unconfigured or on transferred-away tickets, with credential diagnostics in `doctor`.
- **Multi-Session / Track Check-In ([#69](https://github.com/l-howmun/ticketrs/pull/69)):** Optional per-event sessions and tracks with tier-scoped admission rules (`wrong_tier` rejection), atomic per-session check-ins and audited undo, offline PWA scanner manifest/sync support, event duplication/series cloning, and conditional `session:<name>` columns in attendee CSV exports.
- **Multi-Language Public Box Office ([#68](https://github.com/l-howmun/ticketrs/pull/68)):** Localized public event, checkout, pass, recovery, and email/reminder copy built on Laravel Rust's `lang/` JSON translation files (`en` and Bahasa Melayu `ms`, plus drop-in community `lang/<locale>.json` locales) with `Accept-Language` negotiation and encrypted-cookie `POST /locale` switching.
- **Per-Organizer Brand Themes & Accent Palettes ([#67](https://github.com/l-howmun/ticketrs/pull/67)):** Organizer-scoped `#RRGGBB` accent colors in `/dashboard/account` applied across `/o/{handle}`, event, checkout, and ticket pass views with WCAG AA ink contrast selection.
- **Self-Hosting Ops CLI & Bare-Metal Deployment ([#66](https://github.com/l-howmun/ticketrs/pull/66)):** Added `doctor` (`--strict` / `--json`) deployment health checks, `db:backup` zero-downtime SQLite hot backups (`VACUUM INTO`), interactive `deploy/setup.sh` `.env` generator, and `deploy/systemd/` bare-metal Linux unit + Caddy templates.

### Changed
- Reorganized `/dashboard/events/{event}` into an accessible 4-tab console (`Operations`, `Checkout & Perks`, `Audience & Series`, `Analytics & Webhooks`) with `?tab=` URL sync, added a public event discovery filter bar (search, city, pricing) on `/`, and batched N+1 queries across dashboard and portfolio analytics ([#66](https://github.com/l-howmun/ticketrs/pull/66)).
- Updated `SECURITY.md` supported version table to `1.6.x`, marked `v1.6` shipped in `ROADMAP.md` and `README.md`, bundled `deploy/setup.sh` and `deploy/systemd/` inside prebuilt release archives, and bumped pinned `deploy/` image tag examples and `deploy/setup.sh` default tag to `v1.6.0`.

### Fixed
- Enforced hub moderation and draft-status preservation in `event_duplications::store`, fixed provider-aware `links.webhookUrl` mapping on `/dashboard/events/{event}`, hardened unlimited-to-finite add-on capacity checks inside a transaction, and derived reservation hold toast duration from `TICKET_HOLD_SECONDS` ([#66](https://github.com/l-howmun/ticketrs/pull/66)).

## [1.5.0] - 2026-12-26

### Added
- **Organizer Profile Pages & Hub Moderation ([#59](https://github.com/l-howmun/ticketrs/pull/59)):** Public organizer profile pages at `/o/{handle}` and optional admin approval gating (`TICKET_REQUIRE_ORGANIZER_APPROVAL`) for multi-organizer community hubs while keeping BYO direct payments.
- **Native ToyyibPay & Billplz Hosted Checkout ([#60](https://github.com/l-howmun/ticketrs/pull/60)):** End-to-end ToyyibPay and Billplz hosted checkout redirects and verified server callbacks with encrypted per-organizer credentials and optional global `.env` fallbacks.
- **Recurring Event Series ([#61](https://github.com/l-howmun/ticketrs/pull/61)):** Series schedule generator for recurring events with cloned configuration and public series date listings on event pages.
- **Ticket Add-Ons & Merchandise ([#62](https://github.com/l-howmun/ticketrs/pull/62)):** Optional event add-ons (merchandise, meals, parking passes) with atomic stock tracking, promo/checkout pricing integration, restoration on cancellation/void, cloning across duplicated and series events, and conditional attendee CSV reporting.
- **Check-In & Revenue Analytics Exports ([#63](https://github.com/l-howmun/ticketrs/pull/63)):** Event and dashboard check-in/revenue analytics panel with formula-safe CSV exports and shared CSV helpers.

### Changed
- Consolidated GitHub Actions (`docker/metadata-action` `v6`, `actions/upload-artifact` `v7`, `actions/attest-build-provenance` `v4`), Cargo (`tokio` `1.55.0`), and frontend (`@inertiajs/vite` `3.12.0`, `@tailwindcss/vite` `4.3.5`, `lucide-react` `1.95.0`, `typescript` `7.1.2`, `concurrently` `10.1.0`) updates, superseding Dependabot PRs `#49`–`#57` ([#64](https://github.com/l-howmun/ticketrs/pull/64)).
- Updated `SECURITY.md` supported version table to `1.5.x`, tallied `ROADMAP.md` and `README.md`, and bumped pinned `deploy/` image tag examples to `v1.5.0`.

## [1.4.0] - 2026-12-25

### Added
- **Offline-Resilient Door Scanner PWA & Audited Undo Check-In ([#43](https://github.com/l-howmun/ticketrs/pull/43)):** Service worker/PWA manifest support, signed local pass manifest caching, queued offline check-in batch sync, and audited undo check-in from both scanner and dashboard.
- **Per-Ticket Attendee Names & Self-Service Transfers ([#44](https://github.com/l-howmun/ticketrs/pull/44)):** Per-ticket attendee editing on paid orders, self-service ticket transfers with HMAC QR rotation (invalidating prior passes), transfer history audits, and recovery/broadcast routing to transferred holders.
- **Tier Sales Windows, Secret Access Tiers & Shared Event Capacity ([#45](https://github.com/l-howmun/ticketrs/pull/45)):** Scheduled per-tier `sales_start_at` / `sales_end_at` windows (shifted on event duplication), hidden invite-only access-code tiers, and event-level shared capacity caps across tiers, comps, reclaims, and waitlists.
- **Automated 24h Pre-Event Reminders & Organizer Webhooks ([#46](https://github.com/l-howmun/ticketrs/pull/46)):** Scheduled `tickets:send-reminders` job grouping paid passes per attendee email with `.ics` calendar invites and atomic deduplication, plus SSRF-hardened, HMAC-SHA256 signed outbound organizer webhooks (`order.paid`, `order.voided`, `ticket.checked_in`, `ticket.transferred`, `webhook.test`) with one-time secret display and manual redelivery.

### Changed
- Consolidated frontend dependency updates (`@inertiajs/react` `3.12.0`, `vite-plus` `1.10.0` with aligned `@voidzero-dev/vite-plus-core@8.4.2000`, `laravel-vite-plugin` `3.2.1`, `@vitejs/plugin-react` `6.3.1`, `react` / `react-dom` `19.3.1`, `@types/react` `19.3.4`), superseding Dependabot PRs `#17`–`#21` ([#47](https://github.com/l-howmun/ticketrs/pull/47)).

## [1.3.2] - 2026-12-23

### Changed
- Upgraded framework dependency from `laravel-rust 0.4.0` to **`laravel-rust 0.5.0`** (bringing automatic single retry and 1-second idle liveness pings on lost database connections, built-in IPv6 `/64` guest/login rate limiting, `APP_LOCALE` / `APP_FALLBACK_LOCALE` localization config support, and boxed scoped futures preventing debug-build stack overflows).
- Added `APP_LOCALE` and `APP_FALLBACK_LOCALE` defaults to `.env.example`, synced upstream Laravel Rust `.agents/skills/`, and updated pinned `deploy/` image tag examples to `v1.3.2`.

### Security
- Updated custom login throttling (`POST /login`) and reservation network anti-scalping caps (`POST /events/{event}/orders`, `POST /api/events/{event}/reserve`) to key on `request.ip_network()` so rotating IPv6 addresses within a `/64` subnet share a single rate-limit/hold bucket.
- Updated frontend lockfile dependencies (`es-toolkit`, `semver`) to patch `GHSA-mc5p-3gj7-h877` (high) and `GHSA-rfgr-cjwv-66j6` (moderate).

## [1.3.1] - 2026-12-22

### Added
- **Render Free-Tier Demo, Auto-Seed & PaaS Env Normalization ([#39](https://github.com/l-howmun/ticketrs/pull/39)):**
  - Added Render Free Web Service guide (`deploy/render/README.md`) and root Blueprint (`render.yaml`) targeting `ghcr.io/l-howmun/ticketrs:latest`.
  - Added `TICKET_AUTO_SEED` (default `false` in `Dockerfile`, `true` in `deploy/demo/` and `render.yaml`) to run idempotent `db:seed` automatically on `serve` startup outside `production`.
  - Updated `docker-entrypoint.sh` to fall back `PORT` → `SERVER_PORT`, `RENDER_EXTERNAL_URL` → `APP_URL`, and normalize Render-generated base64 `APP_KEY` values to Laravel's `base64:` prefix.
  - Added a print-hidden **Live Sandbox Demo** top banner in `AppLayout.tsx` and a 1-click **Fill Demo Login** button on `/login` when `TICKET_ENABLE_SANDBOX_PAYMENTS=true`.

### Changed
- Updated seeded demo events so *Penang Specialty Coffee & Matcha Cupping* uses `sandbox` checkout out of the box (covering `free`, `manual_qr`, and `sandbox` flows on boot), enabled `TICKET_AUTO_SEED=true` in `deploy/demo/`, and updated pinned `deploy/` image tag examples to `v1.3.1`.

### Fixed
- Serialized the SQLite WAL `Security Regression Suite` CI job (`-- --test-threads=1`) in `.github/workflows/security.yml` to prevent intermittent `SQLITE_BUSY` boot flakes during parallel `refresh_database` slot reuse.

## [1.3.0] - 2026-12-22

### Added
- **Accessible Shared UI Primitives (`resources/js/components/ui/`):**
  - Added `PasswordInput` with an accessible show/hide toggle (`aria-pressed` + screen-reader warning).
  - Added `FileInput` with consistent `FieldContext` labeling, error linkage, and `focus-visible` styling.
  - Added `CopyButton` with `navigator.clipboard` + legacy `execCommand` fallback, visible success/failure feedback, and an external polite live region safe for repeat VoiceOver announcements.
  - Added native `<dialog>`-based `ConfirmDialog` with modal top-layer rendering, `closedby="any"` (plus Safari light-dismiss fallback), `overscroll-behavior: contain`, safe-action `autoFocus`, and reduced-motion-safe entry animations.
- **Skip Link, Active Navigation & Keyboard Support:**
  - Added a keyboard skip link targeting `<main id="main-content" tabIndex={-1}>`, `aria-label="Primary"` on the header `<nav>`, `aria-current="page"` with non-color active styling, and `sr-only sm:not-sr-only` labels on icon-paired header actions.
  - Upgraded the Door Scanner mode switcher to a keyboard-navigable WAI-ARIA `tablist` (`ArrowLeft`/`ArrowRight`/`Home`/`End`), added `aria-pressed` states on event tier/mode/visibility toggle buttons, and added `<search>` landmarks on dashboard and scanner search forms.
  - Upgraded the Waitlist table with a keyboard-scrollable labeled region, `<caption>`, `scope="col"`, and `scope="row"` headers.

### Changed
- **Automatic Field Accessibility & Autofill Hygiene:**
  - Refactored `Field` to link `<label htmlFor>`, hints, errors (with icon + text), and explicit `aria-invalid` states via React context and `useId()`.
  - Added appropriate `name`, `autoComplete`, `inputMode`, `spellCheck={false}`, `enterKeyHint`, and `minLength={12}` attributes across auth, account, checkout, waitlist, recovery, and scanner forms; explicitly marked external API key / webhook secret inputs in `/dashboard` with `autoComplete="off"`.
- **Modern CSS, Typography & Browser UI Theming:**
  - Added `accent-color`, dark-mode `scrollbar-color` (with `@supports not` WebKit fallback), `@media (prefers-contrast: more)` and `@media (forced-colors: active)` overrides, `:user-invalid` post-interaction feedback, `:autofill` dark styling with inset ring indicator, `text-wrap: balance`/`pretty`, and `resize: vertical` on textareas.
  - Replaced `div` capacity bars on `/` with semantic `<progress>` elements and switched custom brand color mixing in `applyBrandColor` to `color-mix(in oklab, ...)` with exact WCAG `0.179` relative luminance ink contrast threshold (plus SSR `document` guard).
  - Replaced raw `hover:bg-zinc-800` and `ring-zinc-200` utilities with semantic tokens and ensured `>= 24px` minimum icon button target size.
- **Performance & Resource Management:**
  - Added explicit `width`/`height` dimensions, `decoding="async"`, and LCP `fetchPriority="high"` (without `loading="lazy"`) on above-the-fold event cover images, plus `content-visibility: auto` (`.below-fold-section`) for off-screen sections.
  - Wrapped event card image hover zoom in `motion-safe:`.
  - Paused Door Scanner frame polling when the tab is hidden (`visibilitychange`), switched to non-overlapping recursive `setTimeout`, and reused a single `AudioContext` (closed on unmount).
  - Fixed pending-order hold countdown timer drift using a wall-clock deadline synchronized on `visibilitychange`.
  - Required confirmation via `ConfirmDialog` before cancelling pending orders and releasing seats.

### Security
- Added global `web_security_headers` middleware emitting `Referrer-Policy: strict-origin-when-cross-origin`, `Cross-Origin-Opener-Policy: same-origin-allow-popups`, `Permissions-Policy: camera=(self), geolocation=(), microphone=()`, and `Content-Security-Policy: frame-ancestors 'self'; object-src 'none'; base-uri 'none'`.
- Added `<meta name="referrer" content="strict-origin-when-cross-origin">`, `crossorigin` preconnect, and `referrerpolicy="no-referrer"` on the external Bunny Fonts stylesheet in `resources/views/app.html`.
- Added `Clear-Site-Data: "cookies", "storage", "cache"` on `POST /logout` to ensure complete browser-side session termination.
- Updated `SECURITY.md` supported version table and pinned `deploy/` image tag examples to `v1.3.0`.

## [1.2.0] - 2026-12-20

### Added
- **SMTP, Amazon SES & S3/R2 Storage Support:**
  - Added native `SmtpTransport` (`lettre` with `tokio1-rustls` + `aws-lc-rs`) supporting `MAIL_MAILER=smtp` with `STARTTLS`, implicit `TLS`/`SMTPS`, plain local SMTP, auth credentials, timeout, and `MAIL_EHLO_DOMAIN` — preserving full `To`/`Cc`/`Bcc` envelope delivery and `.ics` attachments.
  - Enabled `laravel-rust`'s `ses` and `s3` Cargo features in default builds for Amazon SES email and S3/Cloudflare R2/MinIO shared media storage in multi-replica deployments.
- **Stripe Session Expiry & Refund Alert Tracking:**
  - Added `needs_refund_at` and `needs_refund_ref` columns on `orders` to persist late payments on expired/voided orders instead of silently dropping them, surfaced in both `/dashboard` and `/dashboard/events/{event}` with a one-click **Mark Refunded** resolution (`POST /dashboard/orders/{order}/refund-resolved`).
  - Bounded Stripe Checkout `expires_at` to `[1800, 86400]`s and acknowledged `NeedsRefund` webhooks with HTTP `200` to stop multi-day Stripe retry storms.
  - Added a reminder when voiding paid Stripe orders to issue the monetary refund in Stripe Dashboard.
- **Unlimited Door Scanner Lookup & Dashboard Pagination:**
  - Added signed `POST /api/events/{event}/attendees/lookup` so door volunteers can search attendees beyond the initial 200-ticket slice without invalidating signed scanner URLs.
  - Added server-side pagination and search (`orders_q`, `attendees_q`) for orders and attendees on `/dashboard/events/{event}` while keeping pending and refund-needed orders unpaginated.
  - Grouped `/dashboard` collected revenue by currency (`summary.revenueByCurrency`).
- **Organizer Account Settings & Admin CLI Tools:**
  - Added `/dashboard/account` for updating organizer profile (`name`, `email`) and password (verifying current password and resetting email verification on email change).
  - Added `users:create` and `users:reset-password` console commands for single-club deployments where `TICKET_ALLOW_REGISTRATION=false`.
- **White-Labeling & Internationalization:**
  - Added `TICKET_DEFAULT_CITY`, runtime hex-validated `TICKET_BRAND_COLOR`, and `TICKET_SHOW_POWERED_BY` `.env` settings.
  - Expanded supported currencies to 26 (including zero-decimal `JPY`, `KRW`, `VND`), changed price inputs from `step="0.50"` to `0.01` (`1` for zero-decimal), and expanded timezone selection via `Intl.supportedValuesOf('timeZone')`.
  - Updated `TicketRecovery` emails to use `APP_NAME` instead of hardcoding `TicketRS`.
- **Community & Repo Hygiene:**
  - Added `CONTRIBUTING.md`, GitHub bug/feature issue templates (`.github/ISSUE_TEMPLATE/`), and documented Linux prebuilt binary `glibc >= 2.39` requirements.

### Changed
- Excluded voided/unpaid tickets from default `attendees.csv` exports (added `order_status` column and `?include_voided=true` opt-in) and from paid attendance counters on `/`, `/events/{event}`, `/dashboard`, and the door scanner.
- Separated upcoming and past published events on the homepage (`/`).
- Cleaned up attendee-facing copy to remove framework/developer jargon from headers, hero, footer, and checkout pages.
- Relabeled `toyyibpay` and `billplz` as custom webhook integrations with clarifying buyer/organizer notes.
- Updated root `docker-compose.yml` to pull `ghcr.io/l-howmun/ticketrs:latest` by default and load `env_file: - .env` across all services.
- Removed unused starter leftovers (`src/console/inspire.rs` and `example_middleware`).

### Fixed
- Fixed `deploy/demo/` out-of-the-box startup by removing invalid placeholder secrets and loading `.env` consistently in `deploy/demo/docker-compose.yml` and docs.
- Updated `SECURITY.md` supported version table and pinned `deploy/` image tag examples to `v1.2.0`.

## [1.1.0] - 2026-12-19

### Added
- **Organizer Order Voiding, Comp Tickets, Manual QR Receipts & Password Reset ([#27](https://github.com/l-howmun/ticketrs/issues/27), [#31](https://github.com/l-howmun/ticketrs/pull/31)):**
  - Atomic voiding of paid orders with capped inventory restoration and fail-closed door scanner rejection (QR + Name Lookup).
  - Complimentary ticket issuance from `/dashboard` with signed `TK1.*` passes and confirmation email + `.ics` calendar attachment.
  - Private magic-byte-validated manual QR receipt uploads (`GET /orders/{order}/receipt-image` with `X-Content-Type-Options: nosniff` + `Cache-Control: private, no-store`).
  - Rate-limited, anti-enumeration organizer password resets via `laravel::auth::Passwords<User>`.
- **Promo & Early-Bird Discount Codes ([#28](https://github.com/l-howmun/ticketrs/issues/28), [#35](https://github.com/l-howmun/ticketrs/pull/35)):**
  - Per-event `percentage`, `fixed`, and 100% `comp` promo codes with optional tier scoping, expiry timestamps, and atomic `max_redemptions` accounting with double-decrement-safe release on expiry, cancellation, and voiding.
  - Throttled live checkout preview (`POST /events/{event}/promo-codes/preview`), free-tier guard, anti-scalping caps on uncapped comps, instant `promo_comp` issuance at zero total, and exact discounted Stripe Checkout + webhook verification.
- **Custom Attendee Registration Questions & CSV Export ([#29](https://github.com/l-howmun/ticketrs/issues/29), [#33](https://github.com/l-howmun/ticketrs/pull/33)):**
  - Configurable per-event `text`, `select`, and `checkbox` questions (max 15, required toggle, sort order, copied on event duplication), atomic `order_answers` snapshot persistence (`ON DELETE SET NULL`), dashboard display, and formula-injection-neutralized `attendees.csv` columns.
- **Sold-Out Waitlist & Queued Attendee Broadcasts ([#30](https://github.com/l-howmun/ticketrs/issues/30), [#34](https://github.com/l-howmun/ticketrs/pull/34)):**
  - Throttled, deduplicated public waitlist signup on sold-out events, queued `NotifyWaitlistJob` with manual trigger and automatic seat-reopen hooks on order voiding and capacity increases.
  - Queued `SendEventBroadcastJob` emailing unique `paid` buyers only with CR/LF-stripped subjects, auto-escaped HTML templates, and broadcast audit history.

### Changed
- Removed unused `Welcome` scaffold files, passed `--no-worker` to `npm run dev`'s `dev:server` script to avoid duplicate local workers, upgraded release workflow actions to Node 24 versions, and sped up PR security checks with prebuilt `cargo-audit`/`cargo-deny` and dual PostgreSQL 18 + SQLite WAL CI coverage ([#32](https://github.com/l-howmun/ticketrs/pull/32)).

## [1.0.0] - 2026-12-19

### Added
- **Single-Container Default & Embedded Background Worker ([#13](https://github.com/l-howmun/ticketrs/issues/13)):**
  - Overridden `serve` command supervising `queue:work` and `schedule:work` via `TICKET_EMBEDDED_WORKER` / `TICKET_EMBEDDED_SCHEDULER` (default `true`, opt-out via `--no-worker` / `false`), with bounded exponential crash backoff and graceful `SIGTERM` shutdown.
  - Added `docker-entrypoint.sh` (`exec` PID 1 + `TICKET_AUTO_MIGRATE`), pinned `rust:1.100-trixie` / `debian:trixie-slim` `Dockerfile` with `/up` `HEALTHCHECK`, and simplified `docker-compose.yml` to a single-container default (with optional `separate-worker` profile).
- **Multi-Arch GHCR Container Images & Precompiled Release Binaries ([#12](https://github.com/l-howmun/ticketrs/issues/12)):**
  - Added `.github/workflows/release.yml` building native `linux/amd64` + `linux/arm64` OCI images to `ghcr.io/l-howmun/ticketrs` with Sigstore build provenance attestations.
  - Added self-contained `tar.gz` release archives (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `aarch64-apple-darwin`) bundling built frontend assets, views, `.env.example`, and `SHA256SUMS.txt`.
- **One-Click Deploy Templates ([#15](https://github.com/l-howmun/ticketrs/issues/15)):**
  - Added ready-to-deploy configs and guides under `deploy/` for Docker Compose + Caddy (with optional PostgreSQL 18 + separate worker/scheduler override), Fly.io, Coolify, and Railway.
- **Brand Identity, Screenshots, Sandbox Demo & README Refresh ([#14](https://github.com/l-howmun/ticketrs/issues/14)):**
  - Added TicketRS geometric SVG logo lockups, `favicon.svg`, white-label-aware `<BrandMark />`, and a `1280×640` dark-mode OpenGraph social preview card (`public/brand/social-preview.{svg,png}`).
  - Added live dark-mode UI screenshots (`docs/assets/`), a `deploy/demo/` live sandbox Compose setup, and a refreshed `README.md` with comparison table and 60-second quick start.

## [0.5.0] - 2026-12-18

### Added
- **Event Scheduling, Editing & Dynamic Ticket Tiers ([#8](https://github.com/l-howmun/ticketrs/issues/8)):**
  - Real `starts_at`, optional `ends_at`, and IANA `timezone` scheduling on create, edit, and 1-click duplication (+7 days).
  - Full event edit (`GET/PUT /dashboard/events/{event}`), Draft vs. Published visibility toggle, and guarded deletion (blocks deletion when orders exist).
  - Dynamic 1–10 ticket tiers with configurable `max_per_order` and atomic capacity guards preventing reductions below sold/held counts.
- **Event Cover Images, OpenGraph Previews & Manual Bank QR Uploads ([#9](https://github.com/l-howmun/ticketrs/issues/9)):**
  - Safe PNG/JPEG/WebP image uploads validated by magic bytes (blocks SVG/HTML polyglots) and served via `GET /media/{folder}/{filename}` with `X-Content-Type-Options: nosniff`.
  - Server-rendered HTML-escaped OpenGraph & Twitter Card meta tags (`og:title`, `og:description`, `og:image`, `twitter:card`) for WhatsApp, Telegram, Discord, and X link previews.
  - Organizer default and per-event Manual Bank QR code uploads (DuitNow QR, PayNow, PromptPay, Pix, UPI) rendered in a white quiet zone with a **Save QR Image** download button on pending `manual_qr` orders.
- **Confirmation Emails, `.ics` Calendar Invites & Ticket Recovery ([#10](https://github.com/l-howmun/ticketrs/issues/10)):**
  - `OrderPaid` domain event dispatching strictly-once confirmation emails with signed QR pass links and RFC 5545 `.ics` calendar attachments on Free RSVP, manual approval, and payment webhook settlement.
  - Signed/authorized `GET /orders/{order}/calendar.ics` download endpoint and **Add to Calendar (.ics)** button on paid orders.
  - Public, rate-limited, anti-enumeration **Find / Resend My Ticket** page (`/tickets/recover`).
- **Real Stripe Checkout & `Stripe-Signature` Webhooks ([#11](https://github.com/l-howmun/ticketrs/issues/11)):**
  - Encrypted per-organizer Stripe keys (`Encrypted<String>`) with optional global `.env` fallbacks (`STRIPE_SECRET_KEY`, `STRIPE_WEBHOOK_SECRET`).
  - Signed `POST /orders/{order}/stripe-checkout` hosted Stripe Checkout Session creation with external redirect (`inertia::location`).
  - Dedicated `POST /api/webhooks/stripe/checkout` endpoint with constant-time raw-body HMAC-SHA256 `Stripe-Signature` verification, `±300s` replay window, exact amount & currency validation, and idempotent settlement/expiration.
- **Design System & Public Roadmap:**
  - Token-driven Tailwind v4 micro design system (`DESIGN.md`) and shared UI primitives under `resources/js/components/ui/`.
  - Public milestone roadmap in `ROADMAP.md`.

### Security
- Hardened reservation anti-scalping caps (per-email and per-IP holds and free-claim limits), trusted proxy client-IP resolution, 32-char minimum organizer webhook secrets, raw-body signed webhooks, production signing-secret guards, and `laravel users:make-admin` bootstrap command ([#7](https://github.com/l-howmun/ticketrs/pull/7)).

## [0.1.0] - 2026-12-17

### Added
- **Core Ticketing Engine:** Single-binary **Laravel Rust** (`0.4`) backend with **Inertia.js v3**, **React 19**, **TypeScript**, and **Tailwind CSS v4**.
- **SQLite WAL & PostgreSQL Support:** Zero-config SQLite WAL mode default (`journal_mode=wal`, `synchronous=normal`, `busy_timeout=5000`) with compiled-in PostgreSQL support (`database-sqlite` + `database-postgres`).
- **Atomic Anti-Oversell Reservations:** Race-condition-free seat locking inside `db::transaction_with_attempts` (`WHERE id = ? AND remaining >= ?`).
- **Durable Hold Workflows (`HoldReservation`):** Laravel Rust `#[workflow]` holding pending seats for a configurable window (`TICKET_HOLD_SECONDS`, default 10 minutes) and automatically releasing expired inventory back to the tier pool.
- **Idempotent Payment Webhooks:** Deduplicated `POST /api/webhooks/{provider}` ledger (`UNIQUE(provider, idempotency_key)`) supporting ToyyibPay, Billplz, Stripe, Manual QR, and Sandbox rails.
- **Organizer Auth, Social Login & Policies:**
  - Email/password login and registration with login rate limiting.
  - Built-in **Google, GitHub, and Microsoft OAuth** via `laravel::auth::social` (auto-enabled when client credentials are set in `.env`) with verified-email account linking.
  - `EventPolicy` (`#[policy]`) enforcing organizer ownership across event management, approvals, duplication, CSV exports, and check-in scanning.
- **Self-Hostable Open-Source Configuration:** Typed `Ticketing` `.env` settings for `APP_NAME`, `TICKET_TAGLINE`, default currency (`MYR`, `USD`, `SGD`, `EUR`, `GBP`, `IDR`, etc.), locale/timezone, single-organization registration lock (`TICKET_ALLOW_REGISTRATION`), and production sandbox toggle (`TICKET_ENABLE_SANDBOX_PAYMENTS`).
- **Organizer Dashboard (`/dashboard`):**
  - First-class **Free / RSVP** vs. **Paid Event** creation flow.
  - Per-organizer default payment settings with AES-256 encrypted gateway secrets (`laravel::crypt::Encrypted<String>`).
  - One-click **Manual QR / Bank Transfer Approval**, **Duplicate Event (+7 days)**, and **CSV Attendee Export**.
- **Mobile-First Door QR Scanner & Signed Volunteer Links:**
  - Compact constant-time **HMAC-SHA256** signed QR tokens (`TK1.<code>.<event_id>.<tier_id>.<mac>`) preventing forged passes and screenshot double-entry (`WHERE checked_in_at IS NULL`).
  - Portrait-optimized rear-camera scanner (`jsQR` + `getUserMedia`) with haptic vibration, audio feedback, and an attendee **Name Lookup** fallback tab.
  - 24-hour cryptographically signed volunteer scanner URLs (`url::temporary_signed_route`) for passwordless door-crew check-in.
- **Deployment, Benchmarks & Tests:**
  - `k6` flash-sale concurrency stress test (`benchmarks/flash_sale.js`).
  - Multi-stage `Dockerfile` (ready for bare Docker and Fly.io Firecracker MicroVMs) and `docker-compose.yml`.
  - Automated `#[laravel::test]` suite covering HTTP flows, anti-oversell locks, idempotent webhooks, OAuth `social::fake()`, `EventPolicy` isolation, signed scanner URLs, and Durable Workflow time-travel tests.

### Changed
- Upgraded framework dependency from `laravel-rust 0.3` to **`laravel-rust 0.4`**.
