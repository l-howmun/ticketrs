import {
    CalendarClock,
    CreditCard,
    EyeOff,
    Globe,
    Image as ImageIcon,
    Lock,
    Plus,
    QrCode,
    Sparkles,
    Trash2,
    X,
} from 'lucide-react';
import type { FormEvent, ReactNode, RefObject } from 'react';

import {
    Badge,
    Banner,
    Button,
    ButtonLink,
    Card,
    cn,
    Field,
    FileInput,
    Input,
    SectionLabel,
    Select,
    Textarea,
} from './ui';
import { getTimezoneOptions, isZeroDecimalCurrency, SUPPORTED_CURRENCIES } from '../types/ticketing';

export const MAX_EVENT_TIERS = 10;

export interface EventFormTier {
    key: string;
    id: number | null;
    name: string;
    description: string;
    price_major: string;
    capacity: string;
    max_per_order: string;
    allocated: number;
    has_orders: boolean;
    sales_start_at: string;
    sales_end_at: string;
    is_hidden: boolean;
    access_code: string;
}

export interface EventFormValues {
    title: string;
    description: string;
    venue: string;
    city: string;
    organizer_name: string;
    starts_at: string;
    ends_at: string;
    timezone: string;
    currency: string;
    is_free: boolean;
    payment_provider: string;
    payment_reference: string;
    payment_instructions: string;
    max_capacity: string;
    tax_label: string;
    tax_rate_pct: string;
    tax_inclusive: boolean;
    send_reminders: boolean;
    published: boolean;
    cover_image: File | null;
    payment_qr: File | null;
    tiers: EventFormTier[];
}

export function makeEventTierKey(): string {
    return `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export function buildEventPayload(values: EventFormValues, includeIds: boolean): Record<string, unknown> {
    const parsedMaxCapacity = Number.parseInt(values.max_capacity.trim(), 10);
    const parsedTaxRatePct = Number.parseFloat(values.tax_rate_pct.trim());
    const taxRateBps =
        values.is_free || Number.isNaN(parsedTaxRatePct) || parsedTaxRatePct <= 0
            ? 0
            : Math.min(5000, Math.round(parsedTaxRatePct * 100));
    const payload: Record<string, unknown> = {
        title: values.title,
        description: values.description,
        venue: values.venue,
        city: values.city,
        organizer_name: values.organizer_name,
        starts_at: values.starts_at,
        ends_at: values.ends_at.trim() || null,
        timezone: values.timezone,
        currency: values.currency.toUpperCase(),
        is_free: values.is_free,
        payment_provider: values.is_free ? 'free' : values.payment_provider,
        payment_reference: values.is_free ? null : values.payment_reference || null,
        payment_instructions: values.is_free ? null : values.payment_instructions || null,
        max_capacity: values.max_capacity.trim() && !Number.isNaN(parsedMaxCapacity) ? parsedMaxCapacity : null,
        tax_label: taxRateBps > 0 ? values.tax_label.trim() || null : null,
        tax_rate_bps: taxRateBps,
        tax_inclusive: taxRateBps > 0 ? values.tax_inclusive : false,
        send_reminders: values.send_reminders,
        published: values.published,
        tiers: values.tiers.map((tier) => {
            const row: Record<string, unknown> = {
                name: tier.name,
                description: tier.description.trim() || null,
                price_sen: values.is_free
                    ? 0
                    : Math.max(
                          0,
                          Math.round(
                              (Number.parseFloat(tier.price_major) || 0) *
                                  (isZeroDecimalCurrency(values.currency) ? 1 : 100),
                          ),
                      ),
                capacity: Number.parseInt(tier.capacity, 10) || 1,
                max_per_order: Number.parseInt(tier.max_per_order, 10) || 5,
                sales_start_at: tier.sales_start_at.trim() || null,
                sales_end_at: tier.sales_end_at.trim() || null,
                is_hidden: tier.is_hidden,
                access_code: tier.is_hidden ? tier.access_code.trim().toUpperCase() || null : null,
            };
            if (includeIds) {
                row.id = tier.id;
            }
            return row;
        }),
    };

    if (!includeIds) {
        if (values.cover_image) {
            payload.cover_image = values.cover_image;
        }
        if (!values.is_free && values.payment_qr) {
            payload.payment_qr = values.payment_qr;
        }
    }

    return payload;
}

interface EventFormProps {
    mode: 'create' | 'edit';
    data: EventFormValues;
    errors: Record<string, string | undefined>;
    processing: boolean;
    canPublishEvents: boolean;
    cancelHref: string;
    submitLabel: string;
    processingLabel: string;
    totalAllocated?: number;
    defaultPaymentQrUrl?: string | null;
    coverPreviewUrl?: string | null;
    qrPreviewUrl?: string | null;
    coverInputRef?: RefObject<HTMLInputElement | null>;
    qrInputRef?: RefObject<HTMLInputElement | null>;
    onClearCover?: () => void;
    onClearQr?: () => void;
    setField: <K extends keyof EventFormValues>(key: K, value: EventFormValues[K]) => void;
    onSubmit: (event: FormEvent) => void;
    extraTaxSection?: ReactNode;
}

export default function EventForm({
    mode,
    data,
    errors,
    processing,
    canPublishEvents,
    cancelHref,
    submitLabel,
    processingLabel,
    totalAllocated = 0,
    defaultPaymentQrUrl = null,
    coverPreviewUrl = null,
    qrPreviewUrl = null,
    coverInputRef,
    qrInputRef,
    onClearCover,
    onClearQr,
    setField,
    onSubmit,
    extraTaxSection,
}: EventFormProps) {
    const timezoneOptions = getTimezoneOptions(data.timezone);
    const isCreate = mode === 'create';

    function updateTier(index: number, patch: Partial<EventFormTier>) {
        setField(
            'tiers',
            data.tiers.map((tier, idx) => (idx === index ? { ...tier, ...patch } : tier)),
        );
    }

    function addTier() {
        if (data.tiers.length >= MAX_EVENT_TIERS) {
            return;
        }
        setField('tiers', [
            ...data.tiers,
            {
                key: makeEventTierKey(),
                id: null,
                name: `Tier ${data.tiers.length + 1}`,
                description: '',
                price_major: data.is_free ? '0' : isCreate ? '80' : '50',
                capacity: '25',
                max_per_order: '5',
                allocated: 0,
                has_orders: false,
                sales_start_at: '',
                sales_end_at: '',
                is_hidden: false,
                access_code: '',
            },
        ]);
    }

    function removeTier(index: number) {
        const target = data.tiers[index];
        if (data.tiers.length <= 1 || !target || target.has_orders) {
            return;
        }
        setField(
            'tiers',
            data.tiers.filter((_, idx) => idx !== index),
        );
    }

    const visibilitySection = (
        <div className={cn('space-y-3', isCreate && 'border-t border-line pt-5')}>
            <SectionLabel>{isCreate ? 'Visibility' : 'Publishing Status'}</SectionLabel>
            {!canPublishEvents && (
                <Banner tone="warning">
                    {isCreate ? (
                        <>
                            Your organizer account is pending admin approval. Save this event as a{' '}
                            <strong>Draft</strong> now — publishing unlocks once approved.
                        </>
                    ) : (
                        <>
                            Your organizer account is pending admin approval. Keep this event as a{' '}
                            <strong>Draft</strong> until approved.
                        </>
                    )}
                </Banner>
            )}
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <button
                    type="button"
                    disabled={!canPublishEvents}
                    aria-pressed={data.published}
                    onClick={() => canPublishEvents && setField('published', true)}
                    className={cn(
                        'flex items-start gap-3 rounded-2xl border p-3.5 text-left transition-all',
                        'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas',
                        !canPublishEvents
                            ? 'cursor-not-allowed border-line bg-surface-inset opacity-50'
                            : data.published
                              ? 'cursor-pointer border-brand bg-brand/10 ring-1 ring-brand/40'
                              : 'cursor-pointer border-line bg-surface-inset hover:border-line-strong',
                    )}
                >
                    <Globe className="mt-0.5 h-4 w-4 shrink-0 text-brand-text" />
                    <div>
                        <div className="text-sm font-semibold text-ink">
                            {isCreate ? 'Publish Immediately' : 'Published'}
                        </div>
                        <div className="mt-0.5 text-xs text-ink-muted">
                            {isCreate
                                ? 'Listed publicly and open for reservations.'
                                : 'Visible in public listings and open for ticket reservations.'}
                        </div>
                    </div>
                </button>

                <button
                    type="button"
                    aria-pressed={!data.published}
                    onClick={() => setField('published', false)}
                    className={cn(
                        'flex cursor-pointer items-start gap-3 rounded-2xl border p-3.5 text-left transition-all',
                        'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas',
                        !data.published
                            ? 'border-warning bg-warning/10 ring-1 ring-warning/40'
                            : 'border-line bg-surface-inset hover:border-line-strong',
                    )}
                >
                    <EyeOff className="mt-0.5 h-4 w-4 shrink-0 text-warning-soft" />
                    <div>
                        <div className="text-sm font-semibold text-ink">
                            {isCreate ? 'Save as Draft' : 'Draft (Unpublished)'}
                        </div>
                        <div className="mt-0.5 text-xs text-ink-muted">
                            {isCreate
                                ? 'Hidden from guests until you publish it.'
                                : 'Hidden from guests and checkout paused. Only you can preview.'}
                        </div>
                    </div>
                </button>
            </div>
        </div>
    );

    return (
        <form onSubmit={onSubmit} className="space-y-6">
            {!isCreate && visibilitySection}

            <div className={cn(!isCreate && 'border-t border-line pt-5')}>
                <SectionLabel className="mb-2.5">Event Pricing Mode</SectionLabel>
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <button
                        type="button"
                        aria-pressed={data.is_free}
                        onClick={() => setField('is_free', true)}
                        className={cn(
                            'flex cursor-pointer flex-col items-start rounded-2xl border p-4 text-left transition-all',
                            'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas',
                            data.is_free
                                ? 'border-brand bg-brand/10 ring-1 ring-brand/40'
                                : 'border-line bg-surface-inset hover:border-line-strong',
                        )}
                    >
                        <Sparkles className="h-5 w-5 text-brand-text" />
                        <span className="mt-2 text-sm font-semibold text-ink">Free / RSVP Event</span>
                        <span className="mt-0.5 text-xs text-ink-muted">
                            {isCreate
                                ? 'No payment setup. Instant signed QR passes.'
                                : 'Forces all tier prices to 0 with instant signed QR passes.'}
                        </span>
                    </button>

                    <button
                        type="button"
                        aria-pressed={!data.is_free}
                        onClick={() => setField('is_free', false)}
                        className={cn(
                            'flex cursor-pointer flex-col items-start rounded-2xl border p-4 text-left transition-all',
                            'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas',
                            !data.is_free
                                ? 'border-brand bg-brand/10 ring-1 ring-brand/40'
                                : 'border-line bg-surface-inset hover:border-line-strong',
                        )}
                    >
                        <CreditCard className="h-5 w-5 text-brand-text" />
                        <span className="mt-2 text-sm font-semibold text-ink">Paid Tickets</span>
                        <span className="mt-0.5 text-xs text-ink-muted">
                            Manual DuitNow/Bank QR or BYO webhook gateway.
                        </span>
                    </button>
                </div>
            </div>

            <div className="space-y-4 border-t border-line pt-5">
                <SectionLabel>Event Details</SectionLabel>

                <Field label="Event Title" error={errors.title}>
                    <Input
                        type="text"
                        required
                        value={data.title}
                        invalid={Boolean(errors.title)}
                        onChange={(e) => setField('title', e.target.value)}
                        placeholder={isCreate ? 'e.g. Saturday Pickleball Social or Tech Meetup #5' : undefined}
                    />
                </Field>

                <Field label="Description" error={errors.description}>
                    <Textarea
                        required
                        rows={3}
                        value={data.description}
                        invalid={Boolean(errors.description)}
                        onChange={(e) => setField('description', e.target.value)}
                        placeholder={isCreate ? "What's included, dress code, parking info..." : undefined}
                    />
                </Field>

                <div className="grid gap-4 sm:grid-cols-2">
                    <Field label="Venue" error={errors.venue}>
                        <Input
                            type="text"
                            required
                            value={data.venue}
                            invalid={Boolean(errors.venue)}
                            onChange={(e) => setField('venue', e.target.value)}
                            placeholder={isCreate ? 'e.g. PJ Arena Hall B' : undefined}
                        />
                    </Field>

                    <Field label="City" error={errors.city}>
                        <Input
                            type="text"
                            required
                            value={data.city}
                            invalid={Boolean(errors.city)}
                            onChange={(e) => setField('city', e.target.value)}
                            placeholder={isCreate ? 'Kuala Lumpur' : undefined}
                        />
                    </Field>
                </div>

                <Field label="Organizer / Club Name" error={errors.organizer_name}>
                    <Input
                        type="text"
                        required
                        value={data.organizer_name}
                        invalid={Boolean(errors.organizer_name)}
                        onChange={(e) => setField('organizer_name', e.target.value)}
                    />
                </Field>

                {isCreate && (
                    <Field
                        label="Event Cover Image (Optional)"
                        hint="PNG, JPEG, or WebP · max 5 MB · 16:9 recommended for WhatsApp, Telegram, Discord, and X previews."
                        error={errors.cover_image}
                    >
                        <div className="space-y-3">
                            {coverPreviewUrl && (
                                <div className="relative aspect-[16/9] overflow-hidden rounded-2xl border border-line bg-surface-inset">
                                    <img
                                        src={coverPreviewUrl}
                                        alt="Selected event cover preview"
                                        className="h-full w-full object-cover"
                                    />
                                    <Button
                                        variant="subtle"
                                        size="xs"
                                        onClick={onClearCover}
                                        className="absolute right-3 top-3"
                                    >
                                        <X className="h-3.5 w-3.5" />
                                        <span>Clear</span>
                                    </Button>
                                </div>
                            )}

                            <div className="flex items-center gap-3">
                                <FileInput
                                    ref={coverInputRef}
                                    accept="image/png,image/jpeg,image/webp"
                                    onChange={(e) => setField('cover_image', e.target.files?.[0] ?? null)}
                                />
                                {!coverPreviewUrl && (
                                    <ImageIcon className="hidden h-5 w-5 shrink-0 text-ink-subtle sm:block" />
                                )}
                            </div>
                        </div>
                    </Field>
                )}
            </div>

            <div className="space-y-4 border-t border-line pt-5">
                <SectionLabel>Schedule &amp; Timezone</SectionLabel>

                <div className="grid gap-4 sm:grid-cols-2">
                    <Field label="Starts At" error={errors.starts_at}>
                        <Input
                            type="datetime-local"
                            mono
                            required
                            value={data.starts_at}
                            invalid={Boolean(errors.starts_at)}
                            onChange={(e) => setField('starts_at', e.target.value)}
                        />
                    </Field>

                    <Field label="Ends At (Optional)" error={errors.ends_at}>
                        <Input
                            type="datetime-local"
                            mono
                            value={data.ends_at}
                            invalid={Boolean(errors.ends_at)}
                            onChange={(e) => setField('ends_at', e.target.value)}
                        />
                    </Field>
                </div>

                <Field label="Event Timezone" error={errors.timezone}>
                    <Select
                        value={data.timezone}
                        invalid={Boolean(errors.timezone)}
                        onChange={(e) => setField('timezone', e.target.value)}
                    >
                        {timezoneOptions.map((tz) => (
                            <option key={tz.value} value={tz.value}>
                                {tz.label}
                            </option>
                        ))}
                    </Select>
                </Field>

                <label className="flex cursor-pointer items-start gap-2.5 rounded-xl border border-line bg-surface-inset px-3 py-2.5 text-xs">
                    <input
                        type="checkbox"
                        checked={data.send_reminders}
                        onChange={(e) => setField('send_reminders', e.target.checked)}
                        className="mt-0.5 h-4 w-4 rounded border-line-strong accent-brand"
                    />
                    <span>
                        <span className="block font-medium text-ink">Automated 24-hour email reminders</span>
                        <span className="text-ink-muted">
                            Automatically send paid ticket holders their signed QR pass and calendar invite 24 hours
                            before the event starts.
                        </span>
                    </span>
                </label>
            </div>

            {!data.is_free && (
                <div className="space-y-4 border-t border-line pt-5">
                    <SectionLabel>Payment Setup</SectionLabel>

                    <div className="grid gap-4 sm:grid-cols-3">
                        <Field label="Currency" error={errors.currency}>
                            <Select
                                value={data.currency}
                                invalid={Boolean(errors.currency)}
                                onChange={(e) => setField('currency', e.target.value)}
                            >
                                {SUPPORTED_CURRENCIES.map((currency) => (
                                    <option key={currency.code} value={currency.code}>
                                        {currency.label}
                                    </option>
                                ))}
                            </Select>
                        </Field>

                        <Field label="Payment Rail" error={errors.payment_provider}>
                            <Select
                                value={data.payment_provider}
                                invalid={Boolean(errors.payment_provider)}
                                onChange={(e) => setField('payment_provider', e.target.value)}
                            >
                                <option value="manual_qr">Manual QR / Bank Transfer</option>
                                <option value="stripe">Stripe Checkout</option>
                                <option value="toyyibpay">ToyyibPay (FPX Online Banking)</option>
                                <option value="billplz">Billplz (FPX, Cards &amp; E-Wallets)</option>
                                <option value="hitpay">HitPay (PayNow, DuitNow, FPX &amp; GrabPay)</option>
                                <option value="sandbox">Sandbox Demo</option>
                            </Select>
                        </Field>

                        <Field label="Reference / ID (Optional)" error={errors.payment_reference}>
                            <Input
                                type="text"
                                mono
                                value={data.payment_reference}
                                invalid={Boolean(errors.payment_reference)}
                                onChange={(e) => setField('payment_reference', e.target.value)}
                                placeholder={isCreate ? 'e.g. DUITNOW-01' : undefined}
                            />
                        </Field>
                    </div>

                    <Field label="Transfer / Payment Instructions shown to buyers" error={errors.payment_instructions}>
                        <Textarea
                            rows={2}
                            value={data.payment_instructions}
                            invalid={Boolean(errors.payment_instructions)}
                            onChange={(e) => setField('payment_instructions', e.target.value)}
                            placeholder={
                                isCreate
                                    ? 'e.g. Transfer via DuitNow QR and put your TK-XXXXXX code in reference. Organizer approves in 1 tap.'
                                    : undefined
                            }
                        />
                    </Field>

                    {(data.payment_provider === 'toyyibpay' || data.payment_provider === 'billplz') && (
                        <Banner tone="neutral" className="text-xs">
                            Hosted {data.payment_provider === 'toyyibpay' ? 'ToyyibPay' : 'Billplz'} checkout redirects
                            buyers automatically for <strong>MYR</strong> events. Save your encrypted credentials in{' '}
                            <strong>Organizer Dashboard</strong> (or set global env fallbacks).
                        </Banner>
                    )}

                    {data.payment_provider === 'hitpay' && (
                        <Banner tone="neutral" className="text-xs">
                            Hosted HitPay checkout supports multi-currency regional rails (PayNow, DuitNow, FPX,
                            GrabPay, and Cards). Save your encrypted API key and webhook salt in{' '}
                            <strong>Organizer Dashboard</strong> (or set global env fallbacks).
                        </Banner>
                    )}

                    {extraTaxSection}

                    {isCreate && data.payment_provider === 'manual_qr' && (
                        <Field
                            label="Event Payment QR Image (Optional)"
                            hint={
                                defaultPaymentQrUrl
                                    ? 'Leave blank to inherit your default organizer QR, or upload an event-specific DuitNow / PayNow / PromptPay / Pix / UPI QR (PNG, JPEG, WebP · max 2 MB).'
                                    : 'Upload a DuitNow, PayNow, PromptPay, Pix, or UPI QR image (PNG, JPEG, WebP · max 2 MB).'
                            }
                            error={errors.payment_qr}
                        >
                            <div className="space-y-3">
                                {(qrPreviewUrl || defaultPaymentQrUrl) && (
                                    <div className="flex flex-wrap items-center gap-4 rounded-xl border border-line bg-surface-inset p-3">
                                        <div className="rounded-xl bg-white p-2 shadow-sm">
                                            <img
                                                src={qrPreviewUrl ?? defaultPaymentQrUrl ?? ''}
                                                alt="Payment QR preview"
                                                className="h-24 w-24 object-contain"
                                            />
                                        </div>
                                        <div className="space-y-1.5 text-xs">
                                            <div className="flex items-center gap-1.5 font-medium text-ink">
                                                <QrCode className="h-3.5 w-3.5 text-brand-text" />
                                                <span>
                                                    {qrPreviewUrl
                                                        ? 'Event-specific QR selected'
                                                        : 'Inherited organizer default QR'}
                                                </span>
                                            </div>
                                            <p className="text-ink-muted">
                                                {qrPreviewUrl
                                                    ? 'This image overrides your default QR for this event.'
                                                    : 'Shown automatically on pending manual QR orders.'}
                                            </p>
                                            {qrPreviewUrl && (
                                                <Button variant="subtle" size="xs" onClick={onClearQr}>
                                                    <X className="h-3.5 w-3.5" />
                                                    <span>Clear Selection</span>
                                                </Button>
                                            )}
                                        </div>
                                    </div>
                                )}

                                <FileInput
                                    ref={qrInputRef}
                                    accept="image/png,image/jpeg,image/webp"
                                    onChange={(e) => setField('payment_qr', e.target.files?.[0] ?? null)}
                                />
                            </div>
                        </Field>
                    )}

                    <div className="space-y-4 border-t border-line pt-4">
                        <SectionLabel>Tax / SST (Optional)</SectionLabel>
                        <div className="grid gap-4 sm:grid-cols-3">
                            <Field label="Tax Label" hint="e.g. SST, GST, VAT" error={errors.tax_label}>
                                <Input
                                    type="text"
                                    maxLength={32}
                                    value={data.tax_label}
                                    invalid={Boolean(errors.tax_label)}
                                    onChange={(e) => setField('tax_label', e.target.value)}
                                    placeholder="SST"
                                />
                            </Field>

                            <Field
                                label="Tax Rate (%)"
                                hint="0 to 50% (leave blank for none)"
                                error={errors.tax_rate_bps}
                            >
                                <Input
                                    type="number"
                                    mono
                                    step="0.01"
                                    min="0"
                                    max="50"
                                    value={data.tax_rate_pct}
                                    invalid={Boolean(errors.tax_rate_bps)}
                                    onChange={(e) => setField('tax_rate_pct', e.target.value)}
                                    placeholder="8"
                                />
                            </Field>

                            <Field label="Pricing Mode">
                                <Select
                                    value={data.tax_inclusive ? 'inclusive' : 'exclusive'}
                                    onChange={(e) => setField('tax_inclusive', e.target.value === 'inclusive')}
                                >
                                    <option value="exclusive">Exclusive (added at checkout)</option>
                                    <option value="inclusive">Inclusive (included in price)</option>
                                </Select>
                            </Field>
                        </div>
                    </div>
                </div>
            )}

            <div className="space-y-4 border-t border-line pt-5">
                <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                        <SectionLabel>Ticket Tiers</SectionLabel>
                        <Badge tone="neutral" mono>
                            {data.tiers.length}/{MAX_EVENT_TIERS}
                        </Badge>
                    </div>
                    {data.tiers.length < MAX_EVENT_TIERS && (
                        <Button variant="subtle" size="xs" onClick={addTier}>
                            <Plus className="h-3.5 w-3.5" />
                            <span>Add Tier</span>
                        </Button>
                    )}
                </div>

                {errors.tiers && (
                    <Banner tone="danger" role="alert">
                        {errors.tiers}
                    </Banner>
                )}

                <Card variant="inset" padding="sm">
                    <Field
                        label="Shared Event Capacity Cap (Optional)"
                        hint={
                            totalAllocated > 0
                                ? `Min ${totalAllocated} already sold or held across all tiers. Leave blank to use the sum of tier capacities.`
                                : 'Limits total tickets sold across all tiers combined (including hidden tiers). Leave blank to use the sum of tier capacities.'
                        }
                        error={errors.max_capacity}
                    >
                        <Input
                            type="number"
                            mono
                            min={Math.max(1, totalAllocated)}
                            max={1000000}
                            value={data.max_capacity}
                            invalid={Boolean(errors.max_capacity)}
                            onChange={(e) => setField('max_capacity', e.target.value)}
                            placeholder="e.g. 200"
                        />
                    </Field>
                </Card>

                <div className="space-y-3">
                    {data.tiers.map((tier, index) => {
                        const nameError = errors[`tiers.${index}.name`];
                        const priceError = errors[`tiers.${index}.price_sen`];
                        const capacityError = errors[`tiers.${index}.capacity`];
                        const maxOrderError = errors[`tiers.${index}.max_per_order`];
                        const descriptionError = errors[`tiers.${index}.description`];
                        const salesStartError = errors[`tiers.${index}.sales_start_at`];
                        const salesEndError = errors[`tiers.${index}.sales_end_at`];
                        const accessCodeError = errors[`tiers.${index}.access_code`];
                        const parsedCap = Number.parseInt(tier.capacity, 10) || 0;
                        const projectedRemaining = Math.max(0, parsedCap - tier.allocated);

                        return (
                            <Card key={tier.key} variant="inset" padding="sm" className="space-y-3">
                                <div className="flex flex-wrap items-center justify-between gap-2">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="font-mono text-xs font-medium text-ink-muted">
                                            Tier #{index + 1}
                                        </span>
                                        {!isCreate &&
                                            (tier.id !== null ? (
                                                <Badge tone={tier.allocated > 0 ? 'brand' : 'neutral'} mono>
                                                    {tier.allocated} sold/held · {projectedRemaining} left
                                                </Badge>
                                            ) : (
                                                <Badge tone="info">New</Badge>
                                            ))}
                                        {tier.is_hidden && (
                                            <Badge tone="warning">
                                                <Lock className="mr-1 h-3 w-3" />
                                                Hidden
                                            </Badge>
                                        )}
                                    </div>

                                    {tier.has_orders ? (
                                        <span className="inline-flex items-center gap-1 text-[11px] text-ink-subtle">
                                            <Lock className="h-3 w-3" />
                                            <span>Has orders · cannot delete</span>
                                        </span>
                                    ) : (
                                        data.tiers.length > 1 && (
                                            <Button variant="danger-ghost" size="xs" onClick={() => removeTier(index)}>
                                                <Trash2 className="h-3.5 w-3.5" />
                                                <span>Remove</span>
                                            </Button>
                                        )
                                    )}
                                </div>

                                <div className={cn('grid gap-3', data.is_free ? 'sm:grid-cols-3' : 'sm:grid-cols-4')}>
                                    <Field
                                        label="Tier Name"
                                        error={nameError}
                                        className={data.is_free ? 'sm:col-span-1' : 'sm:col-span-2'}
                                    >
                                        <Input
                                            type="text"
                                            required
                                            value={tier.name}
                                            invalid={Boolean(nameError)}
                                            onChange={(e) => updateTier(index, { name: e.target.value })}
                                        />
                                    </Field>

                                    {!data.is_free && (
                                        <Field label={`Price (${data.currency})`} error={priceError}>
                                            <Input
                                                type="number"
                                                mono
                                                min={0}
                                                step={isZeroDecimalCurrency(data.currency) ? '1' : '0.01'}
                                                required
                                                value={tier.price_major}
                                                invalid={Boolean(priceError)}
                                                onChange={(e) => updateTier(index, { price_major: e.target.value })}
                                            />
                                        </Field>
                                    )}

                                    <Field
                                        label="Capacity"
                                        hint={tier.allocated > 0 ? `Min ${tier.allocated} claimed` : undefined}
                                        error={capacityError}
                                    >
                                        <Input
                                            type="number"
                                            mono
                                            min={Math.max(1, tier.allocated)}
                                            max={100000}
                                            required
                                            value={tier.capacity}
                                            invalid={Boolean(capacityError)}
                                            onChange={(e) => updateTier(index, { capacity: e.target.value })}
                                        />
                                    </Field>

                                    {data.is_free && (
                                        <Field label="Max / Order" error={maxOrderError}>
                                            <Input
                                                type="number"
                                                mono
                                                min={1}
                                                max={20}
                                                required
                                                value={tier.max_per_order}
                                                invalid={Boolean(maxOrderError)}
                                                onChange={(e) => updateTier(index, { max_per_order: e.target.value })}
                                            />
                                        </Field>
                                    )}
                                </div>

                                <div className={cn('grid gap-3', data.is_free ? 'sm:grid-cols-1' : 'sm:grid-cols-4')}>
                                    <Field
                                        label="Tier Perks / Description (Optional)"
                                        error={descriptionError}
                                        className={data.is_free ? undefined : 'sm:col-span-3'}
                                    >
                                        <Input
                                            type="text"
                                            value={tier.description}
                                            invalid={Boolean(descriptionError)}
                                            onChange={(e) => updateTier(index, { description: e.target.value })}
                                            placeholder={
                                                isCreate ? 'e.g. Front-row seating + welcome drink' : undefined
                                            }
                                        />
                                    </Field>

                                    {!data.is_free && (
                                        <Field label="Max / Order" error={maxOrderError}>
                                            <Input
                                                type="number"
                                                mono
                                                min={1}
                                                max={20}
                                                required
                                                value={tier.max_per_order}
                                                invalid={Boolean(maxOrderError)}
                                                onChange={(e) => updateTier(index, { max_per_order: e.target.value })}
                                            />
                                        </Field>
                                    )}
                                </div>

                                <div className="space-y-3 border-t border-line/70 pt-3">
                                    <div className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-wider text-ink-subtle">
                                        <CalendarClock aria-hidden="true" className="h-3.5 w-3.5" />
                                        <span>Sales Window &amp; Access Control</span>
                                    </div>

                                    <div className="grid gap-3 sm:grid-cols-2">
                                        <Field label="Sales Start (Optional)" error={salesStartError}>
                                            <Input
                                                type="datetime-local"
                                                mono
                                                controlSize="sm"
                                                value={tier.sales_start_at}
                                                invalid={Boolean(salesStartError)}
                                                onChange={(e) => updateTier(index, { sales_start_at: e.target.value })}
                                            />
                                        </Field>

                                        <Field label="Sales End (Optional)" error={salesEndError}>
                                            <Input
                                                type="datetime-local"
                                                mono
                                                controlSize="sm"
                                                value={tier.sales_end_at}
                                                invalid={Boolean(salesEndError)}
                                                onChange={(e) => updateTier(index, { sales_end_at: e.target.value })}
                                            />
                                        </Field>
                                    </div>

                                    <div className="grid gap-3 sm:grid-cols-2 sm:items-end">
                                        <label className="flex cursor-pointer items-center gap-2.5 rounded-xl border border-line bg-surface px-3 py-2 text-xs text-ink-secondary">
                                            <input
                                                type="checkbox"
                                                checked={tier.is_hidden}
                                                onChange={(e) =>
                                                    updateTier(index, {
                                                        is_hidden: e.target.checked,
                                                        access_code: e.target.checked ? tier.access_code : '',
                                                    })
                                                }
                                                className="h-4 w-4 rounded border-line-strong accent-brand"
                                            />
                                            <span>Hidden / Invite-only tier</span>
                                        </label>

                                        {tier.is_hidden && (
                                            <Field
                                                label="Access Code"
                                                hint="Letters, numbers, hyphens, underscores."
                                                error={accessCodeError}
                                            >
                                                <Input
                                                    type="text"
                                                    mono
                                                    controlSize="sm"
                                                    required
                                                    maxLength={40}
                                                    value={tier.access_code}
                                                    invalid={Boolean(accessCodeError)}
                                                    onChange={(e) =>
                                                        updateTier(index, {
                                                            access_code: e.target.value.toUpperCase(),
                                                        })
                                                    }
                                                    placeholder="e.g. SPEAKER-VIP"
                                                />
                                            </Field>
                                        )}
                                    </div>
                                </div>
                            </Card>
                        );
                    })}
                </div>
            </div>

            {isCreate && visibilitySection}

            <div className="flex items-center justify-end gap-3 border-t border-line pt-5">
                <ButtonLink href={cancelHref} variant="ghost" size="md">
                    Cancel
                </ButtonLink>
                <Button type="submit" disabled={processing} size="md">
                    {processing ? processingLabel : submitLabel}
                </Button>
            </div>
        </form>
    );
}
