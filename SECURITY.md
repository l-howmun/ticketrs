# Security Policy

## Supported Versions

Security fixes are applied to the latest `0.x` release on the `main` branch.

| Version | Supported |
| :--- | :---: |
| `0.1.x` / `main` | Yes |

## Reporting a Vulnerability

**Please do not report security vulnerabilities through public GitHub issues or discussions.**

Instead, use **GitHub Private Vulnerability Reporting**:

1. Go to the **Security** tab of `l-howmun/ticketrs`.
2. Click **Report a vulnerability** (`https://github.com/l-howmun/ticketrs/security/advisories/new`).
3. Include a clear description, affected endpoint/file, reproduction steps, and potential impact.

You can expect an acknowledgement within **72 hours** and regular status updates until a fix is released and coordinated disclosure is agreed upon.

## Self-Hosting Security Checklist

When deploying TicketRS in production:

* Set `APP_ENV=production` and `APP_DEBUG=false`.
* Generate unique, cryptographically random values for `APP_KEY` and `TICKET_SIGNING_SECRET` (at least 32 characters). Never reuse example or development values.
* Keep `TICKET_ENABLE_SANDBOX_PAYMENTS=false` (it is also blocked automatically in production).
* Set `TICKET_WEBHOOK_SECRET` (or configure per-organizer encrypted gateway secrets) before accepting automated payment webhooks.
* Serve behind HTTPS (e.g., Caddy or reverse proxy with TLS) to protect sessions, signed URLs, and mobile rear-camera QR scanning.
* Set `TICKET_ALLOW_REGISTRATION=false` after creating your admin account for single-organization deployments.
