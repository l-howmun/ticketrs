---
name: ticketrs-design-system
description: Applies the TicketRS micro design system, Tailwind v4 semantic tokens, and shared UI primitives when building or updating frontend pages and components. Use for any UI styling, layout, form, badge, banner, card, button, or ticket-pass work in TicketRS.
---

# TicketRS Design System

Read `DESIGN.md` at the repository root before creating or modifying frontend UI. This skill complements Laravel Rust's built-in `inertia-frontend` skill with TicketRS-specific visual and component conventions.

## Key Files

- `DESIGN.md` — Canonical specification (tokens, typography, radii, action hierarchy, and re-branding guide).
- `resources/css/app.css` — Tailwind CSS v4 `@theme` semantic tokens, dark `color-scheme`, and `@media print` pass rules.
- `resources/views/app.html` — `Instrument Sans` + `JetBrains Mono` fonts and dark root defaults.
- `resources/js/components/ui/` — Shared primitives exported from `resources/js/components/ui/index.ts`:
  - `Button`, `ButtonLink`, `ButtonAnchor`, `buttonClasses`
  - `Card`, `SectionLabel`
  - `Badge`
  - `Banner`
  - `Field`, `Input`, `Textarea`, `Select`, `controlClasses`
  - `StatCard`
  - `EmptyState`
  - `cn`
- `resources/js/components/` — Domain components (`QrCode`, `TicketPass`, `OrderStatusBadge`).

## Rules

- **Semantic tokens only:** Use `bg-canvas`, `bg-surface`, `bg-surface-elevated`, `bg-surface-inset`, `border-line`, `border-line-strong`, `text-ink`, `text-ink-secondary`, `text-ink-muted`, `text-ink-subtle`, `brand*`, `success*`, `warning*`, `danger*`, and `info*` rather than raw `zinc-*` or `emerald-*` utilities.
- **Reuse primitives:** Compose pages from `resources/js/components/ui/` instead of duplicating button, card, form-field, badge, stat, or alert markup. Add a new primitive only when a pattern repeats across multiple pages.
- **Action hierarchy:** Keep at most one `primary` CTA per view or card section. Use `secondary` for supporting actions, `brand-outline` for live scanner/utility highlights, `subtle` / `ghost` for quiet actions, and `danger` / `danger-ghost` for destructive actions.
- **Typography & numerals:** Always apply `font-mono tabular-nums` to prices, ticket/order codes, capacity ratios, percentages, KPI counters, and countdown timers.
- **Accessibility & print:** Preserve `focus-visible` rings on interactive controls, `>= 44px` touch targets in the mobile door scanner, and `.print-hide` / `.ticket-pass` classes on printable ticket views.
- **Brand spelling:** Always spell the product **TicketRS** (`ticketrs` in identifiers and paths).

## Verification

After any UI change, run:

```sh
npm run types:check
npm run check
npm run build
```
