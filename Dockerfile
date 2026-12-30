# Multi-stage Dockerfile for TicketRS (works on bare Docker, Coolify, and Fly.io Firecracker MicroVMs)

# Stage 1: Build Inertia + React + Tailwind v4 frontend assets
FROM node:24-slim AS frontend
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY resources ./resources
COPY tsconfig.json vite.config.ts ./
RUN npm run build

# Stage 2: Compile the single release Laravel Rust binary
# Pinned to Debian Trixie so glibc matches the `debian:trixie-slim` runtime stage.
FROM rust:1.100-trixie AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock build.rs ./
COPY database ./database
COPY src ./src
RUN cargo build --release

# Stage 3: Minimal non-root production runtime
FROM debian:trixie-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl fonts-dejavu-core \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system ticketrs \
    && useradd --system --gid ticketrs --home-dir /app --shell /usr/sbin/nologin ticketrs

WORKDIR /app

COPY --from=builder /app/target/release/ticketrs ./ticketrs
COPY public ./public
COPY --from=frontend /app/public/build ./public/build
COPY resources/views ./resources/views
COPY lang ./lang
COPY docker-entrypoint.sh ./docker-entrypoint.sh
RUN chmod 0755 ./docker-entrypoint.sh \
    && mkdir -p storage/app storage/logs \
    && chown -R ticketrs:ticketrs /app

USER ticketrs

ENV APP_NAME=TicketRS
ENV APP_ENV=production
ENV APP_DEBUG=false
ENV SERVER_HOST=0.0.0.0
ENV DB_CONNECTION=sqlite
ENV DATABASE_URL=sqlite://storage/app/ticketrs.sqlite?mode=rwc&journal_mode=wal&synchronous=normal&busy_timeout=5000
ENV QUEUE_CONNECTION=database
ENV SESSION_DRIVER=database
ENV CACHE_STORE=database
ENV TICKET_EMBEDDED_WORKER=true
ENV TICKET_EMBEDDED_SCHEDULER=true
ENV TICKET_AUTO_MIGRATE=true
ENV TICKET_AUTO_SEED=false

EXPOSE 8000

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -fsS "http://127.0.0.1:${SERVER_PORT:-${PORT:-8000}}/up" >/dev/null || exit 1

ENTRYPOINT ["./docker-entrypoint.sh"]
CMD ["serve"]
