# TicketRS Roadmap

TicketRS is a single-binary, self-hostable open-source event ticketing and mobile QR check-in platform built with **Laravel Rust**, **Inertia.js v3 (React + TypeScript + Tailwind v4)**, and **SQLite WAL / PostgreSQL**.

This roadmap tracks milestones toward a rock-solid `v1.0` open-source release. We intentionally avoid fixed calendar dates and focus on shipping complete, well-tested increments.

---

## Shipped (Foundation)

- **Zero-Oversell Seat Reservations:** Atomic SQL inventory decrements paired with Laravel Rust Durable Workflows (`HoldReservation`) for automatic hold expiry.
- **First-Class Free RSVP & Manual QR Payments:** Instant signed QR passes for free events, plus manual DuitNow / PayNow / PromptPay bank-transfer mode with 1-tap organizer approvals.
- **Mobile-First Door QR Scanner:** Rear-camera portrait scanner with constant-time HMAC-SHA256 (`TK1.*`) verification, atomic single-entry lock, Name Lookup fallback, and 24-hour signed zero-login volunteer URLs.
- **Organizer Auth & Policies:** Email/password + Google, GitHub, and Microsoft OAuth social login, encrypted per-organizer gateway secrets, `EventPolicy` ownership isolation, 1-click event duplication, and CSV attendee export.
- **Self-Hosting Ready:** Single-binary Rust + SQLite WAL (or PostgreSQL), white-label `.env` configuration, Tailwind v4 design tokens (`DESIGN.md`), and a `k6` flash-sale load test.

---

## Shipped — `v0.5` (Weekend-Ready)

Everything an organizer needs to confidently run a real event this weekend:

- [x] **Event Scheduling, Editing & Dynamic Tiers** ([#8](https://github.com/l-howmun/ticketrs/issues/8)): Real date/time + optional end time & timezone picker, full event edit/update, Draft vs. Published toggle, safe event deletion, and dynamic N ticket tiers with safe capacity guards.
- [x] **Cover Images, Social Previews & Manual QR Uploads** ([#9](https://github.com/l-howmun/ticketrs/issues/9)): Event cover banners with OpenGraph (`og:image`, `og:title`, `og:description`) metadata for WhatsApp/Telegram/X sharing, plus DuitNow / PayNow / bank QR image uploads shown directly at checkout.
- [x] **Confirmation Emails, Calendar Invites & Ticket Recovery** ([#10](https://github.com/l-howmun/ticketrs/issues/10)): Automatic confirmation email with QR pass link + `.ics` calendar attachment on order completion, plus a rate-limited *"Resend my ticket"* recovery page.
- [x] **Real Stripe Checkout Integration** ([#11](https://github.com/l-howmun/ticketrs/issues/11)): End-to-end Stripe Checkout Session redirects and verified `Stripe-Signature` webhooks alongside idempotent receipt deduplication.

---

## Shipped — `v1.0` (Public Launch — Zero-Friction Self-Hosting)

Making TicketRS effortless to evaluate, deploy, and share:

- [x] **Pre-Built Container Images & Releases** ([#12](https://github.com/l-howmun/ticketrs/issues/12)): Multi-arch GHCR Docker images (`ghcr.io/l-howmun/ticketrs`) and precompiled release binaries so a $5 VPS starts in seconds without compiling Rust.
- [x] **Single-Container Default** ([#13](https://github.com/l-howmun/ticketrs/issues/13)): Optional in-process background hold/queue runner so hobbyist self-hosters can run one container cleanly.
- [x] **Brand Identity & Docs Refresh** ([#14](https://github.com/l-howmun/ticketrs/issues/14)): SVG logo, GitHub social preview card, live public demo instance, screenshots & QR scanner GIF, and a clear comparison guide in `README.md`.
- [x] **One-Click Deploy Templates** ([#15](https://github.com/l-howmun/ticketrs/issues/15)): Ready-to-use templates for Docker Compose, Coolify, Fly.io, and Railway.

---

## Shipped — `v1.1` (Organizer Operations & Conversion)

Day-to-day organizer workflows that turn first-time testers into recurring event hosts:

- [x] **Order Voiding, Comp Tickets, Manual QR Receipts & Password Reset** ([#27](https://github.com/l-howmun/ticketrs/issues/27)): Void paid orders (atomic seat release + QR invalidation), issue speaker/VIP comp passes from `/dashboard`, attach transfer references/receipts on `manual_qr` orders, and add rate-limited organizer password reset emails.
- [x] **Promo & Early-Bird Discount Codes** ([#28](https://github.com/l-howmun/ticketrs/issues/28)): Percentage, fixed-amount, and 100% comp codes with optional tier scoping, atomic redemption limits, and expiry timestamps.
- [x] **Custom Attendee Registration Questions** ([#29](https://github.com/l-howmun/ticketrs/issues/29)): Configurable per-event fields (`text`, `select`, `checkbox`) validated at checkout, displayed in `/dashboard`, and included in formula-safe `attendees.csv` exports.
- [x] **Sold-Out Waitlist & Queued Attendee Broadcasts** ([#30](https://github.com/l-howmun/ticketrs/issues/30)): Waitlist signup & notifications when seats reopen, plus a queued *"Message Paid Attendees"* broadcast composer dispatched via the embedded worker.

---

## Exploring (Post-`v1.1`)

Ideas under consideration based on community feedback:

- **Offline-Resilient Door Scanner (PWA):** Local signed-hash caching and background check-in sync for venues with poor mobile reception.
- **Organizer Profile Pages (`/o/{handle}`) & Hub Moderation:** Public organizer brand pages and optional admin approval gate for multi-organizer community hubs (keeping BYO direct payments).
- **Additional Local Payment Rails:** Native Checkout redirects for ToyyibPay, Billplz, and other regional gateways.

---

## Non-Goals

To keep TicketRS fast, maintainable, and easy to self-host, we are intentionally **not** building:

- **A consumer social network or Meetup-style discovery marketplace** (social graphs, messaging, reviews, or algorithmic feeds).
- **Platform escrow or split-payout money transmission** (organizers connect their own payment accounts directly via BYO payments).
- **Heavy enterprise ERP / complex reserved stadium seat-map builders** that bloat the single-binary footprint.

---

Have a feature request or want to help build something on this list? Open an issue or join the discussion on GitHub.
