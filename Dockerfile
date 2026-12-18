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
FROM rust:latest AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock build.rs ./
COPY database ./database
COPY src ./src
RUN cargo build --release

# Stage 3: Minimal non-root production runtime
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system ticketrs \
    && useradd --system --gid ticketrs --home-dir /app --shell /usr/sbin/nologin ticketrs

WORKDIR /app

COPY --from=builder /app/target/release/ticketrs ./ticketrs
COPY --from=frontend /app/public ./public
COPY resources/views ./resources/views
RUN mkdir -p storage/app storage/logs \
    && chown -R ticketrs:ticketrs /app

USER ticketrs

ENV APP_NAME=TicketRS
ENV APP_ENV=production
ENV APP_DEBUG=false
ENV SERVER_HOST=0.0.0.0
ENV SERVER_PORT=8000
ENV DB_CONNECTION=sqlite
ENV DATABASE_URL=sqlite://storage/app/ticketrs.sqlite?mode=rwc&journal_mode=wal&synchronous=normal&busy_timeout=5000

EXPOSE 8000

CMD ["sh", "-c", "./ticketrs migrate --force && ./ticketrs"]
