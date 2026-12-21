# Deploy TicketRS on Render (Free Demo / PaaS)

The root [`render.yaml`](../../render.yaml) Blueprint deploys a zero-cost **TicketRS Live Sandbox Demo** on Render's **Free Web Service** tier using the prebuilt `ghcr.io/l-howmun/ticketrs:latest` image—no credit card and no Rust/Node build step required.

## What You Get on the Free Tier

- **Zero cost, no credit card:** Uses Render's `free` web service plan (512 MB RAM, 750 free instance-hours/month).
- **Automatic HTTPS:** Render assigns an `https://<service>.onrender.com` URL with TLS, so mobile rear-camera QR scanning works immediately.
- **Zero-config startup:** `docker-entrypoint.sh` automatically maps Render's `PORT` → `SERVER_PORT`, `RENDER_EXTERNAL_URL` → `APP_URL`, normalizes Render's generated `APP_KEY` to Laravel's `base64:` prefix, runs migrations (`TICKET_AUTO_MIGRATE=true`), and seeds the demo organizer and 3 sample events (`TICKET_AUTO_SEED=true`).
- **Clean resets on idle:** Free web services spin down after ~15 minutes of inactivity (taking ~30–60s to wake) and use an ephemeral filesystem. Every wake-up starts fresh with clean seeded data—ideal for a public interactive sandbox.
- **Region:** Defaults to `singapore` in `render.yaml` (change to `oregon`, `ohio`, `virginia`, or `frankfurt` if preferred).

## Option 1 — One-Click Deploy to Render

[![Deploy to Render](https://render.com/images/deploy-to-render-button.svg)](https://render.com/deploy?repo=https://github.com/l-howmun/ticketrs)

1. Click the button above (or open `https://render.com/deploy?repo=https://github.com/l-howmun/ticketrs`).
2. Select your Render workspace and review the `ticketrs-demo` Blueprint (`free` plan).
3. Click **Deploy Blueprint**. Render pulls `ghcr.io/l-howmun/ticketrs:latest`, generates `APP_KEY` and `TICKET_SIGNING_SECRET`, checks `GET /up`, and gives you a live HTTPS URL.

## Option 2 — Manual Blueprint Setup (Dashboard)

1. In the Render Dashboard, click **New → Blueprint**.
2. Connect your GitHub account and select `l-howmun/ticketrs` (branch `main`).
3. Confirm Render detects the root `render.yaml` with service `ticketrs-demo` on the `free` plan.
4. Click **Deploy Blueprint**.

## Option 3 — Manual Existing Image (Without Blueprint)

1. In the Render Dashboard, click **New → Web Service → Existing Image**.
2. Enter `ghcr.io/l-howmun/ticketrs:latest` and click **Connect**.
3. Choose the **Free** plan, region **Singapore** (or nearest region), and health check path `/up`.
4. Add the environment variables from [`render.yaml`](../../render.yaml) (generate `APP_KEY` with `base64:$(openssl rand -base64 32)` and `TICKET_SIGNING_SECRET` with `openssl rand -hex 32`).
5. Click **Deploy web service**.

## Demo Walkthrough

Once live, visit your `https://<service>.onrender.com` URL:

- **Banner & login:** Use the top **Live Sandbox Demo** banner or click **Fill Demo Login** on `/login` (`organizer@ticketrs.my` / `password`).
- **Free RSVP:** Claim a pass on *Rust & Laravel Malaysia Meetup #1* (`free`).
- **1-Click Sandbox Checkout:** Reserve a seat on *Penang Specialty Coffee & Matcha Cupping* (`sandbox`) and complete payment in 1 click.
- **Manual QR Approval:** Reserve on *KL Pickleball Open Social & Mini-Tournament* (`manual_qr`), optionally attach a transfer note/receipt, and approve it from `/dashboard`.

## Switching to Persistent Production

Do **not** run real ticket sales on the Free ephemeral sandbox configuration. To run production events on Render:

1. Pin a release tag instead of `:latest` (for example, `ghcr.io/l-howmun/ticketrs:v1.2.0`).
2. Upgrade to a paid compute plan so the service stays always-on (keeping the embedded `HoldReservation` worker and scheduler running continuously) and either:
   - Attach a **Render Disk** mounted at `/app/storage/app` for SQLite WAL + uploads, **or**
   - Switch to **PostgreSQL** (`DB_CONNECTION=postgres`, `DATABASE_URL=...`) and S3/R2 storage (`FILESYSTEM_DISK=s3`).
3. Set `APP_ENV=production`, `TICKET_AUTO_SEED=false`, `TICKET_ENABLE_SANDBOX_PAYMENTS=false`, and provide your own `APP_URL`, SMTP/Resend/SES mail settings, and payment gateway keys.
4. Note: `autoDeployTrigger` is set to `'off'` in `render.yaml` so pushes to the repo do not overwrite forks/instances automatically; click **Manual Deploy** in Render when updating to a new release image.
