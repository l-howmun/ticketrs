# Deploy TicketRS on Railway

Deploy TicketRS on [Railway](https://railway.com) directly from the prebuilt GitHub Container Registry image with zero build time, automatic HTTPS, and a persistent Volume for SQLite WAL + uploads.

## Step-by-Step Deployment (Prebuilt GHCR Image — Recommended)

1. **Create a new service from Docker Image:**
   - In your Railway project, click **+ New** -> **Docker Image**.
   - Enter `ghcr.io/l-howmun/ticketrs:latest` (for production, pin a release tag like `ghcr.io/l-howmun/ticketrs:v1.0.0`).

2. **Attach a persistent Volume:**
   - Open the service -> right-click the canvas (or open **Settings** -> **Volumes**) -> **Add Volume**.
   - Set **Mount Path** to:
     ```text
     /app/storage/app
     ```
   - Keep **Replicas** at `1` when using SQLite with a Railway Volume.

3. **Enable Public Networking (HTTPS) on port `8000`:**
   - Open **Settings** -> **Networking** -> **Public Networking**.
   - Click **Generate Domain** (or add your Custom Domain) and set the target port to **`8000`**.

4. **Configure Health Check & Restart Policy:**
   - Under **Settings** -> **Deploy**, set:
     - **Healthcheck Path:** `/up`
     - **Healthcheck Timeout:** `60`
     - **Restart Policy:** `On Failure` (max retries `10`)
   - *(If deploying from a GitHub fork instead of a Docker Image, point Railway's **Config-as-code Path** to `deploy/railway/railway.toml` to apply these settings automatically.)*

5. **Generate secrets locally:**
   ```bash
   echo "APP_KEY=base64:$(openssl rand -base64 32)"
   echo "TICKET_SIGNING_SECRET=$(openssl rand -hex 32)"
   ```

6. **Add Environment Variables** (open **Variables** -> **Raw Editor**, paste, and replace the two generated secrets):

```ini
APP_NAME=TicketRS
APP_ENV=production
APP_DEBUG=false
APP_URL=https://${{RAILWAY_PUBLIC_DOMAIN}}
APP_KEY=base64:REPLACE_WITH_OPENSSL_RAND_BASE64_32
TICKET_SIGNING_SECRET=REPLACE_WITH_OPENSSL_RAND_HEX_32
SERVER_HOST=0.0.0.0
SERVER_PORT=8000
LOG_CHANNEL=stderr
LOG_LEVEL=info
DB_CONNECTION=sqlite
DATABASE_URL=sqlite:///app/storage/app/ticketrs.sqlite?mode=rwc&journal_mode=wal&synchronous=normal&busy_timeout=5000
SESSION_DRIVER=database
CACHE_STORE=database
QUEUE_CONNECTION=database
WORKFLOW_STORE=database
TICKET_AUTO_MIGRATE=true
TICKET_EMBEDDED_WORKER=true
TICKET_EMBEDDED_SCHEDULER=true
TRUSTED_PROXIES=*
TICKET_DEFAULT_CURRENCY=MYR
TICKET_DEFAULT_LOCALE=en-MY
TICKET_DEFAULT_TIMEZONE=Asia/Kuala_Lumpur
TICKET_ALLOW_REGISTRATION=true
TICKET_HOLD_SECONDS=600
```

> **Custom domain note:** If you attach a custom domain instead of `*.up.railway.app`, set `APP_URL=https://tickets.example.com` so Laravel Rust's `TrustHosts` middleware and signed scanner links use your custom domain.

7. Click **Deploy**. Railway pulls the image, auto-runs migrations on startup, and routes HTTPS traffic once `GET /up` returns HTTP `200`.

## First Boot: Create Your Organizer & Admin Account

1. Open your deployed site and register your account at `/register`.
2. Promote your account to admin using the [Railway CLI](https://docs.railway.com/guides/cli):

```bash
railway ssh -- ./ticketrs users:make-admin you@example.com
```

3. For a single-club install, set `TICKET_ALLOW_REGISTRATION=false` in **Variables** and redeploy.

## Optional Integrations

Add any of these variables in Railway's **Variables** tab as needed:

- **Transactional email (Resend):** `MAIL_MAILER=resend`, `RESEND_API_KEY`, `MAIL_FROM_ADDRESS`, `MAIL_FROM_NAME`
- **Stripe Checkout fallback:** `STRIPE_SECRET_KEY`, `STRIPE_WEBHOOK_SECRET` (webhook endpoint: `https://<your-domain>/api/webhooks/stripe/checkout`)
- **OAuth Social Login:** `GOOGLE_CLIENT_ID` / `_SECRET`, `GITHUB_CLIENT_ID` / `_SECRET`, `MICROSOFT_CLIENT_ID` / `_SECRET` (and optional `MICROSOFT_TENANT`)

## Scaling Beyond SQLite

1. Click **+ New** -> **Database** -> **Add PostgreSQL** in the same Railway project.
2. On the `ticketrs` web service, set:
   ```ini
   DB_CONNECTION=postgres
   DATABASE_URL=${{Postgres.DATABASE_URL}}
   TICKET_EMBEDDED_WORKER=false
   TICKET_EMBEDDED_SCHEDULER=false
   ```
3. Add two more services from the same GHCR image sharing the same variables (with `TICKET_AUTO_MIGRATE=false`, `TICKET_EMBEDDED_WORKER=false`, `TICKET_EMBEDDED_SCHEDULER=false`):
   - **Worker service** with Start Command: `./ticketrs queue:work`
   - **Scheduler service** (1 replica) with Start Command: `./ticketrs schedule:work`
