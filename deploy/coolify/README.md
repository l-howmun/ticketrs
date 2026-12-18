# Deploy TicketRS on Coolify

Deploy TicketRS in [Coolify](https://coolify.io) with zero manual reverse-proxy setup and automatically generated cryptographic secrets using Coolify's magic environment variables.

## Step-by-Step Deployment

1. In your Coolify dashboard, open your project and click **+ New Resource** -> **Docker Compose Empty**.
2. Paste the contents of [`docker-compose.yml`](./docker-compose.yml) and click **Save**.
   - For production, pin the image line to a release tag (for example `ghcr.io/l-howmun/ticketrs:v1.0.0`).
3. **Set your domain:**
   - Open the `ticketrs` service **Settings** -> **Domains** and enter your HTTPS domain (for example `https://tickets.example.com`).
   - Coolify automatically binds `SERVICE_FQDN_TICKETRS_8000` to container port `8000`, terminates Let's Encrypt HTTPS, and populates `APP_URL` via `${SERVICE_URL_TICKETRS_8000}`.
4. **Verify auto-generated secrets & optional variables:**
   - Open the **Environment Variables** tab. Coolify automatically generates and persists:
     - `SERVICE_BASE64_32_APPKEY` -> mapped to `APP_KEY=base64:...` (32-byte AES-256 key)
     - `SERVICE_PASSWORD_64_SIGNING` -> mapped to `TICKET_SIGNING_SECRET` (64-char HMAC secret)
   - Optionally customize `APP_NAME`, `TICKET_TAGLINE`, `TICKET_DEFAULT_CURRENCY`, `TICKET_DEFAULT_LOCALE`, `TICKET_DEFAULT_TIMEZONE`, Resend mail (`MAIL_MAILER=resend`, `RESEND_API_KEY`, `MAIL_FROM_ADDRESS`), Stripe, or OAuth credentials.
5. Click **Deploy**. Coolify pulls the GHCR image, mounts the persistent `ticketrs_data` volume at `/app/storage/app`, runs migrations automatically (`TICKET_AUTO_MIGRATE=true`), and checks `GET /up` before routing live traffic.

## First Boot: Create Your Organizer & Admin Account

1. Open your deployed TicketRS URL and register your account at `/register`.
2. In Coolify, open the **Terminal** tab for the `ticketrs` container and promote your account to admin:

```bash
./ticketrs users:make-admin you@example.com
```

3. For a single-club install, set `TICKET_ALLOW_REGISTRATION=false` in Coolify's **Environment Variables** tab and click **Restart**.

## Scaling with PostgreSQL

When you outgrow SQLite WAL on a single container:

1. Create a **PostgreSQL** database resource in Coolify.
2. Update `DB_CONNECTION=postgres`, `DATABASE_URL=<coolify-postgres-url>`, `TICKET_EMBEDDED_WORKER=false`, and `TICKET_EMBEDDED_SCHEDULER=false` on the `ticketrs` service.
3. Add dedicated `worker` (`command: ['./ticketrs', 'queue:work']`) and `scheduler` (`command: ['./ticketrs', 'schedule:work']`) services in the same Compose file with `TICKET_AUTO_MIGRATE=false`, `TICKET_EMBEDDED_WORKER=false`, and `TICKET_EMBEDDED_SCHEDULER=false` (see [`../docker-caddy/docker-compose.postgres.yml`](../docker-caddy/docker-compose.postgres.yml) for reference).
