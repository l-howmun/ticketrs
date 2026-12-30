<div align="center">
  <a href="https://github.com/l-howmun/ticketrs">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="./public/brand/logo-dark.svg">
      <source media="(prefers-color-scheme: light)" srcset="./public/brand/logo-light.svg">
      <img alt="TicketRS" src="./public/brand/logo-dark.svg" height="52">
    </picture>
  </a>

  <h3>Self-Hostable Event Ticketing &amp; Mobile QR Check-In — Single Rust Binary</h3>

  <p>
    Run a private club box office or a multi-organizer community hub on a <strong>$5/month VPS</strong>.<br>
    Zero platform commission. Atomic Durable Workflow seat holds. Zero-login mobile door scanner.
  </p>

  <p>
    <a href="https://github.com/l-howmun/ticketrs/actions/workflows/ci.yml"><img src="https://github.com/l-howmun/ticketrs/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
    <a href="https://github.com/l-howmun/ticketrs/releases"><img src="https://img.shields.io/github/v/release/l-howmun/ticketrs?color=10b981&label=release" alt="Release"></a>
    <a href="https://github.com/l-howmun/ticketrs/pkgs/container/ticketrs"><img src="https://img.shields.io/badge/ghcr.io-l--howmun%2Fticketrs-10b981?logo=docker&logoColor=white" alt="GHCR Container"></a>
    <a href="./LICENSE.md"><img src="https://img.shields.io/badge/license-MIT-0ea5e9" alt="License: MIT"></a>
    <a href="https://laravel.com/rust"><img src="https://img.shields.io/badge/built%20with-Laravel%20Rust-10b981" alt="Built with Laravel Rust"></a>
  </p>
</div>

<p align="center">
  <img src="./public/brand/social-preview.png" alt="TicketRS — Self-Hostable Event Ticketing & Mobile QR Check-In" width="100%">
</p>

---

## Screenshots

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="./docs/assets/event-checkout.png" alt="Public Event Page and Atomic Seat Checkout">
      <p align="center"><sub><strong>Public Box Office &amp; Dynamic Tiers</strong> — Cover banner, multi-tier availability, 0% platform fee, and atomic seat lock checkout.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="./docs/assets/ticket-pass.png" alt="Digital Perforated QR Ticket Pass">
      <p align="center"><sub><strong>Digital QR Ticket Pass</strong> — Perforated dark-mode pass with HMAC-SHA256 signed <code>TK1.*</code> QR code, <code>.ics</code> calendar invite, and print layout.</sub></p>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="./docs/assets/door-scanner.png" alt="Mobile Door QR Scanner with Live Check-In Result" width="760">
      <p align="center"><sub><strong>Mobile Door QR Scanner</strong> — Portrait rear-camera scanner with zero-login 24-hour signed volunteer URL, instant emerald <code>ADMITTED</code> feedback, duplicate-scan guard, and Name Lookup fallback.</sub></p>
    </td>
  </tr>
</table>

---

## Why TicketRS?

Most ticketing platforms either take **3.5%–10% + per-ticket fees** on every community meetup or require a multi-container cluster (Python/PHP + Celery/Horizon + Redis + Postgres) just to sell 80 tickets. TicketRS compiles the backend, database migrations, and background Durable Workflow runner into **one self-contained Rust binary** that runs cleanly on SQLite WAL or PostgreSQL.

| Capability | **TicketRS** | **Eventbrite / Luma (SaaS)** | **Pretix / Hi.Events (Self-Hosted)** |
| :--- | :--- | :--- | :--- |
| **Deployment footprint** | **Single Rust binary / 1 Docker container** (embedded worker + SQLite WAL) | Managed SaaS (no self-hosting) | Multi-container stack (App + Worker + Redis + Postgres/MySQL) |
| **Zero-oversell seat holds** | Atomic SQL lock + **Durable Workflow** auto-expiry timer | Platform-managed | App-level locks + external worker/cron |
| **Platform fees** | **0%** — BYO Stripe Checkout, **ToyyibPay / Billplz / HitPay**, and local **DuitNow / PayNow / PromptPay** QR | ~3.7%–6.6% + fixed fee per ticket (or paid SaaS plan) | 0% (BYO gateway; manual local QR varies) |
| **Mobile door QR check-in** | Built-in web camera scanner + **zero-login 24h signed volunteer link** | Native mobile app + organizer login | Separate scanner app or organizer login |
| **Tech stack &amp; RAM** | **Laravel Rust** + Inertia v3 + SQLite WAL (**~25–40 MB RAM**) | Closed-source SaaS | Python/Django or PHP/Laravel + Redis (**~300–800+ MB RAM**) |

---

## Quick Start (60 Seconds)

### Option A — Single-Container Docker (Fastest)

Runs the web server, SQLite WAL migrations (`TICKET_AUTO_MIGRATE=true`), and background Durable Workflow hold expiry (`TICKET_EMBEDDED_WORKER=true`) inside **one container**:

```bash
docker run -d --name ticketrs \
  -p 8000:8000 \
  -v ticketrs_data:/app/storage/app \
  -e APP_ENV=production \
  -e APP_DEBUG=false \
  -e APP_URL=http://localhost:8000 \
  -e APP_KEY="base64:$(openssl rand -base64 32)" \
  -e TICKET_SIGNING_SECRET="$(openssl rand -hex 32)" \
  ghcr.io/l-howmun/ticketrs:latest
```

Open **`http://localhost:8000`**, register your organizer account, and promote yourself to admin:

```bash
docker exec ticketrs /app/ticketrs users:make-admin you@example.com
```

### Option B — Precompiled Release Binary

Download the latest Linux archive from [GitHub Releases](https://github.com/l-howmun/ticketrs/releases) (`x86_64` and `arm64`, bundled with built frontend assets):

> **Linux compatibility:** Prebuilt Linux binaries are compiled on Ubuntu 24.04 (`glibc >= 2.39`, e.g. Ubuntu 24.04+, Debian 13+). On older LTS distros (Ubuntu 22.04, Debian 12, Rocky/Alma 9), use the Docker image above instead.

```bash
tar -xzf ticketrs-*.tar.gz
cd ticketrs-*
cp .env.example .env
# Edit .env: set APP_KEY, TICKET_SIGNING_SECRET, and APP_URL
./ticketrs migrate --force
./ticketrs
```

Place behind **Caddy** or any TLS reverse proxy for automatic HTTPS (required by mobile browsers for rear-camera QR scanning).

### Option C — Build From Source (Local Dev)

Prerequisites: **Rust >= 1.99** and **Node.js >= 24**.

```bash
# 1. Install frontend dependencies & build assets
npm ci
npm run build

# 2. Configure local environment
cp .env.example .env
cargo run -- key:generate

# 3. Migrate SQLite WAL & seed demo organizer + 3 community events
cargo run -- migrate
cargo run -- db:seed

# 4. Start the app (embedded worker & scheduler run by default; pass `--no-worker` or `TICKET_EMBEDDED_WORKER=false` to run `queue:work` separately)
cargo run
```

Open **`http://127.0.0.1:8000`** — seeded demo organizer: **`organizer@ticketrs.my`** / **`password`**.

---

## One-Click Deploy Templates

Ready-to-use deployment guides and configs live in [`deploy/`](./deploy/README.md):

* **Render (Free Demo / PaaS):** [`deploy/render/`](./deploy/render/) — Free **Web Service (Existing Image)** (no credit card) or Blueprint (`render.yaml`, card required) with auto-seeded ephemeral demo resets
* **VPS + Automatic HTTPS:** [`deploy/docker-caddy/`](./deploy/docker-caddy/) — Docker Compose + Caddy reverse proxy on a $5 VPS
* **Fly.io:** [`deploy/fly/`](./deploy/fly/) — Single-container Firecracker MicroVM with persistent SQLite volume
* **Coolify:** [`deploy/coolify/`](./deploy/coolify/) — Self-hosted PaaS Compose template
* **Railway:** [`deploy/railway/`](./deploy/railway/) — Managed container template with volume mount
* **Bare-Metal Linux (`systemd` + Caddy):** [`deploy/systemd/`](./deploy/systemd/) — Direct release binary unit for Ubuntu 24.04+ / Debian 13+ (no Docker required)
* **Live Sandbox Demo:** [`deploy/demo/`](./deploy/demo/) — Pre-seeded staging sandbox with 1-click demo payments

Use `sh deploy/setup.sh` to generate a production `.env` with random secrets, `./ticketrs doctor` (`--strict` / `--json`) to verify readiness, and `./ticketrs db:backup` for zero-downtime SQLite snapshots.

---

## Live Sandbox Demo

Want to try the full attendee + organizer + door-scanner flow without setting up Stripe or SMTP?

**Free hosted sandbox:** Deploy on Render via **New → Web Service → Existing Image** (no credit card required) or use the Blueprint button below (note: Render Blueprints prompt for a payment method on file even on `plan: free`) — see [`deploy/render/`](./deploy/render/README.md) for details.

[![Deploy to Render](https://render.com/images/deploy-to-render-button.svg)](https://render.com/deploy?repo=https://github.com/l-howmun/ticketrs)

Or spin up a local sandbox in 30 seconds using [`deploy/demo/`](./deploy/demo/README.md) (`TICKET_AUTO_SEED=true` seeds the demo organizer and 3 sample events automatically):

```bash
cd deploy/demo
cp .env.demo .env
echo "APP_KEY=base64:$(openssl rand -base64 32)" >> .env
echo "TICKET_SIGNING_SECRET=$(openssl rand -hex 32)" >> .env
docker compose up -d
```

> **Hosted Demo:** If you deploy a public TicketRS sandbox (e.g. via Render or `https://demo.ticketrs.example`), point `APP_URL` to your HTTPS domain (`docker-entrypoint.sh` sets it automatically from `RENDER_EXTERNAL_URL` on Render) so visitors can test rear-camera QR scanning straight from their phones.

What you can test in sandbox mode (`APP_ENV=staging`, `TICKET_ENABLE_SANDBOX_PAYMENTS=true`):

1. **Instant Free RSVP:** Claim a seat on *Rust &amp; Laravel Malaysia Meetup #1* and receive a signed `TK1.*` QR pass + `.ics` calendar file immediately.
2. **Atomic Seat Hold &amp; Sandbox Checkout:** Reserve a paid tier, watch the 10-minute Durable Workflow hold timer count down, and complete payment in 1 click (or approve a manual DuitNow QR transfer from `/dashboard`).
3. **Zero-Login Mobile Door Scanner:** Copy the 24-hour signed Volunteer Scanner URL from `/dashboard`, scan a pass (or paste its `TK1.*` token), and see instant emerald `ADMITTED` verification plus duplicate-scan rejection (`ALREADY SCANNED`).

---

## Core Features

* **First-Class Free Events &amp; BYO Payments:**
  * **Free / RSVP Mode:** Skips payment steps completely and issues signed QR passes immediately.
  * **Stripe, ToyyibPay, Billplz &amp; HitPay Hosted Checkout:** End-to-end hosted checkout redirects and verified callbacks (`Stripe-Signature`, ToyyibPay callback, Billplz X-Signature, HitPay HMAC), with global or per-organizer encrypted keys (`laravel::crypt::Encrypted<String>`).
  * **Manual QR / Bank Transfer (DuitNow QR, PayNow, PromptPay):** Upload a payment QR image + transfer instructions; organizers approve orders in 1 tap from `/dashboard`.
  * **Automated Gateway Webhooks (custom providers):** Idempotent `POST /api/webhooks/{provider}` deduplication (`UNIQUE(provider, idempotency_key)`) with HMAC `X-Webhook-Signature` verification.
* **Zero-Oversell Atomic Reservations &amp; Durable Workflows:** Inventory decrements execute inside `db::transaction_with_attempts` (`WHERE id = ? AND remaining >= ?`), paired with a Laravel Rust **`HoldReservation` Durable Workflow** that automatically returns unpaid seats to the pool when the hold expires.
* **Event Lifecycle, Series, Add-Ons, Tax, Bulk Batches &amp; Embeddable Widget:** Full event scheduling with timezone support, Draft vs. Published toggle, dynamic N ticket tiers with sales windows, secret invite-only access codes, and shared event capacity caps, configurable per-event **tax/SST/VAT/GST rates** (exclusive or inclusive), recurring event series generation with public series date links, optional ticket add-ons/merchandise with atomic stock tracking, **sponsor &amp; group bulk ticket batches** with printable &amp; downloadable PDF invoices, attendee CSV import, and self-service `/claim/{token}` claim links, a chrome-free **embeddable ticket widget** (`/embed/events/{event}`) with copyable iframe snippet, event cover uploads with server-rendered OpenGraph (`og:image`, `og:title`, `og:description`) tags, and 1-click **Duplicate Event (+7 days)**.
* **Public Organizer Profiles, Custom Domains &amp; Hub Moderation:** Branded organizer pages at `/o/{handle}` with per-organizer accent color palettes, optional **custom organizer domain** host-header routing with cached tenant isolation, and optional admin approval gating (`TICKET_REQUIRE_ORGANIZER_APPROVAL`) for multi-organizer community hubs.
* **Confirmation Emails, Unicode PDF Receipts/Invoices, Wallet Passes, Localization &amp; Recovery:** Automatic confirmation email with signed QR pass link, `.ics` calendar attachment, and pure-Rust **localized Unicode PDF receipts / tax invoices** (supporting CJK/SEA scripts via `skrifa`/`subsetter` font subsetting and optional organizer entity, tax ID, address, and invoice prefix), optional native Apple Wallet (`.pkpass`) &amp; Google Wallet pass downloads, localized public box office, scanner &amp; email copy (`en`, `ms`, `id`, `zh`, `th`, `vi`, plus drop-in `lang/*.json`), automated 24-hour pre-event reminders, per-ticket attendee editing and self-service transfers with QR rotation, and a rate-limited `/tickets/recover` *"Find my ticket"* page.
* **Mobile-First Offline-Resilient Door Scanner + Signed Volunteer Links:** Modular, localized installable PWA scanner with signed offline pass caching, multi-session / track check-in with tier admission rules, batch check-in sync, and audited undo check-in. Share a **24-hour cryptographically signed scanner URL** (`url::temporary_signed_route`) on WhatsApp so volunteers scan at the door with **zero login**. Includes rear-camera scanning, haptic vibration, audio chime, constant-time **HMAC-SHA256** (`TK1.*`) verification, atomic single-entry lock (`WHERE checked_in_at IS NULL`), and a **Name Lookup** fallback.
* **Analytics, Webhooks, Co-Organizers, 2FA &amp; Auth:** Event and dashboard check-in/revenue analytics with formula-safe CSV exports, SSRF-hardened HMAC-SHA256 signed outbound webhooks (`order.paid`, `order.voided`, `ticket.checked_in`, `ticket.transferred`) with test pings and redelivery, **event co-organizers** (`manager` and `checkin` roles), email/password auth with **TOTP two-factor authentication**, **email verification**, and rate limiting, **Google, GitHub, and Microsoft OAuth** (`laravel::auth::social`), async `EventPolicy` ownership/role isolation, and white-label CSS theme tokens ([`DESIGN.md`](./DESIGN.md)).

---

## Configuration (`.env`)

TicketRS is configured entirely through environment variables (see [`.env.example`](./.env.example)):

| Variable | Default | Description |
| :--- | :--- | :--- |
| `APP_NAME` | `TicketRS` | Brand name across headers, titles, OpenGraph, and emails |
| `APP_LOCALE` / `APP_FALLBACK_LOCALE` | `en` / `en` | Default and fallback language for the public box office and emails (`lang/en.json`, `ms`, `id`, `zh`, `th`, `vi`, plus any community `lang/<locale>.json`) |
| `APP_URL` | `http://localhost:8000` | Public canonical HTTPS URL (used for signed links, OAuth, and `og:image`) |
| `DB_CONNECTION` / `DATABASE_URL` | `sqlite` (`WAL`) | Built-in SQLite WAL or PostgreSQL (`DB_CONNECTION=postgres`) |
| `TICKET_EMBEDDED_WORKER` | `true` | Supervise `queue:work` alongside `serve` (set `false` for multi-replica or dedicated worker setups) |
| `TICKET_EMBEDDED_SCHEDULER` | `true` | Supervise `schedule:work` alongside `serve` when `TICKET_EMBEDDED_WORKER=true` |
| `TICKET_AUTO_MIGRATE` | `true` *(Docker)* | Run `./ticketrs migrate --force` automatically in `docker-entrypoint.sh` before starting `serve` |
| `TICKET_AUTO_SEED` | `false` *(Docker)* | Run `./ticketrs db:seed` automatically on boot outside `production` (set `true` for ephemeral sandbox demos) |
| `TICKET_TAGLINE` | `"Fast, self-hosted..."` | Homepage hero subtitle &amp; default meta description |
| `TICKET_DEFAULT_CURRENCY` / `_LOCALE` / `_TIMEZONE` / `_CITY` | `MYR` / `en-MY` / `Asia/Kuala_Lumpur` / `""` | Default currency, Intl formatting locale, timezone, and optional city for new events |
| `TICKET_BRAND_COLOR` / `TICKET_SHOW_POWERED_BY` | *(CSS default)* / `true` | Runtime `#RRGGBB` accent override (no rebuild needed) and footer attribution toggle |
| `TICKET_ALLOW_REGISTRATION` | `true` | Set `false` after creating your admin account for single-organization lockdown (manage users via `users:create` / `users:reset-password`) |
| `TICKET_REQUIRE_ORGANIZER_APPROVAL` | `false` | Require admin approval before newly registered organizers can publish events in multi-organizer hubs |
| `TICKET_FIRST_USER_IS_ADMIN` | `false` | Keep `false` on public instances; promote admins via `users:make-admin <email>` |
| `TICKET_ENABLE_SANDBOX_PAYMENTS` | `false` | Enables 1-click demo sandbox payments (blocked automatically when `APP_ENV=production`) |
| `TICKET_HOLD_SECONDS` | `600` | Durable Workflow seat hold duration in seconds |
| `TICKET_SIGNING_SECRET` | *(required in prod)* | HMAC-SHA256 secret (min 32 chars) for `TK1.*` QR pass tokens |
| `STRIPE_SECRET_KEY` / `STRIPE_WEBHOOK_SECRET` | *(optional)* | Global Stripe Checkout fallback (organizers can also save encrypted keys in `/dashboard`) |
| `TOYYIBPAY_SECRET_KEY` / `TOYYIBPAY_CATEGORY_CODE` / `TOYYIBPAY_SANDBOX` | *(optional)* / `false` | Global ToyyibPay hosted checkout fallback (per-organizer encrypted keys supported in `/dashboard`) |
| `BILLPLZ_API_KEY` / `BILLPLZ_COLLECTION_ID` / `BILLPLZ_X_SIGNATURE_KEY` / `BILLPLZ_SANDBOX` | *(optional)* / `false` | Global Billplz hosted checkout fallback (per-organizer encrypted keys supported in `/dashboard`) |
| `HITPAY_API_KEY` / `HITPAY_WEBHOOK_SALT` / `HITPAY_SANDBOX` | *(optional)* / `false` | Global HitPay hosted checkout fallback (per-organizer encrypted keys supported in `/dashboard`) |
| `TICKET_WEBHOOK_SECRET` / `_REQUIRE_SIGNATURE` | *(optional)* / `false` | Global secret (min 32 chars) and strict `X-Webhook-Signature` HMAC enforcement for `/api/webhooks/{provider}` |
| `MAIL_MAILER` / `MAIL_HOST` / `RESEND_API_KEY` / `MAIL_FROM_ADDRESS` | `log` | Transactional email transport (`log`, `smtp`, `resend`, `ses`) for confirmation emails, `.ics` invites, recovery, and broadcasts |
| `FILESYSTEM_DISK` / `AWS_BUCKET` / `AWS_ENDPOINT` | `local` | Media &amp; receipt storage (`local` volume for single-container, or `s3` for S3/R2/MinIO in multi-replica deployments) |
| `TICKET_MAX_ACTIVE_HOLDS_PER_IP` / `_FREE_ORDERS_*` | `4` / `1` / `5` | Anti-scalping per-event caps (`0` disables) |
| `TRUSTED_PROXIES` | *(unset)* | Reverse proxy IPs/CIDRs (or `*`) so rate limiters see real client IPs behind Caddy/nginx |
| `GOOGLE_*` / `GITHUB_*` / `MICROSOFT_*` | *(optional)* | OAuth client ID &amp; secret pairs; social sign-in buttons appear automatically when set |
| `APPLE_WALLET_*` / `GOOGLE_WALLET_*` | *(optional)* | Native Apple Wallet (`.pkpass`) and Google Wallet Save JWT pass downloads alongside signed web QR passes (hidden when unset; validated by `app:doctor`) |
| `TICKET_PDF_FONT_PATH` | *(auto-detect)* | Optional path to a `.ttf`/`.otf` font (e.g. Noto Sans CJK / DejaVu Sans) used for Unicode PDF invoice &amp; bulk receipt generation |

### White-Label Re-Branding &amp; Localization

Set `TICKET_BRAND_COLOR="#6366f1"` (any valid `#RRGGBB` hex color) and `TICKET_SHOW_POWERED_BY=false` in `.env` to re-skin a running container immediately with zero rebuild. Organizers can also pick their own per-organizer brand accent color and connect a custom domain in `/dashboard/account`. For full static customization, override the five `--color-brand*` semantic tokens in [`resources/css/app.css`](./resources/css/app.css) (documented in [`DESIGN.md`](./DESIGN.md)) and rebuild assets.

TicketRS ships with English (`lang/en.json`), Bahasa Melayu (`lang/ms.json`), Bahasa Indonesia (`lang/id.json`), Simplified Chinese (`lang/zh.json`), Thai (`lang/th.json`), and Vietnamese (`lang/vi.json`) translations for the public box office and transactional emails, negotiated automatically via `Accept-Language` or switched via `POST /locale` (stored in an encrypted cookie so signed pass URLs remain valid). Drop additional `lang/<locale>.json` files into `lang/` to add community languages.

---

## Running Tests

Tests run against an isolated SQLite database with zero external services required:

```bash
cargo test
```

The test suite covers HTTP feature flows, concurrent anti-oversell transactions, Stripe Checkout &amp; webhook verification, idempotent webhook replay protection, `social::fake()` OAuth flows, `EventPolicy` tenant isolation, cover/QR upload security, signed volunteer scanner access, confirmation emails with `.ics` attachments, and direct Durable Workflow hold timeouts via `app.travel(...)`.

---

## Flash-Sale Load Test (`k6`)

Verify zero-oversell guarantees under concurrent flash-sale contention using the bundled `k6` benchmark:

```bash
k6 run benchmarks/flash_sale.js
```

---

## Roadmap

See [`ROADMAP.md`](./ROADMAP.md) for shipped milestones (`v0.5`–`v1.8`), post-`v1.8` ideas, and explicit non-goals.

---

## Security

Please review [`SECURITY.md`](./SECURITY.md) for our production hardening checklist and private vulnerability reporting process.

---

## License

MIT — see [`LICENSE.md`](./LICENSE.md).
