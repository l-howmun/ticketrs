# Changelog

All notable changes to **TicketRS** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
