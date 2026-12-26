# Deploying TicketRS

TicketRS ships as a prebuilt, multi-architecture (`linux/amd64`, `linux/arm64`) container image on GitHub Container Registry:

```text
ghcr.io/l-howmun/ticketrs:latest
```

> **Production tip:** Pin a release tag (for example, `ghcr.io/l-howmun/ticketrs:v1.6.0`) instead of `:latest` so upgrades only happen when you choose to roll them out.

## Choose a Deployment Option

All persistent templates run TicketRS in **single-container mode** by default: one container serves HTTP on port `8000` (or platform-injected `PORT`), runs database migrations on startup (`TICKET_AUTO_MIGRATE=true`), and runs both the embedded queue worker (`TICKET_EMBEDDED_WORKER=true`) and scheduler (`TICKET_EMBEDDED_SCHEDULER=true`) against a persistent SQLite WAL volume mounted at `/app/storage/app`.

| Option | Best for | Database default | HTTPS | Typical cost | Template |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Render (Free Demo / PaaS)** | Zero-cost public sandbox demo with no credit card (ephemeral auto-seeded reset on idle) | SQLite WAL (ephemeral on free tier; Disk/Postgres on paid) | Automatic Render TLS | \$0 free tier (paid for persistent) | [`render/`](./render/) |
| **Docker + Caddy (VPS)** | Full ownership on a single Linux VPS (Hetzner, DigitalOcean, Vultr, Linode) | SQLite WAL (optional PostgreSQL 18 override included) | Automatic Let's Encrypt (HTTP/2 + HTTP/3) | ~$4–6/mo | [`docker-caddy/`](./docker-caddy/) |
| **Fly.io** | Fast global Firecracker MicroVM deployment with zero server maintenance | SQLite WAL on Fly Volume | Automatic Fly Edge TLS | ~$3–6/mo | [`fly/`](./fly/) |
| **Coolify** | Self-hosted PaaS dashboard with 1-paste Compose & auto-generated secrets | SQLite WAL (or Coolify Managed Postgres) | Automatic Traefik / Caddy TLS | Existing Coolify host | [`coolify/`](./coolify/) |
| **Railway** | Managed cloud UI with instant GHCR image deploys and attached volumes | SQLite WAL (or Railway Postgres) | Automatic Railway TLS | ~$5/mo usage-based | [`railway/`](./railway/) |
| **Bare-Metal Linux (`systemd` + Caddy)** | Direct release binary on Ubuntu 24.04+ / Debian 13+ with no Docker | SQLite WAL (or PostgreSQL) | Automatic Let's Encrypt via Caddy | ~$4–6/mo | [`systemd/`](./systemd/) |

> **Why HTTPS matters:** Mobile browsers require a secure (`https://`) origin for rear-camera access on TicketRS's door QR check-in scanner. Every template above terminates HTTPS automatically.

## Shared Runtime Contract

| Setting | Default | Notes |
| :--- | :--- | :--- |
| Image | `ghcr.io/l-howmun/ticketrs:latest` | Multi-arch (`amd64` + `arm64`); pin `:vX.Y.Z` in production |
| Container port | `8000` | `SERVER_HOST=0.0.0.0`; uses `SERVER_PORT`, falling back to `PORT` or `8000` |
| Health check | `GET /up` | Returns HTTP `200` once booted (bypasses host checks) |
| Persistent storage | `/app/storage/app` | Holds `ticketrs.sqlite` (WAL) and uploaded cover/bank-QR images under `/app/storage/app/private` |
| Embedded worker | `TICKET_EMBEDDED_WORKER=true` | Runs `queue:work` in-container for Durable Workflow seat holds & queued mail |
| Embedded scheduler | `TICKET_EMBEDDED_SCHEDULER=true` | Runs `schedule:work` in-container (`tickets:expire-holds`, `workflow:recover`, `workflow:prune`) |
| Auto-migrate | `TICKET_AUTO_MIGRATE=true` | Runs `./ticketrs migrate --force` before starting the HTTP server |
| Auto-seed | `TICKET_AUTO_SEED=false` | Runs `./ticketrs db:seed` on boot outside `production` (for ephemeral sandbox demos) |

## First Boot: Create Your Organizer & Admin Account

1. Open your deployed site and register your account at `/register`. Any registered account can create and manage its own events as an organizer.
2. Promote your account to site-wide **admin** (can manage all organizers' events, orders, and exports) using the built-in console command:

```bash
# Docker + Caddy VPS
docker compose exec ticketrs ./ticketrs users:make-admin you@example.com

# Fly.io
fly ssh console -C "/app/ticketrs users:make-admin you@example.com"

# Coolify / Railway (run in the container terminal / railway ssh)
./ticketrs users:make-admin you@example.com
```

3. **Single-club / private organization mode (optional):** Once your organizer account is created, set `TICKET_ALLOW_REGISTRATION=false` and restart the container to close public signups. You can still add organizers or recover passwords anytime via CLI:
   ```bash
   ./ticketrs users:create "Second Organizer" crew@example.com
   ./ticketrs users:reset-password you@example.com
   ```

## Generating Required Production Secrets

Every deployment requires two unique secrets:

```bash
# 1. APP_KEY (32-byte base64 key for AES-256-CBC cookies, sessions, and encrypted organizer keys)
echo "base64:$(openssl rand -base64 32)"

# 2. TICKET_SIGNING_SECRET (at least 32 random chars for HMAC-SHA256 QR ticket passes)
openssl rand -hex 32
```

Or generate a complete production `.env` automatically with [`setup.sh`](./setup.sh):

```bash
sh deploy/setup.sh --domain tickets.example.com
```

## Preflight Checks (`doctor`) & Zero-Downtime Backups (`db:backup`)

- **Verify readiness:** Run `./ticketrs doctor` (supports `--strict` to exit `1` on warnings and `--json` for automation) to check `APP_DEBUG`, `APP_KEY`, `TICKET_SIGNING_SECRET`, `APP_URL`, database connectivity & SQLite WAL mode, storage writability, mail transport, queue worker config, trusted proxies, and admin account presence.
- **Hot SQLite backup:** Run `./ticketrs db:backup` (or `./ticketrs db:backup /path/to/backup.sqlite --overwrite --json`) to snapshot a live SQLite database with `VACUUM INTO` without stopping traffic. For PostgreSQL, use `pg_dump "$DATABASE_URL" > ticketrs.sql`.

## Scaling Beyond a Single Container

Single-container SQLite WAL easily handles community events and mid-sized drops on a $5 VPS. When you need multiple web replicas or high-concurrency flash sales:

1. **Switch to PostgreSQL** (compiled into the binary out of the box):
   ```ini
   DB_CONNECTION=postgres
   DATABASE_URL=postgres://ticketrs:<password>@<host>:5432/ticketrs
   ```
2. **Disable embedded background processes on web containers:**
   ```ini
   TICKET_EMBEDDED_WORKER=false
   TICKET_EMBEDDED_SCHEDULER=false
   ```
   If you run multiple web replicas, also run `./ticketrs migrate --force` once per deploy (or keep `TICKET_AUTO_MIGRATE=true` on a single migration task and `false` on replicas).
3. **Configure shared object storage for uploaded media** (cover images, payment QRs, and manual QR receipts) when running multiple web hosts or containers that do not share a volume:
   ```ini
   FILESYSTEM_DISK=s3
   AWS_ACCESS_KEY_ID=<key>
   AWS_SECRET_ACCESS_KEY=<secret>
   AWS_DEFAULT_REGION=auto
   AWS_BUCKET=<bucket-name>
   AWS_ENDPOINT=https://<account-id>.r2.cloudflarestorage.com
   AWS_USE_PATH_STYLE_ENDPOINT=false
   ```
4. **Run dedicated worker and scheduler containers** using the same image and environment (with `TICKET_AUTO_MIGRATE=false`, `TICKET_EMBEDDED_WORKER=false`, `TICKET_EMBEDDED_SCHEDULER=false`):
   - **Queue worker(s)** (can scale horizontally): `./ticketrs queue:work`
   - **Scheduler** (run exactly 1 replica): `./ticketrs schedule:work`

See [`docker-caddy/docker-compose.postgres.yml`](./docker-caddy/docker-compose.postgres.yml) for a ready-to-use PostgreSQL 18 + dedicated worker + dedicated scheduler stack.
