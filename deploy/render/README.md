# Deploy TicketRS on Render (Free Demo / PaaS)

Deploy a zero-cost **TicketRS Live Sandbox Demo** on Render's **Free Web Service** tier using the prebuilt `ghcr.io/l-howmun/ticketrs:latest` image—no Rust/Node build step required.

> **Credit card note:** Use **Option 1 (New → Web Service → Existing Image)** for a truly cardless free setup. Render's **Blueprint (`render.yaml`)** flow currently prompts for a payment method on file even when every service uses `plan: free`.

## What You Get on the Free Tier

- **Zero cost (no credit card with Option 1):** Uses Render's `free` web service plan (512 MB RAM, 750 free instance-hours/month).
- **Automatic HTTPS:** Render assigns an `https://<service>.onrender.com` URL with TLS, so mobile rear-camera QR scanning works immediately.
- **Zero-config startup:** `docker-entrypoint.sh` automatically maps Render's `PORT` → `SERVER_PORT`, `RENDER_EXTERNAL_URL` → `APP_URL`, normalizes Render's generated `APP_KEY` to Laravel's `base64:` prefix, runs migrations (`TICKET_AUTO_MIGRATE=true`), and seeds the demo organizer and 3 sample events (`TICKET_AUTO_SEED=true`).
- **Clean resets on idle:** Free web services spin down after ~15 minutes of inactivity (taking ~30–60s to wake) and use an ephemeral filesystem. Every wake-up starts fresh with clean seeded data—ideal for a public interactive sandbox.
- **Region:** Defaults to `singapore` (change to `oregon`, `ohio`, `virginia`, or `frankfurt` if preferred).

## Option 1 — Free Web Service via Existing Image (No Credit Card Required)

1. In the Render Dashboard, click **New → Web Service → Existing Image** (do **not** use Blueprint).
2. Enter `ghcr.io/l-howmun/ticketrs:latest` and click **Connect**.
3. Pick a name (e.g. `ticketrs-demo`), choose **Singapore** (or nearest region), and select the **Free** instance type.
4. Under **Environment Variables**, click **Add from `.env`** and paste the block below (replace the two generated secrets):

   ```ini
   APP_NAME=TicketRS Sandbox
   APP_ENV=staging
   APP_DEBUG=false
   APP_KEY=base64:<output of: openssl rand -base64 32>
   TICKET_SIGNING_SECRET=<output of: openssl rand -hex 32>
   DB_CONNECTION=sqlite
   DATABASE_URL=sqlite://storage/app/ticketrs.sqlite?mode=rwc&journal_mode=wal&synchronous=normal&busy_timeout=5000
   SESSION_DRIVER=database
   CACHE_STORE=database
   QUEUE_CONNECTION=database
   FILESYSTEM_DISK=local
   MAIL_MAILER=log
   MAIL_FROM_ADDRESS=demo@ticketrs.example
   TICKET_TAGLINE=Live interactive sandbox — test free RSVPs, atomic seat holds, and mobile QR check-in.
   TICKET_DEFAULT_CURRENCY=MYR
   TICKET_DEFAULT_LOCALE=en-MY
   TICKET_DEFAULT_TIMEZONE=Asia/Kuala_Lumpur
   TICKET_ALLOW_REGISTRATION=true
   TICKET_FIRST_USER_IS_ADMIN=false
   TICKET_ENABLE_SANDBOX_PAYMENTS=true
   TICKET_HOLD_SECONDS=600
   TICKET_EMBEDDED_WORKER=true
   TICKET_EMBEDDED_SCHEDULER=true
   TICKET_AUTO_MIGRATE=true
   TICKET_AUTO_SEED=true
   TICKET_MAX_ACTIVE_HOLDS_PER_IP=10
   TICKET_MAX_FREE_ORDERS_PER_EMAIL=5
   TICKET_MAX_FREE_ORDERS_PER_IP=15
   TRUSTED_PROXIES=*
   ```

   *(You do not need to set `APP_URL` or `SERVER_PORT` — `docker-entrypoint.sh` derives them automatically from `RENDER_EXTERNAL_URL` and `PORT`.)*

5. Under **Advanced**, set **Health Check Path** to `/up`, then click **Deploy Web Service**.

## Option 2 — Blueprint (`render.yaml`) / One-Click Deploy

> **Note:** Render's Blueprint flow currently requires a payment method on file even when `plan: free` is selected in [`render.yaml`](../../render.yaml).

[![Deploy to Render](https://render.com/images/deploy-to-render-button.svg)](https://render.com/deploy?repo=https://github.com/l-howmun/ticketrs)

1. Click the button above (or in the Render Dashboard click **New → Blueprint** and connect `l-howmun/ticketrs` on branch `main`).
2. Confirm Render detects the root `render.yaml` with service `ticketrs-demo` on the `free` plan.
3. Click **Deploy Blueprint**. Render pulls `ghcr.io/l-howmun/ticketrs:latest`, generates `APP_KEY` and `TICKET_SIGNING_SECRET`, checks `GET /up`, and gives you a live HTTPS URL.

## Demo Walkthrough

Once live, visit your `https://<service>.onrender.com` URL:

- **Banner & login:** Use the top **Live Sandbox Demo** banner or click **Fill Demo Login** on `/login` (`organizer@ticketrs.my` / `password`).
- **Free RSVP:** Claim a pass on *Rust & Laravel Malaysia Meetup #1* (`free`).
- **1-Click Sandbox Checkout:** Reserve a seat on *Penang Specialty Coffee & Matcha Cupping* (`sandbox`) and complete payment in 1 click.
- **Manual QR Approval:** Reserve on *KL Pickleball Open Social & Mini-Tournament* (`manual_qr`), optionally attach a transfer note/receipt, and approve it from `/dashboard`.

## Switching to Persistent Production

Do **not** run real ticket sales on the Free ephemeral sandbox configuration. To run production events on Render:

1. Pin a release tag instead of `:latest` (for example, `ghcr.io/l-howmun/ticketrs:v1.3.2`).
2. Upgrade to a paid compute plan so the service stays always-on (keeping the embedded `HoldReservation` worker and scheduler running continuously) and either:
   - Attach a **Render Disk** mounted at `/app/storage/app` for SQLite WAL + uploads, **or**
   - Switch to **PostgreSQL** (`DB_CONNECTION=postgres`, `DATABASE_URL=...`) and S3/R2 storage (`FILESYSTEM_DISK=s3`).
3. Set `APP_ENV=production`, `TICKET_AUTO_SEED=false`, `TICKET_ENABLE_SANDBOX_PAYMENTS=false`, and provide your own `APP_URL`, SMTP/Resend/SES mail settings, and payment gateway keys.
4. Note: `autoDeployTrigger` is set to `'off'` in `render.yaml` so pushes to the repo do not overwrite forks/instances automatically; click **Manual Deploy** in Render when updating to a new release image.
