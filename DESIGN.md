# TicketRS Design System

TicketRS uses a **token-driven micro design system** built directly on **Tailwind CSS v4 (`@theme`)** and a small set of zero-dependency React primitives in `resources/js/components/ui/`.

The goal is simple: every page should feel like one cohesive, fast, self-hostable ticketing product — without pulling in heavy component frameworks or fighting Tailwind.

---

## 1. Design Principles

1. **Tactile Box-Office Utility:** Dark-first, high-contrast surfaces built for speed and legibility—whether browsing events on a laptop, approving manual transfers on a phone, or scanning QR passes at a dimly lit venue door.
2. **One Clear Primary Action:** Each view or card has at most one solid brand (`primary`) button. Supporting actions use `secondary`, `subtle`, or `ghost` so users never guess what to click.
3. **Precision Typography:** Humanist sans (`Instrument Sans`) for UI copy paired with monospace (`JetBrains Mono`) and `tabular-nums` for prices, ticket codes, capacity counters, webhook URLs, and live hold countdowns.
4. **White-Label Ready:** All brand accents flow through CSS custom properties (`--color-brand*`) in `resources/css/app.css`, allowing self-hosters to re-skin their instance from one place.

---

## 2. Three Interface Modes

| Mode | Routes | Layout & Density |
| :--- | :--- | :--- |
| **Public Box-Office** | `/`, `/events/{slug}`, `/orders/{ref}` | Expressive hero/event headers, clean card grid, sticky checkout panel, perforated physical-style QR passes with print support (`@media print`). |
| **Organizer Console** | `/dashboard`, `/dashboard/events/{slug}`, `/events/create`, `/login`, `/register` | Compact operational hierarchy, scannable KPIs, prominent amber callouts for pending manual approvals, predictable form rhythm. |
| **Door Scanner** | `/events/{slug}/scanner` | Dedicated `100dvh` mobile-first utility shell (no global nav chrome), `>= 44px` thumb targets, unmistakable full-width semantic scan banners. |

---

## 3. Color Tokens (`resources/css/app.css`)

Always use semantic tokens instead of raw `zinc-*` / `emerald-*` utilities in new UI code.

### Surfaces & Borders
| Token | Value | Usage |
| :--- | :--- | :--- |
| `canvas` | `#09090b` | Root page background |
| `surface` | `#121215` | Default cards, panels, list rows |
| `surface-elevated` | `#18181b` | Sticky checkout, secondary buttons, popovers, active chrome |
| `surface-inset` | `#0c0c0f` | Form inputs, nested summaries, webhook/code boxes |
| `line` | `#27272a` | Structural borders & horizontal dividers |
| `line-strong` | `#3f3f46` | Input borders, secondary button borders, card hover borders |

### Typography Ink
| Token | Value | Usage |
| :--- | :--- | :--- |
| `ink` | `#fafafa` | Headings, primary values, active text |
| `ink-secondary` | `#d4d4d8` | Body copy, form labels |
| `ink-muted` | `#a1a1aa` | Descriptions, metadata, secondary links |
| `ink-subtle` | `#71717a` | Overlines, timestamps, placeholders, tertiary captions |

### Brand Accent (Default: Emerald)
| Token | Value | Usage |
| :--- | :--- | :--- |
| `brand` | `#10b981` | Primary CTAs, active tabs, progress bars, Inertia progress indicator |
| `brand-hover` | `#34d399` | Primary CTA hover |
| `brand-text` | `#34d399` | High-contrast accent text & prices on dark surfaces |
| `brand-soft` | `#6ee7b7` | Accent text inside tinted `bg-brand/10` pills and callouts |
| `brand-ink` | `#09090b` | Foreground text on solid `bg-brand` surfaces |

### Semantic States
| State | Base / Soft / Text | Usage |
| :--- | :--- | :--- |
| **Success** | `success` / `success-soft` / `success-text` | Paid orders, valid passes, admitted scans, flash toasts |
| **Warning** | `warning` / `warning-soft` / `warning-text` | 10-minute seat hold, pending manual approvals, already-scanned alerts |
| **Danger** | `danger` / `danger-soft` / `danger-text` | Sold out, expired/cancelled orders, denied scans, validation errors |
| **Info** | `info` / `info-soft` | Free RSVP tags & informational badges |

---

## 4. Typography & Numeric Rules

* **UI Sans:** `Instrument Sans` (`--font-sans`) — weights `400`, `500`, `600`, `700`.
* **Monospace:** `JetBrains Mono` (`--font-mono`) — weights `400`, `500`, `600`.
* **Scale:**
  * Hero Display: `text-3xl sm:text-5xl font-semibold tracking-tight`
  * Page Title (`h1`): `text-2xl sm:text-3xl font-semibold tracking-tight`
  * Section Label (`SectionLabel`): `text-xs font-semibold uppercase tracking-wider text-ink-muted`
  * Card Title: `text-base sm:text-lg font-semibold leading-snug`
  * Body / Form Controls: `text-sm`
  * Metadata / Helper Text: `text-xs`
* **Tabular Figures:** Apply `tabular-nums` to all prices, countdown timers, inventory ratios (`remaining / capacity`), percentages, and KPI figures so live updates never jitter horizontally.

---

## 5. Geometry, Spacing & Accessibility

* **Border Radii (3 strict tiers):**
  * Controls (buttons, inputs, compact chips): `rounded-xl` (`rounded-lg` for `sm` / `xs` compact controls)
  * Cards, panels, alerts, ticket passes: `rounded-2xl`
  * Hero banner & signature featured containers: `rounded-3xl`
* **Focus States:** Every interactive control uses `focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas`.
* **Native Dark Controls & Scrollbars:** `:root { color-scheme: dark; accent-color: var(--color-brand); }` plus `scrollbar-color` (with WebKit fallback), `:autofill` dark styling, `@media (prefers-contrast: more)`, and `@media (forced-colors: active)` ensure native browser UI matches TicketRS across OSes and contrast modes.
* **Touch Targets:** Primary actions and mobile scanner controls maintain `>= 40–44px` height (`py-2.5` or `py-3`).

---

## 6. Component Primitives

### Core UI (`resources/js/components/ui/`)
| Component | Purpose |
| :--- | :--- |
| `Button`, `ButtonLink`, `ButtonAnchor` | Standardized actions across `<button>`, Inertia `<Link>`, and `<a>`. Variants: `primary`, `secondary`, `subtle`, `brand-outline`, `ghost`, `danger`, `danger-ghost`. Sizes: `xs`, `sm`, `md`, `lg`, `icon`. |
| `Card`, `SectionLabel` | Consistent surface containers (`default`, `elevated`, `inset`, `hero`, `dashed`) and uppercase section headings. |
| `Badge` | Compact pill labels with semantic tones (`neutral`, `brand`, `success`, `warning`, `danger`, `info`) and optional `mono` styling. |
| `Banner` | Unified feedback component for flash toasts, session notices, hold countdown containers, expired states, and high-emphasis scanner results. |
| `Field`, `Input`, `PasswordInput`, `FileInput`, `Textarea`, `Select` | Standardized form controls with automatic `useId()` label/hint/error/`aria-invalid` linkage, accessible password visibility toggle, file upload control, and focus-visible ring. |
| `CopyButton` | Accessible clipboard copy button with legacy `execCommand` fallback, non-disabled visual feedback, and polite live-region announcements. |
| `ConfirmDialog` | Native `<dialog>` confirmation modal with modal top-layer rendering, `closedby="any"` light dismiss, scroll containment, safe-action `autoFocus`, and reduced-motion-safe animation. |
| `StatCard` | Metric/KPI tile with uppercase label and `font-mono tabular-nums` value. |
| `EmptyState` | Centered dashed-border placeholder with icon, title, copy, and optional action. |

### Domain Components (`resources/js/components/`)
| Component | Purpose |
| :--- | :--- |
| `QrCode` | Generates crisp QR data URLs inside a high-contrast white quiet zone for fast phone scanning. |
| `TicketPass` | Perforated ticket-stub pass card with pass header, QR code, event/attendee metadata, token copy action, and print-clean layout. |
| `OrderStatusBadge` | Consistent status badge mapping for `paid`, `pending`, `expired`, and `cancelled` orders. |

---

## 7. Re-Branding a Self-Hosted Instance

To customize TicketRS's accent color for your own club or community, override the brand tokens in `resources/css/app.css`:

```css
@theme {
    --color-brand: #f59e0b;       /* Primary CTA fill */
    --color-brand-hover: #fbbf24; /* Hover fill */
    --color-brand-text: #fbbf24;  /* Accent text on dark surfaces */
    --color-brand-soft: #fde68a;  /* Text on tinted brand pills */
    --color-brand-ink: #09090b;   /* Text on solid brand buttons */
}
```

Ensure `--color-brand-ink` maintains at least **4.5:1 WCAG AA contrast** against `--color-brand` (use `#ffffff` for deeper accents like indigo/violet/crimson, or `#09090b` for bright accents like emerald/amber/cyan).
