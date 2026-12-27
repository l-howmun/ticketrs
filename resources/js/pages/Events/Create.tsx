import { Head, Link, useForm, usePage } from '@inertiajs/react';
import {
    ArrowLeft,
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
import { useEffect, useRef, useState, type FormEvent } from 'react';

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
} from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import {
    getTimezoneOptions,
    isZeroDecimalCurrency,
    SUPPORTED_CURRENCIES,
    type SharedPageProps,
} from '../../types/ticketing';

const MAX_TIERS = 10;

interface Props {
    defaults: {
        organizerName: string;
        city: string;
        currency: string;
        timezone: string;
        startsAt: string;
        paymentProvider: string;
        paymentInstructions: string | null;
        defaultPaymentQrUrl: string | null;
        canPublishEvents?: boolean;
    };
}

interface DraftTier {
    key: string;
    name: string;
    description: string;
    price_major: string;
    capacity: string;
    max_per_order: string;
    sales_start_at: string;
    sales_end_at: string;
    is_hidden: boolean;
    access_code: string;
}

function makeTierKey(): string {
    return `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export default function Create({ defaults }: Props) {
    const { props } = usePage<SharedPageProps>();
    const canPublishEvents = defaults.canPublishEvents ?? true;
    const defaultTimezone = defaults.timezone || props.site?.defaultTimezone || 'Asia/Kuala_Lumpur';
    const timezoneOptions = getTimezoneOptions(defaultTimezone);

    const { data, setData, post, processing, errors, transform } = useForm({
        title: '',
        description: '',
        venue: '',
        city: defaults.city ?? props.site?.defaultCity ?? '',
        organizer_name: defaults.organizerName || '',
        starts_at: defaults.startsAt || '',
        ends_at: '',
        timezone: defaultTimezone,
        currency: defaults.currency || props.site?.defaultCurrency || 'MYR',
        is_free: defaults.paymentProvider === 'free',
        payment_provider: defaults.paymentProvider === 'free' ? 'manual_qr' : defaults.paymentProvider || 'manual_qr',
        payment_reference: '',
        payment_instructions: defaults.paymentInstructions ?? '',
        max_capacity: '',
        send_reminders: true,
        published: canPublishEvents,
        cover_image: null as File | null,
        payment_qr: null as File | null,
        tiers: [
            {
                key: 'tier-1',
                name: 'General Admission',
                description: 'Standard entry with signed QR pass',
                price_major: '35',
                capacity: '50',
                max_per_order: '5',
                sales_start_at: '',
                sales_end_at: '',
                is_hidden: false,
                access_code: '',
            },
        ] as DraftTier[],
    });

    const errorMap = errors as Record<string, string | undefined>;
    const coverInputRef = useRef<HTMLInputElement | null>(null);
    const qrInputRef = useRef<HTMLInputElement | null>(null);
    const [coverPreviewUrl, setCoverPreviewUrl] = useState<string | null>(null);
    const [qrPreviewUrl, setQrPreviewUrl] = useState<string | null>(null);

    useEffect(() => {
        if (!data.cover_image) {
            setCoverPreviewUrl(null);
            return;
        }
        const objectUrl = URL.createObjectURL(data.cover_image);
        setCoverPreviewUrl(objectUrl);
        return () => URL.revokeObjectURL(objectUrl);
    }, [data.cover_image]);

    useEffect(() => {
        if (!data.payment_qr) {
            setQrPreviewUrl(null);
            return;
        }
        const objectUrl = URL.createObjectURL(data.payment_qr);
        setQrPreviewUrl(objectUrl);
        return () => URL.revokeObjectURL(objectUrl);
    }, [data.payment_qr]);

    function clearCoverImage() {
        setData('cover_image', null);
        if (coverInputRef.current) {
            coverInputRef.current.value = '';
        }
    }

    function clearPaymentQr() {
        setData('payment_qr', null);
        if (qrInputRef.current) {
            qrInputRef.current.value = '';
        }
    }

    function updateTier(index: number, patch: Partial<DraftTier>) {
        setData(
            'tiers',
            data.tiers.map((tier, idx) => (idx === index ? { ...tier, ...patch } : tier)),
        );
    }

    function addTier() {
        if (data.tiers.length >= MAX_TIERS) {
            return;
        }
        setData('tiers', [
            ...data.tiers,
            {
                key: makeTierKey(),
                name: `Tier ${data.tiers.length + 1}`,
                description: '',
                price_major: data.is_free ? '0' : '80',
                capacity: '25',
                max_per_order: '5',
                sales_start_at: '',
                sales_end_at: '',
                is_hidden: false,
                access_code: '',
            },
        ]);
    }

    function removeTier(index: number) {
        if (data.tiers.length <= 1) {
            return;
        }
        setData(
            'tiers',
            data.tiers.filter((_, idx) => idx !== index),
        );
    }

    function handleSubmit(event: FormEvent) {
        event.preventDefault();

        transform((values) => {
            const parsedMaxCapacity = Number.parseInt(values.max_capacity.trim(), 10);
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
                send_reminders: values.send_reminders,
                published: values.published,
                tiers: values.tiers.map((tier) => ({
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
                })),
            };

            if (values.cover_image) {
                payload.cover_image = values.cover_image;
            }
            if (!values.is_free && values.payment_qr) {
                payload.payment_qr = values.payment_qr;
            }

            return payload;
        });

        post('/events');
    }

    return (
        <AppLayout>
            <Head title={`Host an Event — ${props.site?.name ?? 'TicketRS'}`} />

            <div className="mx-auto max-w-2xl">
                <Link
                    href="/dashboard"
                    className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                >
                    <ArrowLeft className="h-4 w-4" />
                    <span>Back to Organizer Dashboard</span>
                </Link>

                <div className="mt-4">
                    <h1 className="text-2xl font-semibold tracking-tight text-ink">Launch a New Event</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        Schedule your event, configure up to {MAX_TIERS} ticket tiers, and publish live or save as a
                        draft.
                    </p>
                </div>

                <Card padding="md" className="mt-6">
                    <form onSubmit={handleSubmit} className="space-y-6">
                        <div>
                            <SectionLabel className="mb-2.5">Event Pricing Mode</SectionLabel>
                            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                                <button
                                    type="button"
                                    aria-pressed={data.is_free}
                                    onClick={() => setData('is_free', true)}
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
                                        No payment setup. Instant signed QR passes.
                                    </span>
                                </button>

                                <button
                                    type="button"
                                    aria-pressed={!data.is_free}
                                    onClick={() => setData('is_free', false)}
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
                                    onChange={(e) => setData('title', e.target.value)}
                                    placeholder="e.g. Saturday Pickleball Social or Tech Meetup #5"
                                />
                            </Field>

                            <Field label="Description" error={errors.description}>
                                <Textarea
                                    required
                                    rows={3}
                                    value={data.description}
                                    invalid={Boolean(errors.description)}
                                    onChange={(e) => setData('description', e.target.value)}
                                    placeholder="What's included, dress code, parking info..."
                                />
                            </Field>

                            <div className="grid gap-4 sm:grid-cols-2">
                                <Field label="Venue" error={errors.venue}>
                                    <Input
                                        type="text"
                                        required
                                        value={data.venue}
                                        invalid={Boolean(errors.venue)}
                                        onChange={(e) => setData('venue', e.target.value)}
                                        placeholder="e.g. PJ Arena Hall B"
                                    />
                                </Field>

                                <Field label="City" error={errors.city}>
                                    <Input
                                        type="text"
                                        required
                                        value={data.city}
                                        invalid={Boolean(errors.city)}
                                        onChange={(e) => setData('city', e.target.value)}
                                        placeholder="Kuala Lumpur"
                                    />
                                </Field>
                            </div>

                            <Field label="Organizer / Club Name" error={errors.organizer_name}>
                                <Input
                                    type="text"
                                    required
                                    value={data.organizer_name}
                                    invalid={Boolean(errors.organizer_name)}
                                    onChange={(e) => setData('organizer_name', e.target.value)}
                                />
                            </Field>

                            <Field
                                label="Event Cover Image (Optional)"
                                hint="PNG, JPEG, or WebP · max 5 MB · 16:9 recommended for WhatsApp, Telegram, Discord, and X previews."
                                error={errorMap.cover_image}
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
                                                onClick={clearCoverImage}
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
                                            onChange={(e) => setData('cover_image', e.target.files?.[0] ?? null)}
                                        />
                                        {!coverPreviewUrl && (
                                            <ImageIcon className="hidden h-5 w-5 shrink-0 text-ink-subtle sm:block" />
                                        )}
                                    </div>
                                </div>
                            </Field>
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
                                        onChange={(e) => setData('starts_at', e.target.value)}
                                    />
                                </Field>

                                <Field label="Ends At (Optional)" error={errors.ends_at}>
                                    <Input
                                        type="datetime-local"
                                        mono
                                        value={data.ends_at}
                                        invalid={Boolean(errors.ends_at)}
                                        onChange={(e) => setData('ends_at', e.target.value)}
                                    />
                                </Field>
                            </div>

                            <Field label="Event Timezone" error={errors.timezone}>
                                <Select
                                    value={data.timezone}
                                    invalid={Boolean(errors.timezone)}
                                    onChange={(e) => setData('timezone', e.target.value)}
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
                                    onChange={(e) => setData('send_reminders', e.target.checked)}
                                    className="mt-0.5 h-4 w-4 rounded border-line-strong accent-brand"
                                />
                                <span>
                                    <span className="block font-medium text-ink">
                                        Automated 24-hour email reminders
                                    </span>
                                    <span className="text-ink-muted">
                                        Automatically send paid ticket holders their signed QR pass and calendar invite
                                        24 hours before the event starts.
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
                                            onChange={(e) => setData('currency', e.target.value)}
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
                                            onChange={(e) => setData('payment_provider', e.target.value)}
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
                                            onChange={(e) => setData('payment_reference', e.target.value)}
                                            placeholder="e.g. DUITNOW-01"
                                        />
                                    </Field>
                                </div>

                                <Field
                                    label="Transfer / Payment Instructions shown to buyers"
                                    error={errors.payment_instructions}
                                >
                                    <Textarea
                                        rows={2}
                                        value={data.payment_instructions}
                                        invalid={Boolean(errors.payment_instructions)}
                                        onChange={(e) => setData('payment_instructions', e.target.value)}
                                        placeholder="e.g. Transfer via DuitNow QR and put your TK-XXXXXX code in reference. Organizer approves in 1 tap."
                                    />
                                </Field>

                                {(data.payment_provider === 'toyyibpay' || data.payment_provider === 'billplz') && (
                                    <Banner tone="neutral" className="text-xs">
                                        Hosted {data.payment_provider === 'toyyibpay' ? 'ToyyibPay' : 'Billplz'}{' '}
                                        checkout redirects buyers automatically for <strong>MYR</strong> events. Save
                                        your encrypted credentials in <strong>Organizer Dashboard</strong> (or set
                                        global env fallbacks).
                                    </Banner>
                                )}

                                {data.payment_provider === 'hitpay' && (
                                    <Banner tone="neutral" className="text-xs">
                                        Hosted HitPay checkout supports multi-currency regional rails (PayNow, DuitNow,
                                        FPX, GrabPay, and Cards). Save your encrypted API key and webhook salt in{' '}
                                        <strong>Organizer Dashboard</strong> (or set global env fallbacks).
                                    </Banner>
                                )}

                                {data.payment_provider === 'manual_qr' && (
                                    <Field
                                        label="Event Payment QR Image (Optional)"
                                        hint={
                                            defaults.defaultPaymentQrUrl
                                                ? 'Leave blank to inherit your default organizer QR, or upload an event-specific DuitNow / PayNow / PromptPay / Pix / UPI QR (PNG, JPEG, WebP · max 2 MB).'
                                                : 'Upload a DuitNow, PayNow, PromptPay, Pix, or UPI QR image (PNG, JPEG, WebP · max 2 MB).'
                                        }
                                        error={errorMap.payment_qr}
                                    >
                                        <div className="space-y-3">
                                            {(qrPreviewUrl || defaults.defaultPaymentQrUrl) && (
                                                <div className="flex flex-wrap items-center gap-4 rounded-xl border border-line bg-surface-inset p-3">
                                                    <div className="rounded-xl bg-white p-2 shadow-sm">
                                                        <img
                                                            src={qrPreviewUrl ?? defaults.defaultPaymentQrUrl ?? ''}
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
                                                            <Button variant="subtle" size="xs" onClick={clearPaymentQr}>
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
                                                onChange={(e) => setData('payment_qr', e.target.files?.[0] ?? null)}
                                            />
                                        </div>
                                    </Field>
                                )}
                            </div>
                        )}

                        <div className="space-y-4 border-t border-line pt-5">
                            <div className="flex items-center justify-between gap-2">
                                <div className="flex items-center gap-2">
                                    <SectionLabel>Ticket Tiers</SectionLabel>
                                    <Badge tone="neutral" mono>
                                        {data.tiers.length}/{MAX_TIERS}
                                    </Badge>
                                </div>
                                {data.tiers.length < MAX_TIERS && (
                                    <Button variant="subtle" size="xs" onClick={addTier}>
                                        <Plus className="h-3.5 w-3.5" />
                                        <span>Add Tier</span>
                                    </Button>
                                )}
                            </div>

                            {errorMap.tiers && (
                                <Banner tone="danger" role="alert">
                                    {errorMap.tiers}
                                </Banner>
                            )}

                            <Card variant="inset" padding="sm">
                                <Field
                                    label="Shared Event Capacity Cap (Optional)"
                                    hint="Limits total tickets sold across all tiers combined (including hidden tiers). Leave blank to use the sum of tier capacities."
                                    error={errorMap.max_capacity}
                                >
                                    <Input
                                        type="number"
                                        mono
                                        min={1}
                                        max={1000000}
                                        value={data.max_capacity}
                                        invalid={Boolean(errorMap.max_capacity)}
                                        onChange={(e) => setData('max_capacity', e.target.value)}
                                        placeholder="e.g. 200"
                                    />
                                </Field>
                            </Card>

                            <div className="space-y-3">
                                {data.tiers.map((tier, index) => {
                                    const nameError = errorMap[`tiers.${index}.name`];
                                    const priceError = errorMap[`tiers.${index}.price_sen`];
                                    const capacityError = errorMap[`tiers.${index}.capacity`];
                                    const maxOrderError = errorMap[`tiers.${index}.max_per_order`];
                                    const descriptionError = errorMap[`tiers.${index}.description`];
                                    const salesStartError = errorMap[`tiers.${index}.sales_start_at`];
                                    const salesEndError = errorMap[`tiers.${index}.sales_end_at`];
                                    const accessCodeError = errorMap[`tiers.${index}.access_code`];

                                    return (
                                        <Card key={tier.key} variant="inset" padding="sm" className="space-y-3">
                                            <div className="flex items-center justify-between gap-2">
                                                <div className="flex items-center gap-2">
                                                    <span className="font-mono text-xs font-medium text-ink-muted">
                                                        Tier #{index + 1}
                                                    </span>
                                                    {tier.is_hidden && (
                                                        <Badge tone="warning">
                                                            <Lock className="mr-1 h-3 w-3" />
                                                            Hidden
                                                        </Badge>
                                                    )}
                                                </div>
                                                {data.tiers.length > 1 && (
                                                    <Button
                                                        variant="danger-ghost"
                                                        size="xs"
                                                        onClick={() => removeTier(index)}
                                                    >
                                                        <Trash2 className="h-3.5 w-3.5" />
                                                        <span>Remove</span>
                                                    </Button>
                                                )}
                                            </div>

                                            <div
                                                className={cn(
                                                    'grid gap-3',
                                                    data.is_free ? 'sm:grid-cols-3' : 'sm:grid-cols-4',
                                                )}
                                            >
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
                                                            onChange={(e) =>
                                                                updateTier(index, { price_major: e.target.value })
                                                            }
                                                        />
                                                    </Field>
                                                )}

                                                <Field label="Capacity" error={capacityError}>
                                                    <Input
                                                        type="number"
                                                        mono
                                                        min={1}
                                                        max={100000}
                                                        required
                                                        value={tier.capacity}
                                                        invalid={Boolean(capacityError)}
                                                        onChange={(e) =>
                                                            updateTier(index, { capacity: e.target.value })
                                                        }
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
                                                            onChange={(e) =>
                                                                updateTier(index, { max_per_order: e.target.value })
                                                            }
                                                        />
                                                    </Field>
                                                )}
                                            </div>

                                            <div
                                                className={cn(
                                                    'grid gap-3',
                                                    data.is_free ? 'sm:grid-cols-1' : 'sm:grid-cols-4',
                                                )}
                                            >
                                                <Field
                                                    label="Tier Perks / Description (Optional)"
                                                    error={descriptionError}
                                                    className={data.is_free ? undefined : 'sm:col-span-3'}
                                                >
                                                    <Input
                                                        type="text"
                                                        value={tier.description}
                                                        invalid={Boolean(descriptionError)}
                                                        onChange={(e) =>
                                                            updateTier(index, { description: e.target.value })
                                                        }
                                                        placeholder="e.g. Front-row seating + welcome drink"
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
                                                            onChange={(e) =>
                                                                updateTier(index, { max_per_order: e.target.value })
                                                            }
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
                                                            onChange={(e) =>
                                                                updateTier(index, { sales_start_at: e.target.value })
                                                            }
                                                        />
                                                    </Field>

                                                    <Field label="Sales End (Optional)" error={salesEndError}>
                                                        <Input
                                                            type="datetime-local"
                                                            mono
                                                            controlSize="sm"
                                                            value={tier.sales_end_at}
                                                            invalid={Boolean(salesEndError)}
                                                            onChange={(e) =>
                                                                updateTier(index, { sales_end_at: e.target.value })
                                                            }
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
                                                                    access_code: e.target.checked
                                                                        ? tier.access_code
                                                                        : '',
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

                        <div className="space-y-3 border-t border-line pt-5">
                            <SectionLabel>Visibility</SectionLabel>
                            {!canPublishEvents && (
                                <Banner tone="warning">
                                    Your organizer account is pending admin approval. Save this event as a{' '}
                                    <strong>Draft</strong> now — publishing unlocks once approved.
                                </Banner>
                            )}
                            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                                <button
                                    type="button"
                                    disabled={!canPublishEvents}
                                    aria-pressed={data.published}
                                    onClick={() => canPublishEvents && setData('published', true)}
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
                                        <div className="text-sm font-semibold text-ink">Publish Immediately</div>
                                        <div className="mt-0.5 text-xs text-ink-muted">
                                            Listed publicly and open for reservations.
                                        </div>
                                    </div>
                                </button>

                                <button
                                    type="button"
                                    aria-pressed={!data.published}
                                    onClick={() => setData('published', false)}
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
                                        <div className="text-sm font-semibold text-ink">Save as Draft</div>
                                        <div className="mt-0.5 text-xs text-ink-muted">
                                            Hidden from guests until you publish it.
                                        </div>
                                    </div>
                                </button>
                            </div>
                        </div>

                        <div className="flex items-center justify-end gap-3 border-t border-line pt-5">
                            <ButtonLink href="/dashboard" variant="ghost" size="md">
                                Cancel
                            </ButtonLink>
                            <Button type="submit" disabled={processing} size="md">
                                {processing
                                    ? data.published
                                        ? 'Publishing...'
                                        : 'Saving draft...'
                                    : data.published
                                      ? 'Publish Event'
                                      : 'Save as Draft'}
                            </Button>
                        </div>
                    </form>
                </Card>
            </div>
        </AppLayout>
    );
}
