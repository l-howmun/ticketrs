# Deploy TicketRS with Docker + Caddy (VPS)

Run TicketRS on any **$5/month Linux VPS** (1 vCPU, 512 MB–1 GB RAM) with automatic Let's Encrypt HTTPS, HTTP/3, SQLite WAL persistence, and embedded background workers.

## Prerequisites

- A Linux VPS with Docker and Docker Compose v2 installed (`docker compose version`)
- A domain name (e.g., `tickets.example.com`) with an `A` (and/or `AAAA`) DNS record pointing to your VPS IP
- Ports `80/tcp`, `443/tcp`, and `443/udp` open in your firewall

## 60-Second Setup

1. **Copy this folder to your VPS** (for example `/opt/ticketrs`):

```bash
mkdir -p /opt/ticketrs && cd /opt/ticketrs
# Copy docker-compose.yml, Caddyfile, and .env.example (and optionally docker-compose.postgres.yml)
cp .env.example .env
```

2. **Generate your secrets and configure your domain in `.env`:**

Fastest option using [`deploy/setup.sh`](../setup.sh):

```bash
sh ../setup.sh --domain tickets.example.com
```

Or generate them manually:

```bash
APP_KEY="base64:$(openssl rand -base64 32)"
SIGNING_SECRET="$(openssl rand -hex 32)"

echo "APP_KEY=${APP_KEY}"
echo "TICKET_SIGNING_SECRET=${SIGNING_SECRET}"
```

Edit `.env` and fill in `DOMAIN`, `APP_URL`, `APP_KEY`, and `TICKET_SIGNING_SECRET`. For production, pin `TICKETRS_IMAGE` to a release tag (such as `ghcr.io/l-howmun/ticketrs:v1.6.0`).

3. **Start the stack and verify readiness:**

```bash
docker compose up -d
docker compose logs -f ticketrs
docker compose exec ticketrs ./ticketrs doctor
```

Caddy automatically obtains a Let's Encrypt TLS certificate for `DOMAIN` once TicketRS passes its `/up` health check. Visit `https://tickets.example.com`. Pass `--strict` to `doctor` once SMTP/mail is configured to fail on any warnings.

4. **Create your organizer & admin account:**

Register your account at `https://tickets.example.com/register`, then promote it to admin:

```bash
docker compose exec ticketrs ./ticketrs users:make-admin you@example.com
```

If you are self-hosting for a single club or organization, set `TICKET_ALLOW_REGISTRATION=false` in `.env` and recreate the container (`docker compose up -d`).

## Backing Up & Restoring SQLite

All persistent data (the SQLite WAL database `/app/storage/app/ticketrs.sqlite` plus uploaded cover and bank-QR images under `/app/storage/app/private`) lives in the `ticketrs_data` Docker volume.

### Zero-downtime hot SQLite backup (recommended)

`db:backup` uses SQLite's `VACUUM INTO` to create a consistent snapshot while TicketRS stays online:

```bash
docker compose exec ticketrs ./ticketrs db:backup
# Or write to a specific path inside the mounted volume:
docker compose exec ticketrs ./ticketrs db:backup /app/storage/app/backups/latest.sqlite --overwrite
```

### Full volume backup (database + uploaded images)

```bash
docker compose stop ticketrs
docker run --rm \
  -v "$(docker compose config --format json | jq -r '.name')_ticketrs_data:/data:ro" \
  -v "$PWD/backups:/backups" \
  alpine tar czf "/backups/ticketrs-$(date +%Y%m%d-%H%M%S).tar.gz" -C /data .
docker compose start ticketrs
```

### Restore from backup

```bash
docker compose stop ticketrs
docker run --rm \
  -v "$(docker compose config --format json | jq -r '.name')_ticketrs_data:/data" \
  -v "$PWD/backups:/backups:ro" \
  alpine sh -c 'rm -rf /data/* && tar xzf /backups/<backup-file>.tar.gz -C /data'
docker compose start ticketrs
```

## Updating TicketRS

Update `TICKETRS_IMAGE` in `.env` to the new release tag, then pull and restart:

```bash
docker compose pull ticketrs
docker compose up -d
```

Database migrations run automatically on startup (`TICKET_AUTO_MIGRATE=true`).

## High-Concurrency Mode (PostgreSQL 18 + Dedicated Workers)

For flash sales or horizontal scaling, layer [`docker-compose.postgres.yml`](./docker-compose.postgres.yml) on top of `docker-compose.yml`. It adds PostgreSQL 18, disables the embedded worker/scheduler on the web container, and runs dedicated `worker` (`./ticketrs queue:work`) and `scheduler` (`./ticketrs schedule:work`) services.

1. Set `POSTGRES_PASSWORD` (e.g., `openssl rand -hex 24`) in `.env`.
2. Start the combined stack:

```bash
docker compose -f docker-compose.yml -f docker-compose.postgres.yml up -d
```

To scale queue workers during a major drop:

```bash
docker compose -f docker-compose.yml -f docker-compose.postgres.yml up -d --scale worker=3
```

Keep `scheduler` at **1 replica**.
