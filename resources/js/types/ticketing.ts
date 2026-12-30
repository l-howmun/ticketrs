export interface AuthUser {
    id: number;
    name: string;
    email: string;
    avatar: string | null;
    is_admin: boolean;
    provider: string | null;
    organizer_handle?: string | null;
    is_approved_organizer?: boolean;
    can_publish_events?: boolean;
}

export interface CustomDomainConfig {
    host: string;
    organizerName: string;
    organizerHandle: string;
    brandColor: string | null;
}

export interface SiteConfig {
    name: string;
    tagline: string;
    defaultCurrency: string;
    defaultLocale: string;
    defaultTimezone: string;
    defaultCity: string;
    brandColor: string | null;
    showPoweredBy: boolean;
    allowRegistration: boolean;
    requireOrganizerApproval?: boolean;
    sandboxEnabled: boolean;
    socialProviders: string[];
    customDomain?: CustomDomainConfig | null;
}

export interface LocaleOption {
    code: string;
    label: string;
}

export interface I18nProps {
    locale: string;
    htmlLang: string;
    intlLocale: string;
    availableLocales: LocaleOption[];
    messages: Record<string, string>;
}

export interface SharedPageProps {
    [key: string]: unknown;
    name?: string;
    status?: string | null;
    auth?: {
        user: AuthUser | null;
    };
    site?: SiteConfig;
    i18n?: I18nProps;
}

export interface EventCard {
    id: number;
    title: string;
    slug: string;
    description: string;
    venue: string;
    city: string;
    starts_at: string;
    ends_at: string | null;
    timezone: string;
    currency: string;
    organizer_name: string;
    organizer_handle?: string | null;
    is_free: boolean;
    payment_provider: string;
    cover_image_url: string | null;
    min_price_sen: number;
    total_capacity: number;
    total_remaining: number;
    tiers_count: number;
}

export interface EventRecord {
    id: number;
    title: string;
    slug: string;
    description: string;
    venue: string;
    city: string;
    starts_at: string;
    ends_at: string | null;
    timezone: string;
    currency: string;
    organizer_name: string;
    is_free: boolean;
    payment_provider: string;
    payment_reference: string | null;
    payment_instructions: string | null;
    max_capacity?: number | null;
    tax_label?: string | null;
    tax_rate_bps?: number;
    tax_inclusive?: boolean;
    send_reminders?: boolean;
    published: boolean;
}

export type SeriesCadence = 'weekly' | 'biweekly' | 'monthly';

export interface EventSeriesOccurrence {
    id: number;
    title: string;
    slug: string;
    starts_at: string;
    ends_at: string | null;
    timezone: string;
    published: boolean;
    series_position: number | null;
    is_current: boolean;
}

export interface EventSeriesView {
    id: number;
    title: string;
    cadence: SeriesCadence;
    occurrences: EventSeriesOccurrence[];
}

export interface PublicSeriesEvent {
    id: number;
    title: string;
    slug: string;
    starts_at: string;
    ends_at: string | null;
    timezone: string;
    city: string;
    venue: string;
}

export interface ConversionSummary {
    total_orders: number;
    paid_orders: number;
    pending_orders: number;
    expired_orders: number;
    cancelled_orders: number;
    voided_orders: number;
    comp_orders: number;
    conversion_rate_pct: number;
    check_in_rate_pct: number;
}

export interface TierAnalyticsRow {
    tier_id: number;
    tier_name: string;
    capacity: number;
    sold: number;
    checked_in: number;
    revenue_sen: number;
}

export interface ProviderRevenueRow {
    provider: string;
    orders_count: number;
    revenue_sen: number;
}

export interface ArrivalBucket {
    bucket_start_utc: string;
    label: string;
    count: number;
    cumulative: number;
    cumulative_pct: number;
}

export interface EventAnalytics {
    conversion: ConversionSummary;
    gross_ticket_sen: number;
    discount_sen: number;
    addons_sen: number;
    net_revenue_sen: number;
    by_tier: TierAnalyticsRow[];
    by_provider: ProviderRevenueRow[];
    arrival_curve: ArrivalBucket[];
}

export type WebhookEventType = 'order.paid' | 'order.voided' | 'ticket.checked_in' | 'ticket.transferred';

export type WebhookDeliveryStatus = 'pending' | 'delivered' | 'failed';

export interface WebhookEndpointRecord {
    id: number;
    event_id: number;
    url: string;
    events: string[];
    is_active: boolean;
    description: string | null;
    secret_hint: string;
    created_at: string;
    updated_at: string;
}

export interface WebhookDeliveryRecord {
    id: number;
    webhook_endpoint_id: number;
    endpoint_url: string;
    delivery_id: string;
    event_type: string;
    status: WebhookDeliveryStatus;
    attempts: number;
    response_status: number | null;
    response_excerpt: string | null;
    error_message: string | null;
    last_attempted_at: string | null;
    delivered_at: string | null;
    created_at: string;
}

export interface ReminderSummary {
    enabled: boolean;
    sentCount: number;
    pendingCount: number;
}

export type TierSalesStatus = 'on_sale' | 'scheduled' | 'ended' | 'sold_out';

export interface TicketTier {
    id: number;
    event_id: number;
    name: string;
    description: string | null;
    price_sen: number;
    capacity: number;
    remaining: number;
    tier_remaining?: number;
    effective_remaining?: number;
    max_per_order: number;
    sort_order: number;
    sales_start_at?: string | null;
    sales_end_at?: string | null;
    is_hidden?: boolean;
    access_code?: string | null;
    sales_status?: TierSalesStatus;
}

export type QuestionFieldType = 'text' | 'select' | 'checkbox';

export interface EventQuestion {
    id: number;
    label: string;
    field_type: QuestionFieldType;
    options: string[];
    is_required: boolean;
    sort_order: number;
}

export interface OrderAnswer {
    id: number;
    event_question_id: number | null;
    question_label: string;
    answer_value: string;
}

export interface WaitlistEntry {
    id: number;
    ticket_tier_id: number | null;
    tier_name: string | null;
    name: string;
    email: string;
    notified_at: string | null;
    created_at: string;
}

export interface EventBroadcast {
    id: number;
    subject: string;
    body: string;
    recipient_count: number;
    sent_at: string | null;
    created_at: string;
}

export type PromoDiscountType = 'percentage' | 'fixed' | 'comp';

export interface PromoCodeRecord {
    id: number;
    event_id: number;
    ticket_tier_id: number | null;
    tier_name: string | null;
    code: string;
    discount_type: PromoDiscountType;
    discount_value: number;
    max_redemptions: number | null;
    redeemed_count: number;
    expires_at: string | null;
    is_active: boolean;
    is_expired: boolean;
    is_exhausted: boolean;
    created_at: string;
    updated_at: string;
}

export interface PromoCodePreview {
    valid: boolean;
    code: string;
    discount_type: PromoDiscountType | null;
    discount_sen: number;
    subtotal_sen: number;
    final_total_sen: number;
    message: string;
}

export interface EventAddonRecord {
    id: number;
    name: string;
    description: string | null;
    price_sen: number;
    capacity: number | null;
    remaining: number | null;
    max_per_order: number;
    sort_order: number;
    is_active: boolean;
    sold: number;
}

export interface OrderAddonRecord {
    id: number;
    event_addon_id: number | null;
    addon_name: string;
    unit_price_sen: number;
    quantity: number;
    total_sen: number;
}

export type OrderStatus = 'pending' | 'paid' | 'expired' | 'cancelled' | 'voided';

export interface OrderRecord {
    id: number;
    reference: string;
    event_id: number;
    ticket_tier_id: number;
    buyer_name: string;
    buyer_email: string;
    quantity: number;
    unit_price_sen: number;
    promo_code_id: number | null;
    promo_code: string | null;
    discount_sen: number;
    addons_total_sen?: number;
    tax_sen?: number;
    total_sen: number;
    status: OrderStatus;
    hold_expires_at: string;
    paid_at: string | null;
    voided_at: string | null;
    void_reason: string | null;
    is_comp: boolean;
    receipt_note: string | null;
    payment_provider: string | null;
    payment_ref: string | null;
    workflow_run_id: string | null;
}

export type BulkBatchStatus = 'invoiced' | 'paid' | 'voided' | 'cancelled';

export interface BulkBatchRecord {
    id: number;
    code: string;
    event_id: number;
    ticket_tier_id: number;
    tier_name: string;
    order_id: number;
    order_reference: string;
    company_name: string;
    contact_name: string;
    contact_email: string;
    billing_tax_id: string | null;
    billing_address: string | null;
    purchase_order_ref: string | null;
    notes: string | null;
    quantity: number;
    claimed_count: number;
    remaining_claims: number;
    unit_price_sen: number;
    tax_sen?: number;
    total_sen: number;
    status: BulkBatchStatus;
    due_at: string | null;
    paid_at: string | null;
    claims_enabled: boolean;
    claim_url: string;
    invoice_url: string;
    invoice_pdf_url: string;
    created_at: string;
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
    transfer_count?: number;
    transferred_at?: string | null;
    is_transferred_away?: boolean;
    pass_url?: string | null;
    apple_wallet_url?: string | null;
    google_wallet_url?: string | null;
    update_url?: string | null;
    transfer_url?: string | null;
}

export interface TicketTransferRow {
    id: number;
    ticket_id: number;
    previous_code: string;
    new_code: string;
    from_name: string;
    from_email: string;
    to_name: string;
    to_email: string;
    actor_label: string;
    transferred_at: string;
}

export interface EventSessionRecord {
    id: number;
    name: string;
    description: string | null;
    location: string | null;
    starts_at: string | null;
    ends_at: string | null;
    allowed_tier_id: number | null;
    allowed_tier_name: string | null;
    sort_order: number;
    eligible_count: number;
    checked_in_count: number;
}

export interface ScannerAttendee {
    code: string;
    attendee_name: string;
    attendee_email: string;
    tier_id?: number;
    tier_name: string;
    checked_in_at: string | null;
    session_check_ins?: Record<string, string>;
    is_voided: boolean;
    pending_offline?: boolean;
    ineligible_reason?: string | null;
}

export interface OfflineManifestTicket {
    code: string;
    payload_sha256: string;
    attendee_name: string;
    attendee_email: string;
    tier_id?: number;
    tier_name: string;
    checked_in_at: string | null;
    session_check_ins?: Record<string, string>;
    is_voided: boolean;
}

export interface OfflineManifest {
    event_id: number;
    event_slug: string;
    generated_at: string;
    total_tickets: number;
    truncated: boolean;
    stats: {
        issued: number;
        checkedIn: number;
    };
    sessions?: EventSessionRecord[];
    tickets: OfflineManifestTicket[];
}

export interface PendingOfflineScan {
    client_id: string;
    payload: string;
    code: string;
    attendee_name: string;
    tier_name: string;
    scanned_at: string;
    event_session_id?: number | null;
    session_name?: string | null;
}

export interface SyncConflict {
    client_id: string;
    code: string;
    attendee_name: string;
    outcome: string;
    message: string;
    session_name?: string | null;
}

export interface CheckInAuditRow {
    id: number;
    ticket_id: number;
    ticket_code: string;
    attendee_name: string;
    event_session_id?: number | null;
    session_name?: string | null;
    action: 'checked_in' | 'checked_in_offline' | 'undone';
    actor_label: string;
    reason: string | null;
    occurred_at: string;
}

export type CheckInResponse =
    | {
          outcome: 'admitted';
          code: string;
          attendee_name: string;
          attendee_email: string;
          tier_name: string;
          checked_in_at: string;
          session_id?: number | null;
          session_name?: string | null;
          offline?: boolean;
      }
    | {
          outcome: 'already_checked_in';
          code: string;
          attendee_name: string;
          tier_name: string;
          checked_in_at: string;
          session_id?: number | null;
          session_name?: string | null;
          offline?: boolean;
      }
    | {
          outcome: 'wrong_tier';
          code: string;
          attendee_name: string;
          tier_name: string;
          required_tier_name: string;
          session_name: string;
          reason: string;
          offline?: boolean;
      }
    | {
          outcome: 'order_voided';
          reason: string;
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

export type UndoCheckInResponse =
    | {
          outcome: 'undone';
          code: string;
          attendee_name: string;
          attendee_email: string;
          tier_name: string;
          undone_at: string;
          session_id?: number | null;
          session_name?: string | null;
      }
    | {
          outcome: 'not_checked_in';
          code: string;
          attendee_name: string;
          reason: string;
      }
    | {
          outcome: 'order_voided';
          reason: string;
      }
    | {
          outcome: 'not_found';
          reason: string;
      };

export const SUPPORTED_CURRENCIES = [
    { code: 'MYR', label: 'MYR (RM)' },
    { code: 'USD', label: 'USD ($)' },
    { code: 'SGD', label: 'SGD (S$)' },
    { code: 'EUR', label: 'EUR (€)' },
    { code: 'GBP', label: 'GBP (£)' },
    { code: 'AUD', label: 'AUD (A$)' },
    { code: 'CAD', label: 'CAD (C$)' },
    { code: 'NZD', label: 'NZD (NZ$)' },
    { code: 'JPY', label: 'JPY (¥)' },
    { code: 'KRW', label: 'KRW (₩)' },
    { code: 'IDR', label: 'IDR (Rp)' },
    { code: 'THB', label: 'THB (฿)' },
    { code: 'PHP', label: 'PHP (₱)' },
    { code: 'VND', label: 'VND (₫)' },
    { code: 'INR', label: 'INR (₹)' },
    { code: 'HKD', label: 'HKD (HK$)' },
    { code: 'TWD', label: 'TWD (NT$)' },
    { code: 'CHF', label: 'CHF' },
    { code: 'SEK', label: 'SEK' },
    { code: 'NOK', label: 'NOK' },
    { code: 'DKK', label: 'DKK' },
    { code: 'PLN', label: 'PLN' },
    { code: 'BRL', label: 'BRL (R$)' },
    { code: 'MXN', label: 'MXN (MX$)' },
    { code: 'AED', label: 'AED' },
    { code: 'ZAR', label: 'ZAR (R)' },
] as const;

const ZERO_DECIMAL_CURRENCIES = new Set(['JPY', 'KRW', 'VND']);

export function isZeroDecimalCurrency(currency: string): boolean {
    return ZERO_DECIMAL_CURRENCIES.has(currency.trim().toUpperCase());
}

export const BRAND_COLOR_PRESETS = [
    { name: 'Emerald', hex: '#10b981' },
    { name: 'Sky', hex: '#0ea5e9' },
    { name: 'Indigo', hex: '#6366f1' },
    { name: 'Violet', hex: '#8b5cf6' },
    { name: 'Rose', hex: '#f43f5e' },
    { name: 'Amber', hex: '#f59e0b' },
    { name: 'Teal', hex: '#14b8a6' },
] as const;

export function normalizeHexColor(raw?: string | null): string | null {
    if (!raw) {
        return null;
    }
    const trimmed = raw.trim();
    const hex = trimmed.startsWith('#') ? trimmed.slice(1) : trimmed;
    if (/^[0-9a-f]{6}$/i.test(hex)) {
        return `#${hex.toLowerCase()}`;
    }
    return null;
}

export function getBrandInkColor(brandColor: string): '#09090b' | '#fafafa' {
    const normalized = normalizeHexColor(brandColor) ?? '#10b981';
    const r = Number.parseInt(normalized.slice(1, 3), 16) / 255;
    const g = Number.parseInt(normalized.slice(3, 5), 16) / 255;
    const b = Number.parseInt(normalized.slice(5, 7), 16) / 255;
    const toLinear = (c: number) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    const luminance = 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
    return luminance > 0.179 ? '#09090b' : '#fafafa';
}

export function applyBrandColor(brandColor?: string | null): void {
    if (typeof document === 'undefined') {
        return;
    }
    const root = document.documentElement;
    const normalized = normalizeHexColor(brandColor);
    if (normalized) {
        const inkColor = getBrandInkColor(normalized);

        root.style.setProperty('--color-brand', normalized);
        root.style.setProperty('--color-brand-hover', `color-mix(in oklab, ${normalized} 82%, white)`);
        root.style.setProperty('--color-brand-text', `color-mix(in oklab, ${normalized} 82%, white)`);
        root.style.setProperty('--color-brand-soft', `color-mix(in oklab, ${normalized} 62%, white)`);
        root.style.setProperty('--color-brand-ink', inkColor);
    } else {
        root.style.removeProperty('--color-brand');
        root.style.removeProperty('--color-brand-hover');
        root.style.removeProperty('--color-brand-text');
        root.style.removeProperty('--color-brand-soft');
        root.style.removeProperty('--color-brand-ink');
    }
}

export function formatMoney(amountMinor: number, currency = 'MYR', locale = 'en-MY', freeLabel = 'FREE'): string {
    if (amountMinor === 0) {
        return freeLabel;
    }

    const code = (currency || 'MYR').trim().toUpperCase();
    const zeroDecimal = isZeroDecimalCurrency(code);
    const major = zeroDecimal ? amountMinor : amountMinor / 100;
    try {
        return new Intl.NumberFormat(locale, {
            style: 'currency',
            currency: code,
            minimumFractionDigits: zeroDecimal ? 0 : Number.isInteger(major) ? 0 : 2,
            maximumFractionDigits: zeroDecimal ? 0 : 2,
        }).format(major);
    } catch {
        return zeroDecimal ? `${code} ${major}` : `${code} ${major.toFixed(2)}`;
    }
}

export const COMMON_TIMEZONES = [
    { value: 'Asia/Kuala_Lumpur', label: 'Asia/Kuala_Lumpur (MYT, UTC+8)' },
    { value: 'Asia/Singapore', label: 'Asia/Singapore (SGT, UTC+8)' },
    { value: 'Asia/Jakarta', label: 'Asia/Jakarta (WIB, UTC+7)' },
    { value: 'Asia/Bangkok', label: 'Asia/Bangkok (ICT, UTC+7)' },
    { value: 'Asia/Ho_Chi_Minh', label: 'Asia/Ho_Chi_Minh (ICT, UTC+7)' },
    { value: 'Asia/Manila', label: 'Asia/Manila (PHT, UTC+8)' },
    { value: 'Asia/Hong_Kong', label: 'Asia/Hong_Kong (HKT, UTC+8)' },
    { value: 'Asia/Taipei', label: 'Asia/Taipei (CST, UTC+8)' },
    { value: 'Asia/Shanghai', label: 'Asia/Shanghai (CST, UTC+8)' },
    { value: 'Asia/Seoul', label: 'Asia/Seoul (KST, UTC+9)' },
    { value: 'Asia/Tokyo', label: 'Asia/Tokyo (JST, UTC+9)' },
    { value: 'Asia/Kolkata', label: 'Asia/Kolkata (IST, UTC+5:30)' },
    { value: 'Asia/Dubai', label: 'Asia/Dubai (GST, UTC+4)' },
    { value: 'Australia/Perth', label: 'Australia/Perth (AWST, UTC+8)' },
    { value: 'Australia/Melbourne', label: 'Australia/Melbourne (AEST/AEDT)' },
    { value: 'Australia/Sydney', label: 'Australia/Sydney (AEST/AEDT)' },
    { value: 'Pacific/Auckland', label: 'Pacific/Auckland (NZST/NZDT)' },
    { value: 'Europe/London', label: 'Europe/London (GMT/BST)' },
    { value: 'Europe/Dublin', label: 'Europe/Dublin (GMT/IST)' },
    { value: 'Europe/Lisbon', label: 'Europe/Lisbon (WET/WEST)' },
    { value: 'Europe/Paris', label: 'Europe/Paris (CET/CEST)' },
    { value: 'Europe/Berlin', label: 'Europe/Berlin (CET/CEST)' },
    { value: 'Europe/Amsterdam', label: 'Europe/Amsterdam (CET/CEST)' },
    { value: 'Europe/Madrid', label: 'Europe/Madrid (CET/CEST)' },
    { value: 'Europe/Rome', label: 'Europe/Rome (CET/CEST)' },
    { value: 'Europe/Zurich', label: 'Europe/Zurich (CET/CEST)' },
    { value: 'Europe/Stockholm', label: 'Europe/Stockholm (CET/CEST)' },
    { value: 'Europe/Warsaw', label: 'Europe/Warsaw (CET/CEST)' },
    { value: 'Africa/Johannesburg', label: 'Africa/Johannesburg (SAST, UTC+2)' },
    { value: 'America/New_York', label: 'America/New_York (ET)' },
    { value: 'America/Toronto', label: 'America/Toronto (ET)' },
    { value: 'America/Chicago', label: 'America/Chicago (CT)' },
    { value: 'America/Denver', label: 'America/Denver (MT)' },
    { value: 'America/Los_Angeles', label: 'America/Los_Angeles (PT)' },
    { value: 'America/Vancouver', label: 'America/Vancouver (PT)' },
    { value: 'America/Mexico_City', label: 'America/Mexico_City (CST)' },
    { value: 'America/Sao_Paulo', label: 'America/Sao_Paulo (BRT)' },
    { value: 'UTC', label: 'UTC' },
] as const;

export interface TimezoneOption {
    value: string;
    label: string;
}

export function getTimezoneOptions(currentTz?: string): TimezoneOption[] {
    const labelByValue = new Map<string, string>(COMMON_TIMEZONES.map((tz) => [tz.value, tz.label]));
    const options: TimezoneOption[] = [];
    const seen = new Set<string>();

    const push = (value: string) => {
        const trimmed = value.trim();
        if (!trimmed || seen.has(trimmed)) {
            return;
        }
        seen.add(trimmed);
        options.push({ value: trimmed, label: labelByValue.get(trimmed) ?? trimmed });
    };

    if (currentTz) {
        push(currentTz);
    }
    for (const tz of COMMON_TIMEZONES) {
        push(tz.value);
    }

    try {
        const intlWithSupported = Intl as typeof Intl & { supportedValuesOf?: (key: string) => string[] };
        if (typeof intlWithSupported.supportedValuesOf === 'function') {
            for (const zone of intlWithSupported.supportedValuesOf('timeZone')) {
                push(zone);
            }
        }
    } catch {
        // Fallback to COMMON_TIMEZONES when Intl.supportedValuesOf is unavailable.
    }

    return options;
}

export function formatEventDate(iso: string, locale = 'en-MY', timezone?: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) {
        return iso;
    }

    const baseOptions: Intl.DateTimeFormatOptions = {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
        year: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
    };

    try {
        return new Intl.DateTimeFormat(locale, timezone ? { ...baseOptions, timeZone: timezone } : baseOptions).format(
            parsed,
        );
    } catch {
        return new Intl.DateTimeFormat(locale, baseOptions).format(parsed);
    }
}

export function formatEventSchedule(
    startsAt: string,
    endsAt?: string | null,
    timezone?: string,
    locale = 'en-MY',
): string {
    const startDate = new Date(startsAt);
    if (Number.isNaN(startDate.getTime())) {
        return startsAt;
    }

    const startFormatted = formatEventDate(startsAt, locale, timezone);
    if (!endsAt) {
        return startFormatted;
    }

    const endDate = new Date(endsAt);
    if (Number.isNaN(endDate.getTime())) {
        return startFormatted;
    }

    try {
        const dayFormatter = new Intl.DateTimeFormat('en-CA', {
            ...(timezone ? { timeZone: timezone } : {}),
            year: 'numeric',
            month: '2-digit',
            day: '2-digit',
        });

        if (dayFormatter.format(startDate) === dayFormatter.format(endDate)) {
            const endTime = new Intl.DateTimeFormat(locale, {
                ...(timezone ? { timeZone: timezone } : {}),
                hour: '2-digit',
                minute: '2-digit',
            }).format(endDate);

            return `${startFormatted} – ${endTime}`;
        }
    } catch {
        // Fall through to full date formatting.
    }

    return `${startFormatted} – ${formatEventDate(endsAt, locale, timezone)}`;
}

export function computeTaxSen(
    taxableSen: number,
    rateBps: number,
    inclusive: boolean,
): { taxSen: number; totalSen: number } {
    if (taxableSen <= 0 || rateBps <= 0) {
        return { taxSen: 0, totalSen: Math.max(0, taxableSen) };
    }
    if (inclusive) {
        const denom = 10_000 + rateBps;
        const taxSen = Math.floor((taxableSen * rateBps + Math.floor(denom / 2)) / denom);
        return { taxSen, totalSen: taxableSen };
    }
    const taxSen = Math.floor((taxableSen * rateBps + 5_000) / 10_000);
    return { taxSen, totalSen: taxableSen + taxSen };
}

export function formatTaxPct(rateBps: number): string {
    const clamped = Math.max(0, Math.round(rateBps));
    const whole = Math.floor(clamped / 100);
    const frac = clamped % 100;
    if (frac === 0) {
        return String(whole);
    }
    if (frac % 10 === 0) {
        return `${whole}.${frac / 10}`;
    }
    return `${whole}.${String(frac).padStart(2, '0')}`;
}
