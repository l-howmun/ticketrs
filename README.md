# TicketRS

A blazing-fast, single-binary, self-hostable open-source event ticketing & mobile QR check-in platform built with **Laravel Rust**, **Inertia.js v3 (React 19 + TypeScript + Tailwind v4)**, and **SQLite WAL** (PostgreSQL-ready).

Run your own private club ticketing app *or* an open multi-organizer community hub on a **$5/month VPS** — with zero platform commission, zero oversells, and built-in Social Login.

---

## Core Features

* **Self-Hostable & Configurable via `.env`:** Customize `APP_NAME`, `TICKET_TAGLINE`, default currency (`MYR`, `USD`, `SGD`, `EUR`, `GBP`, `IDR`, ...), locale/timezone, single-club lockdown (`TICKET_ALLOW_REGISTRATION=false`), and demo sandbox toggle (`TICKET_ENABLE_SANDBOX_PAYMENTS=false`).
* **Organizer Auth, Policies & Built-In Social Login:** Email/password auth with login rate limiting + built-in **Google, GitHub, and Microsoft OAuth** via `laravel::auth::social` (buttons auto-appear when credentials are set in `.env`), plus `#[policy]` ownership guards (`EventPolicy`).
* **First-Class Free Events & BYO Payments:**
  * **Free / RSVP Mode:** Skips payment setup completely and issues HMAC-signed QR passes instantly.
  * **Manual QR / Bank Transfer Mode (DuitNow QR, PayNow, PromptPay):** Show custom transfer instructions + order reference; organizers approve payments in 1 tap from `/dashboard`.
  * **Automated Gateway Webhooks (ToyyibPay, Billplz, Stripe):** Encrypted organizer secrets via `laravel::crypt::Encrypted<String>` and idempotent `POST /api/webhooks/{provider}` deduplication (`UNIQUE(provider, idempotency_key)`).
* **Zero-Oversell Atomic Reservations & Durable Workflows:** Inventory decrements run inside `db::transaction_with_attempts` (`WHERE id = ? AND remaining >= ?`), paired with a Laravel Rust **`HoldReservation` Durable Workflow** (`run.wait_for(...).timeout(600.seconds())`) that auto-releases unpaid seats on timeout.
* **Mobile-First Door QR Scanner + Signed Volunteer Links:**
  * Organizers share a **24-hour cryptographically signed scanner URL** (`url::temporary_signed_route`) on WhatsApp so door volunteers can scan on their phones with **zero login**.
  * Portrait-first rear-camera scanner with haptic vibration, audio chime, constant-time **HMAC-SHA256** (`TK1.*`) verification, atomic single-entry lock (`WHERE checked_in_at IS NULL`), and a **Name Lookup** tab for dead phone batteries.
* **Organizer Console (`/dashboard`):** Live revenue & check-in stats, pending manual payment approvals, **1-click Duplicate Event (+7 days)**, and **CSV Attendee Export**.

---

## Quick Start (Local)

Prerequisites: **Rust >= 1.99** and **Node.js >= 22**.

```bash
# 1. Install frontend dependencies & build assets
npm install
npm run build

# 2. Run migrations & seed demo organizer + 3 community events
cargo run -- migrate
cargo run -- db:seed

# 3. Start the server (and optionally a queue worker for Durable Workflows)
cargo run
# Optional second terminal for background Durable Workflow expiry:
cargo run -- queue:work
```

Open **`http://127.0.0.1:8000`**.
Seeded demo organizer credentials: **`organizer@ticketrs.my`** / **`password`**.

---

## Self-Hosting Configuration (`.env`)

| Variable | Default | Description |
| :--- | :--- | :--- |
| `APP_NAME` | `TicketRS` | Brand name shown across header, titles, and footers |
| `TICKET_TAGLINE` | `"Fast, self-hosted..."` | Homepage hero subtitle |
| `TICKET_DEFAULT_CURRENCY` | `MYR` | Default currency for new paid events (`USD`, `SGD`, `EUR`, etc.) |
| `TICKET_DEFAULT_LOCALE` | `en-MY` | Intl formatting locale for dates & currency |
| `TICKET_ALLOW_REGISTRATION` | `true` | Set `false` after creating your admin account for single-club self-hosting |
| `TICKET_FIRST_USER_IS_ADMIN` | `false` | Make the first account an admin. Leave `false` on public instances and use `laravel users:make-admin <email>` |
| `TICKET_ENABLE_SANDBOX_PAYMENTS` | `false` | Enable 1-click demo sandbox payments for `sandbox` events (never active when `APP_ENV=production`) |
| `TICKET_HOLD_SECONDS` | `600` | Durable Workflow seat hold duration (seconds) |
| `TICKET_SIGNING_SECRET` | *(dev fallback)* | HMAC-SHA256 secret for `TK1.*` QR pass tokens |
| `TICKET_WEBHOOK_SECRET` | *(unset)* | Global payment webhook secret (min 32 chars). Organizers can also set their own on the dashboard |
| `TICKET_WEBHOOK_REQUIRE_SIGNATURE` | `false` | Accept only `X-Webhook-Signature` HMAC-signed webhooks, never the plain `X-Webhook-Secret` header |
| `TICKET_MAX_ACTIVE_HOLDS_PER_IP` | `4` | Unpaid holds one IP may keep open per event (`0` disables) |
| `TICKET_MAX_FREE_ORDERS_PER_EMAIL` | `1` | Free orders one email may claim per event (`0` disables) |
| `TICKET_MAX_FREE_ORDERS_PER_IP` | `5` | Free orders one IP may claim per event (`0` disables) |
| `TRUSTED_PROXIES` | *(unset)* | Comma-separated proxy IPs/CIDRs (or `*`) whose `X-Forwarded-For` is trusted. Set this behind Caddy, nginx, or a load balancer so rate limits see real client IPs |
| `GOOGLE_CLIENT_ID` / `_SECRET` | *(optional)* | Auto-enables **Continue with Google** (`/auth/google/callback`) |
| `GITHUB_CLIENT_ID` / `_SECRET` | *(optional)* | Auto-enables **Continue with GitHub** (`/auth/github/callback`) |
| `MICROSOFT_CLIENT_ID` / `_SECRET` | *(optional)* | Auto-enables **Continue with Microsoft** (`/auth/microsoft/callback`). Set `MICROSOFT_TENANT` to restrict sign-in to one organization |

### Creating the admin account

Admins can manage every organizer's events, orders, and attendee exports. Register normally, then promote the account from the server:

```bash
laravel users:make-admin you@example.com          # grant
laravel users:make-admin you@example.com --revoke # remove
```

### Payment webhooks

`POST /api/webhooks/{provider}` accepts JSON with `idempotency_key`, `order_reference`, `status` (`paid`, `succeeded`, `1`, `failed`, `cancelled`, `3`), optional `provider_ref`, and — for successful payments — the charged `amount_sen` (must equal the order total) plus an optional `currency`.

Authenticate each call with either:

- `X-Webhook-Signature: sha256=<hex HMAC-SHA256 of the raw request body>` (preferred), or
- `X-Webhook-Secret: <secret>` (disabled when `TICKET_WEBHOOK_REQUIRE_SIGNATURE=true`).

A payment that arrives after its hold expired re-claims the seats if they are still available. If the tier has sold out meanwhile, the webhook answers `409 {"outcome": "needs_refund"}` and logs an error so you can refund the buyer.

---

## Running Tests

Tests run against an isolated SQLite database with zero external services required:

```bash
cargo test
```

Includes HTTP feature tests, concurrent anti-oversell tests, idempotent webhook replay tests, Google/GitHub `social::fake()` OAuth tests, `EventPolicy` isolation tests, signed volunteer scanner tests, and direct **Durable Workflow** timeout/resume tests using `app.travel(...)`.

---

## Flash-Sale Load Test (`k6`)

```bash
k6 run benchmarks/flash_sale.js
```

---

## Deployment: Bare-Metal $5 VPS vs. Docker / Fly.io MicroVM

### Bare-Metal Single Binary (Fastest, ~25MB RAM)
```bash
cargo build --release
npm run build
./target/release/ticketrs migrate --force
SERVER_HOST=0.0.0.0 SERVER_PORT=8000 ./target/release/ticketrs
```
Serve behind **Caddy** for automatic HTTPS (required by mobile browsers for rear-camera QR scanning).

### Docker Compose / Fly.io Firecracker MicroVM
Set unique `APP_KEY` and `TICKET_SIGNING_SECRET` (min 32 random chars) in your `.env`, then start:
```bash
docker compose up -d --build
```

### Switching to PostgreSQL
Both `database-sqlite` and `database-postgres` are compiled in. Set in `.env`:
```ini
DB_CONNECTION=postgres
DATABASE_URL=postgres://user:password@127.0.0.1/ticketrs
```

---

## Roadmap

See [ROADMAP.md](./ROADMAP.md) for upcoming milestones (`v0.5 Weekend-Ready` → `v1.0 Public Launch`) and project non-goals.

---

## License

MIT
