# TicketRS Live Sandbox Demo

This directory contains a single-container setup for running a public or local **TicketRS Live Sandbox Demo** using the prebuilt `ghcr.io/l-howmun/ticketrs:latest` image, SQLite WAL, and the embedded background worker.

> **Security Warning:** Never reuse demo secrets or `db:seed` credentials in a production deployment. TicketRS intentionally blocks both `TICKET_ENABLE_SANDBOX_PAYMENTS=true` and `db:seed` whenever `APP_ENV=production`.

---

## Quick Launch (Docker Compose)

1. Generate strong random values for `APP_KEY` and `TICKET_SIGNING_SECRET` inside `deploy/demo/.env.demo` (or copy it to `.env.demo.local` and update `APP_URL` to your HTTPS demo domain):

   ```bash
   cd deploy/demo
   # Replace placeholders with fresh secrets:
   openssl rand -base64 32   # -> APP_KEY (prefix with base64:)
   openssl rand -hex 32      # -> TICKET_SIGNING_SECRET
   ```

2. Start the single-container demo stack:

   ```bash
   docker compose up -d
   ```

   With `TICKET_AUTO_MIGRATE=true`, `TICKET_EMBEDDED_WORKER=true`, and `TICKET_EMBEDDED_SCHEDULER=true`, the container migrates SQLite WAL and runs background Durable Workflow hold expirations in-process with zero external services.

3. Seed the demo organizer and 3 sample community events:

   ```bash
   docker compose exec ticketrs /app/ticketrs db:seed
   ```

4. Open **`http://localhost:8080`** (or your HTTPS demo domain behind Caddy / Fly.io).

> **Tip for mobile camera QR scanning:** Mobile browsers require **HTTPS** for `getUserMedia` rear-camera access. For a public demo, place the container behind [Caddy](../docker-caddy/) or deploy to [Fly.io](../fly/) with automatic TLS.

---

## Seeded Demo Credentials & Guided Walkthrough

`db:seed` provisions one demo organizer account and three events:

* **Organizer Login:** `organizer@ticketrs.my` / `password`
* **Seeded Events:**
  1. **Rust & Laravel Malaysia Meetup #1** — Free RSVP (instant `TK1.*` QR pass)
  2. **KL Pickleball Open Social & Mini-Tournament** — Paid `manual_qr` (DuitNow QR instructions + 1-tap organizer approval)
  3. **Penang Specialty Coffee & Matcha Cupping** — Paid multi-tier event

### Try the full flow in 2 minutes

1. **Instant Free RSVP:** Open *Rust & Laravel Malaysia Meetup #1*, enter any name & email, and claim a free pass. Download the `.ics` calendar invite or print the perforated `TicketPass` card.
2. **Atomic Seat Hold & Sandbox Checkout:** Sign in as `organizer@ticketrs.my`, create a new paid event with payment provider **`sandbox`** (or edit a seeded event to `sandbox`), reserve seats as a guest, watch the live 10-minute Durable Workflow countdown, and click **Pay via DuitNow QR (Sandbox)** to fire a real idempotent payment completion and receive your signed QR passes.
3. **Zero-Login Mobile Door Scanner:** Open `/dashboard` → select an event → copy the **24-hour signed Volunteer Scanner URL** → open it in a private window or on your phone. Scan a pass with the rear camera (or paste a `TK1.*` token / use the **Name Lookup** tab) to see the instant **`ADMITTED`** banner, live attendance counter update, and duplicate-entry **`ALREADY SCANNED`** guard.

---

## Periodic Demo Reset (Recommended for Public Sandboxes)

Public demos accumulate test events and orders over time. Reset the SQLite database nightly with a simple cron job on your host:

```bash
# /etc/cron.d/ticketrs-demo-reset (runs daily at 04:00 UTC)
0 4 * * * root cd /opt/ticketrs/deploy/demo && \
  docker compose exec -T ticketrs sh -c 'rm -f /app/storage/app/ticketrs.sqlite /app/storage/app/ticketrs.sqlite-wal /app/storage/app/ticketrs.sqlite-shm' && \
  docker compose restart ticketrs && \
  sleep 5 && \
  docker compose exec -T ticketrs /app/ticketrs db:seed
```

Because `TICKET_AUTO_MIGRATE=true` runs on container startup, restarting after removing the SQLite files recreates a fresh migrated schema before `db:seed` repopulates the demo events.
