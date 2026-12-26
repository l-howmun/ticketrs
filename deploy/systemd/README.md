# Deploying TicketRS on Bare-Metal Linux (`systemd` + Caddy)

Run the prebuilt TicketRS release binary directly on **Ubuntu 24.04+** or **Debian 13+** (`x86_64` or `arm64`, `glibc >= 2.39`) with zero Docker overhead. For older Linux distributions, use [`deploy/docker-caddy/`](../docker-caddy/) instead.

## 1. Create a Dedicated User & Install the Release Binary

```bash
sudo useradd --system --home-dir /opt/ticketrs --shell /usr/sbin/nologin ticketrs
sudo mkdir -p /opt/ticketrs/storage/app /opt/ticketrs/storage/logs

# Download and extract the latest release archive from GitHub Releases
# (replace arch with x86_64 or aarch64 as appropriate)
sudo tar -xzf ticketrs-*-linux-*.tar.gz -C /opt/ticketrs --strip-components=1
sudo chown -R ticketrs:ticketrs /opt/ticketrs
```

## 2. Generate `.env` and Run Migrations

Use [`deploy/setup.sh`](../setup.sh) to generate strong random secrets (`APP_KEY` and `TICKET_SIGNING_SECRET`) without manual `openssl` copy-pasting:

```bash
sudo -u ticketrs sh /opt/ticketrs/deploy/setup.sh \
  --output /opt/ticketrs/.env \
  --domain tickets.example.com
```

Edit `/opt/ticketrs/.env` if you want to configure SMTP/Resend mail, Stripe/ToyyibPay/Billplz credentials, or OAuth social login. Then run migrations, verify readiness, and create your admin account:

```bash
sudo -u ticketrs sh -c 'cd /opt/ticketrs && ./ticketrs migrate --force'
sudo -u ticketrs sh -c 'cd /opt/ticketrs && ./ticketrs doctor --strict'
sudo -u ticketrs sh -c 'cd /opt/ticketrs && ./ticketrs users:create "Admin" admin@example.com --admin'
```

> Tip: `doctor` warns if `MAIL_MAILER=log` or `TRUSTED_PROXIES` is unset; omit `--strict` during initial bring-up if you haven't wired SMTP yet.

## 3. Enable the `systemd` Service

```bash
sudo cp /opt/ticketrs/deploy/systemd/ticketrs.service /etc/systemd/system/ticketrs.service
sudo systemctl daemon-reload
sudo systemctl enable --now ticketrs
sudo systemctl status ticketrs
```

TicketRS starts on `127.0.0.1:8000` (set `SERVER_HOST=127.0.0.1` in `.env` if you only want local proxy access) with its embedded queue worker and scheduler running inside the service.

## 4. Configure Caddy for Automatic HTTPS

Replace `tickets.example.com` in [`Caddyfile`](./Caddyfile) with your real domain (with DNS A/AAAA pointing to this VPS), copy it into `/etc/caddy/Caddyfile`, and reload Caddy:

```bash
sudo cp /opt/ticketrs/deploy/systemd/Caddyfile /etc/caddy/Caddyfile
sudo systemctl reload caddy
```

## 5. Zero-Downtime SQLite Hot Backups (Cron)

TicketRS includes `db:backup`, which uses SQLite's `VACUUM INTO` to write a consistent snapshot while the server keeps handling live traffic:

```cron
# /etc/cron.d/ticketrs-backup — nightly 03:00 hot SQLite backup (keeps 14 days)
0 3 * * * ticketrs cd /opt/ticketrs && ./ticketrs db:backup && find storage/app/backups -name 'ticketrs-*.sqlite' -mtime +14 -delete
```

Also back up uploaded cover and payment-QR images in `/opt/ticketrs/storage/app/private` if you use local disk storage (`FILESYSTEM_DISK=local`).
