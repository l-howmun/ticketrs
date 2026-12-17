export interface AuthUser {
    id: number;
    name: string;
    email: string;
    avatar: string | null;
    is_admin: boolean;
    provider: string | null;
}

export interface SiteConfig {
    name: string;
    tagline: string;
    defaultCurrency: string;
    defaultLocale: string;
    defaultTimezone: string;
    allowRegistration: boolean;
    sandboxEnabled: boolean;
    socialProviders: string[];
}

export interface SharedPageProps {
    [key: string]: unknown;
    name?: string;
    status?: string | null;
    auth?: {
        user: AuthUser | null;
    };
    site?: SiteConfig;
}

export interface EventCard {
    id: number;
    title: string;
    slug: string;
    description: string;
    venue: string;
    city: string;
    starts_at: string;
    currency: string;
    organizer_name: string;
    is_free: boolean;
    payment_provider: string;
    min_price_sen: number;
    total_capacity: number;
    total_remaining: number;
    tiers_count: number;
}

export interface EventRecord {
    id: number;
    user_id: number | null;
    title: string;
    slug: string;
    description: string;
    venue: string;
    city: string;
    starts_at: string;
    currency: string;
    organizer_name: string;
    is_free: boolean;
    payment_provider: string;
    payment_reference: string | null;
    payment_instructions: string | null;
    published: boolean;
}

export interface TicketTier {
    id: number;
    event_id: number;
    name: string;
    description: string | null;
    price_sen: number;
    capacity: number;
    remaining: number;
    max_per_order: number;
    sort_order: number;
}

export type OrderStatus = 'pending' | 'paid' | 'expired' | 'cancelled';

export interface OrderRecord {
    id: number;
    reference: string;
    event_id: number;
    ticket_tier_id: number;
    buyer_name: string;
    buyer_email: string;
    quantity: number;
    unit_price_sen: number;
    total_sen: number;
    status: OrderStatus;
    hold_expires_at: string;
    paid_at: string | null;
    payment_provider: string | null;
    payment_ref: string | null;
    workflow_run_id: string | null;
}

export interface TicketRecord {
    id: number;
    code: string;
    order_id: number;
    event_id: number;
    ticket_tier_id: number;
    attendee_name: string;
    attendee_email: string;
    qr_payload: string;
    checked_in_at: string | null;
}

export interface ScannerAttendee {
    code: string;
    attendee_name: string;
    attendee_email: string;
    tier_name: string;
    checked_in_at: string | null;
}

export type CheckInResponse =
    | {
          outcome: 'admitted';
          code: string;
          attendee_name: string;
          attendee_email: string;
          tier_name: string;
          checked_in_at: string;
      }
    | {
          outcome: 'already_checked_in';
          code: string;
          attendee_name: string;
          tier_name: string;
          checked_in_at: string;
      }
    | {
          outcome: 'invalid_signature';
          reason: string;
      }
    | {
          outcome: 'wrong_event';
          reason: string;
      }
    | {
          outcome: 'not_found';
          reason: string;
      };

export function formatMoney(amountMinor: number, currency = 'MYR', locale = 'en-MY'): string {
    if (amountMinor === 0) {
        return 'FREE';
    }

    const major = amountMinor / 100;
    try {
        return new Intl.NumberFormat(locale, {
            style: 'currency',
            currency: currency || 'MYR',
            minimumFractionDigits: Number.isInteger(major) ? 0 : 2,
            maximumFractionDigits: 2,
        }).format(major);
    } catch {
        return `${currency} ${major.toFixed(2)}`;
    }
}

export function formatEventDate(iso: string, locale = 'en-MY'): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) {
        return iso;
    }

    return new Intl.DateTimeFormat(locale, {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
        year: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
    }).format(parsed);
}
