# Deploy TicketRS on Fly.io

Run TicketRS on a **Fly.io Firecracker MicroVM** (`shared-cpu-1x`, 512 MB RAM) with automatic HTTPS, a persistent Fly Volume for SQLite WAL + uploads, and embedded background workers.

## Prerequisites

- [Fly CLI (`flyctl`)](https://fly.io/docs/flyctl/install/) installed and authenticated (`fly auth login`)

## Step-by-Step Deployment

Run these commands from `deploy/fly/`:

1. **Edit `fly.toml`** and set `app` to your unique app name (for example `my-club-tickets`) and `primary_region` to your closest region (`fly platform regions`). For production, pin `[build].image` to a release tag such as `ghcr.io/l-howmun/ticketrs:v1.3.2`.

2. **Create the Fly app** (without immediately deploying so secrets and the volume exist first):

```bash
fly launch --copy-config --no-deploy --ha=false
```

> **Important (`--ha=false`):** Because this template uses a local SQLite WAL volume, keep **1 Machine** running. Running multiple Machines with SQLite creates independent volumes that do not share data. To scale to multiple Machines, switch to PostgreSQL and disable the embedded worker/scheduler (see [`../README.md`](../README.md#scaling-beyond-a-single-container)).

3. **Create the persistent volume** in your chosen `primary_region` (replace `sin` if you changed regions):

```bash
fly volumes create ticketrs_data --region sin --size 1
```

4. **Set required secrets** (replace `my-club-tickets.fly.dev` with your app hostname or custom domain):

```bash
fly secrets set \
  APP_URL="https://my-club-tickets.fly.dev" \
  APP_KEY="base64:$(openssl rand -base64 32)" \
  TICKET_SIGNING_SECRET="$(openssl rand -hex 32)"
```

Optional branding, email, Stripe, or OAuth variables can be added the same way:

```bash
fly secrets set \
  APP_NAME="My Club Tickets" \
  TICKET_DEFAULT_CURRENCY="MYR" \
  TICKET_DEFAULT_LOCALE="en-MY" \
  TICKET_DEFAULT_TIMEZONE="Asia/Kuala_Lumpur" \
  MAIL_MAILER="resend" \
  RESEND_API_KEY="re_..." \
  MAIL_FROM_ADDRESS="tickets@example.com"
```

5. **Deploy:**

```bash
fly deploy --ha=false
```

Fly pulls `ghcr.io/l-howmun/ticketrs:latest`, mounts `ticketrs_data` at `/app/storage/app`, runs migrations automatically (`TICKET_AUTO_MIGRATE=true`), and verifies `GET /up` before routing HTTPS traffic.

## Why `auto_stop_machines = "off"` Matters

TicketRS uses an in-container queue worker (`TICKET_EMBEDDED_WORKER=true`) and scheduler (`TICKET_EMBEDDED_SCHEDULER=true`) to expire unpaid ticket holds via `HoldReservation` workflows and `tickets:expire-holds` every minute. If Fly stops or suspends the Machine when HTTP traffic is idle, those timers pause until the next request arrives. Keeping `auto_stop_machines = "off"` and `min_machines_running = 1` guarantees unpaid seats are released promptly.

## First Boot: Create Your Organizer & Admin Account

1. Open `https://<your-app>.fly.dev/register` and create your organizer account.
2. Promote your account to admin via `fly ssh console`:

```bash
fly ssh console -C "/app/ticketrs users:make-admin you@example.com"
```

3. For a private single-club install, close public registration after registering:

```bash
fly secrets set TICKET_ALLOW_REGISTRATION="false"
```

## Adding a Custom Domain

```bash
fly certs add tickets.example.com
fly certs show tickets.example.com
```

After adding the DNS records shown by `fly certs show`, update `APP_URL` so Laravel Rust's `TrustHosts` middleware and signed URLs match your custom domain:

```bash
fly secrets set APP_URL="https://tickets.example.com"
```
