# Contributing to TicketRS

Thanks for your interest in improving **TicketRS**!

## Local Development Setup

Prerequisites:

- **Rust >= 1.99** (with `rustfmt` and `clippy`)
- **Node.js >= 24**

```bash
npm ci
npm run build
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
cargo run -- db:seed
npm run dev
```

Demo organizer login after `db:seed`: `organizer@ticketrs.my` / `password`.

## Verification Commands

Run these checks before opening a pull request:

```bash
# Rust formatting, lint, and tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Frontend types, lint/format, and production build
npm run types:check
npm run check
npm run build
```

## Guidelines

- **Follow `AGENTS.md` and `DESIGN.md`:** keep handlers lean and resource-oriented, compose UI from `resources/js/components/ui/` with semantic Tailwind v4 tokens, and keep at most one `primary` CTA per view or section.
- **Test real behavior:** add focused `#[laravel::test]` feature or unit tests under `tests/` using subsystem fakes (`mail::fake`, `queue::fake`, `client::fake`, `workflow::fake`).
- **Keep PRs focused:** one logical change or bug fix per pull request, with clear notes on any new `.env` variables or migrations.
- **Security issues:** please report vulnerabilities privately via GitHub Security Advisories — see [`SECURITY.md`](./SECURITY.md).
