import { Head, Link, useForm, usePage } from '@inertiajs/react';
import {
    AlertTriangle,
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
    Upload,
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
    type EventRecord,
    type SharedPageProps,
} from '../../types/ticketing';

const MAX_TIERS = 10;

interface EditTierRow {
    id: number;
    name: string;
    description: string | null;
    price_sen: number;
    capacity: number;
    remaining: number;
    allocated: number;
    max_per_order: number;
    sort_order: number;
    has_orders: boolean;
    sales_start_at_local: string | null;
    sales_end_at_local: string | null;
    is_hidden: boolean;
    access_code: string | null;
}

interface Props {
    event: EventRecord;
    tiers: EditTierRow[];
    canPublishEvents?: boolean;
    schedule: {
        startsAtLocal: string;
        endsAtLocal: string | null;
    };
    activity: {
        ordersCount: number;
        ticketsCount: number;
        totalAllocated?: number;
    };
    media: {
        coverImageUrl: string | null;
        paymentQrUrl: string | null;
        organizerDefaultPaymentQrUrl: string | null;
    };
}

interface EditableTier {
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

function makeTierKey(): string {
    return `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

function formatMajorPrice(priceSen: number, currency: string): string {
    if (isZeroDecimalCurrency(currency)) {
        return String(priceSen);
    }
    const major = priceSen / 100;
    return Number.isInteger(major) ? String(major) : major.toFixed(2);
}

export default function Edit({ event, tiers, canPublishEvents = true, schedule, activity, media }: Props) {
    const { props } = usePage<SharedPageProps>();
    const [confirmingDelete, setConfirmingDelete] = useState(false);

    const coverInputRef = useRef<HTMLInputElement | null>(null);
    const qrInputRef = useRef<HTMLInputElement | null>(null);
    const coverForm = useForm<{ cover_image: File | null }>({ cover_image: null });
    const removeCoverForm = useForm({});
    const qrForm = useForm<{ payment_qr: File | null }>({ payment_qr: null });
    const removeQrForm = useForm({});
    const [coverPreviewUrl, setCoverPreviewUrl] = useState<string | null>(null);
    const [qrPreviewUrl, setQrPreviewUrl] = useState<string | null>(null);

    useEffect(() => {
        if (!coverForm.data.cover_image) {
            setCoverPreviewUrl(null);
            return;
        }
        const objectUrl = URL.createObjectURL(coverForm.data.cover_image);
        setCoverPreviewUrl(objectUrl);
        return () => URL.revokeObjectURL(objectUrl);
    }, [coverForm.data.cover_image]);

    useEffect(() => {
        if (!qrForm.data.payment_qr) {
            setQrPreviewUrl(null);
            return;
        }
        const objectUrl = URL.createObjectURL(qrForm.data.payment_qr);
        setQrPreviewUrl(objectUrl);
        return () => URL.revokeObjectURL(objectUrl);
    }, [qrForm.data.payment_qr]);

    const hasActivity = activity.ordersCount > 0 || activity.ticketsCount > 0;
    const totalAllocated = activity.totalAllocated ?? tiers.reduce((sum, tier) => sum + Math.max(0, tier.allocated), 0);
    const timezoneOptions = getTimezoneOptions(event.timezone);

    const { data, setData, put, processing, errors, transform } = useForm({
        title: event.title,
        description: event.description,
        venue: event.venue,
        city: event.city,
        organizer_name: event.organizer_name,
        starts_at: schedule.startsAtLocal,
        ends_at: schedule.endsAtLocal ?? '',
        timezone: event.timezone || 'Asia/Kuala_Lumpur',
        currency: event.currency || 'MYR',
        is_free: event.is_free,
        payment_provider: event.payment_provider === 'free' ? 'manual_qr' : event.payment_provider || 'manual_qr',
        payment_reference: event.payment_reference ?? '',
        payment_instructions: event.payment_instructions ?? '',
        max_capacity: event.max_capacity != null ? String(event.max_capacity) : '',
        send_reminders: event.send_reminders ?? true,
        published: event.published,
        tiers: tiers.map((tier): EditableTier => ({
            key: `existing-${tier.id}`,
            id: tier.id,
            name: tier.name,
            description: tier.description ?? '',
            price_major: formatMajorPrice(tier.price_sen, event.currency || 'MYR'),
            capacity: String(tier.capacity),
            max_per_order: String(tier.max_per_order),
            allocated: tier.allocated,
            has_orders: tier.has_orders,
            sales_start_at: tier.sales_start_at_local ?? '',
            sales_end_at: tier.sales_end_at_local ?? '',
            is_hidden: tier.is_hidden,
            access_code: tier.access_code ?? '',
        })),
    });

    const deleteForm = useForm({});

    const errorMap = errors as Record<string, string | undefined>;
    const deleteErrorMap = deleteForm.errors as Record<string, string | undefined>;
    const deleteError = deleteErrorMap.event ?? errorMap.event;

    function updateTier(index: number, patch: Partial<EditableTier>) {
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
                id: null,
                name: `Tier ${data.tiers.length + 1}`,
                description: '',
                price_major: data.is_free ? '0' : '50',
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
        setData(
            'tiers',
            data.tiers.filter((_, idx) => idx !== index),
        );
    }

    function handleSubmit(formEvent: FormEvent) {
        formEvent.preventDefault();

        transform((values) => {
            const parsedMaxCapacity = Number.parseInt(values.max_capacity.trim(), 10);
            return {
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
                    id: tier.id,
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
        });

        put(`/dashboard/events/${event.slug}`);
    }

    function handleDelete() {
        deleteForm.delete(`/dashboard/events/${event.slug}`, {
            preserveScroll: true,
        });
    }

    function uploadCoverImage(e: FormEvent) {
        e.preventDefault();
        if (!coverForm.data.cover_image) {
            return;
        }
        coverForm.post(`/dashboard/events/${event.slug}/cover-image`, {
            preserveScroll: true,
            onSuccess: () => {
                coverForm.reset();
                if (coverInputRef.current) {
                    coverInputRef.current.value = '';
                }
            },
        });
    }

    function removeCoverImage() {
        removeCoverForm.delete(`/dashboard/events/${event.slug}/cover-image`, {
            preserveScroll: true,
        });
    }

    function uploadPaymentQr(e: FormEvent) {
        e.preventDefault();
        if (!qrForm.data.payment_qr) {
            return;
        }
        qrForm.post(`/dashboard/events/${event.slug}/payment-qr`, {
            preserveScroll: true,
            onSuccess: () => {
                qrForm.reset();
                if (qrInputRef.current) {
                    qrInputRef.current.value = '';
                }
            },
        });
    }

    function removePaymentQr() {
        removeQrForm.delete(`/dashboard/events/${event.slug}/payment-qr`, {
            preserveScroll: true,
        });
    }

    return (
        <AppLayout>
            <Head title={`Edit ${event.title} — ${props.site?.name ?? 'TicketRS'}`} />

            <div className="mx-auto max-w-2xl">
                <Link
                    href={`/dashboard/events/${event.slug}`}
                    className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                >
                    <ArrowLeft className="h-4 w-4" />
                    <span>Back to Event Management</span>
                </Link>

                <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
                    <div>
                        <div className="flex flex-wrap items-center gap-2">
                            <h1 className="text-2xl font-semibold tracking-tight text-ink">Edit Event</h1>
                            <Badge tone={data.published ? 'success' : 'warning'}>
                                {data.published ? 'Published' : 'Draft'}
                            </Badge>
                        </div>
                        <p className="mt-1 text-sm text-ink-muted">
                            Update schedule, pricing, publishing visibility, and ticket tier inventory.
                        </p>
                    </div>
                </div>

                <Card padding="md" className="mt-6 space-y-6">
                    <div>
                        <SectionLabel>Event Media &amp; Manual Payment QR</SectionLabel>
                        <p className="mt-1 text-xs text-ink-muted">
                            Upload a cover image for event cards and OpenGraph social previews, plus an optional
                            event-specific bank QR image.
                        </p>
                    </div>

                    <div className="grid gap-6 sm:grid-cols-2">
                        <form onSubmit={uploadCoverImage} className="space-y-3">
                            <div className="flex items-center justify-between gap-2">
                                <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-ink">
                                    <ImageIcon className="h-3.5 w-3.5 text-brand-text" />
                                    <span>Event Cover Image</span>
                                </span>
                                {media.coverImageUrl && <Badge tone="success">Uploaded</Badge>}
                            </div>

                            {coverPreviewUrl || media.coverImageUrl ? (
                                <div className="aspect-[16/9] overflow-hidden rounded-xl border border-line bg-surface-inset">
                                    <img
                                        src={coverPreviewUrl ?? media.coverImageUrl ?? ''}
                                        alt="Event cover preview"
                                        className="h-full w-full object-cover"
                                    />
                                </div>
                            ) : (
                                <div className="flex aspect-[16/9] items-center justify-center rounded-xl border border-dashed border-line bg-surface-inset px-4 text-center text-xs text-ink-subtle">
                                    No cover image uploaded yet (16:9 recommended).
                                </div>
                            )}

                            <Field label="PNG, JPEG, WebP · max 5 MB" error={coverForm.errors.cover_image}>
                                <FileInput
                                    ref={coverInputRef}
                                    accept="image/png,image/jpeg,image/webp"
                                    onChange={(e) => coverForm.setData('cover_image', e.target.files?.[0] ?? null)}
                                />
                            </Field>

                            <div className="flex items-center gap-2">
                                <Button
                                    type="submit"
                                    variant="secondary"
                                    size="sm"
                                    fullWidth
                                    disabled={coverForm.processing || !coverForm.data.cover_image}
                                >
                                    <Upload className="h-3.5 w-3.5" />
                                    <span>
                                        {coverForm.processing
                                            ? 'Uploading...'
                                            : media.coverImageUrl
                                              ? 'Replace Cover'
                                              : 'Upload Cover'}
                                    </span>
                                </Button>

                                {media.coverImageUrl && (
                                    <Button
                                        variant="danger-ghost"
                                        size="sm"
                                        disabled={removeCoverForm.processing}
                                        onClick={removeCoverImage}
                                    >
                                        <Trash2 className="h-3.5 w-3.5" />
                                        <span>Remove</span>
                                    </Button>
                                )}
                            </div>
                        </form>

                        <form onSubmit={uploadPaymentQr} className="space-y-3">
                            <div className="flex items-center justify-between gap-2">
                                <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-ink">
                                    <QrCode className="h-3.5 w-3.5 text-brand-text" />
                                    <span>Event Manual Payment QR</span>
                                </span>
                                {media.paymentQrUrl ? (
                                    <Badge tone="success">Event QR</Badge>
                                ) : media.organizerDefaultPaymentQrUrl ? (
                                    <Badge tone="neutral">Using Default</Badge>
                                ) : null}
                            </div>

                            {qrPreviewUrl || media.paymentQrUrl || media.organizerDefaultPaymentQrUrl ? (
                                <div className="flex aspect-[16/9] flex-col items-center justify-center rounded-xl border border-line bg-surface-inset p-3">
                                    <div className="rounded-xl bg-white p-2 shadow-sm">
                                        <img
                                            src={
                                                qrPreviewUrl ??
                                                media.paymentQrUrl ??
                                                media.organizerDefaultPaymentQrUrl ??
                                                ''
                                            }
                                            alt="Payment QR preview"
                                            className="h-28 w-28 object-contain"
                                        />
                                    </div>
                                    {!qrPreviewUrl && !media.paymentQrUrl && media.organizerDefaultPaymentQrUrl && (
                                        <span className="mt-1.5 text-[11px] text-ink-muted">
                                            Inherited from organizer settings
                                        </span>
                                    )}
                                </div>
                            ) : (
                                <div className="flex aspect-[16/9] items-center justify-center rounded-xl border border-dashed border-line bg-surface-inset px-4 text-center text-xs text-ink-subtle">
                                    No event or default payment QR uploaded yet.
                                </div>
                            )}

                            <Field label="PNG, JPEG, WebP · max 2 MB" error={qrForm.errors.payment_qr}>
                                <FileInput
                                    ref={qrInputRef}
                                    accept="image/png,image/jpeg,image/webp"
                                    onChange={(e) => qrForm.setData('payment_qr', e.target.files?.[0] ?? null)}
                                />
                            </Field>

                            <div className="flex items-center gap-2">
                                <Button
                                    type="submit"
                                    variant="secondary"
                                    size="sm"
                                    fullWidth
                                    disabled={qrForm.processing || !qrForm.data.payment_qr}
                                >
                                    <Upload className="h-3.5 w-3.5" />
                                    <span>
                                        {qrForm.processing
                                            ? 'Uploading...'
                                            : media.paymentQrUrl
                                              ? 'Replace QR'
                                              : 'Upload QR'}
                                    </span>
                                </Button>

                                {media.paymentQrUrl && (
                                    <Button
                                        variant="danger-ghost"
                                        size="sm"
                                        disabled={removeQrForm.processing}
                                        onClick={removePaymentQr}
                                    >
                                        <Trash2 className="h-3.5 w-3.5" />
                                        <span>Remove</span>
                                    </Button>
                                )}
                            </div>
                        </form>
                    </div>
                </Card>

                <Card padding="md" className="mt-6">
                    <form onSubmit={handleSubmit} className="space-y-6">
                        <div className="space-y-3">
                            <SectionLabel>Publishing Status</SectionLabel>
                            {!canPublishEvents && (
                                <Banner tone="warning">
                                    Your organizer account is pending admin approval. Keep this event as a{' '}
                                    <strong>Draft</strong> until approved.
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
                                        <div className="text-sm font-semibold text-ink">Published</div>
                                        <div className="mt-0.5 text-xs text-ink-muted">
                                            Visible in public listings and open for ticket reservations.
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
                                        <div className="text-sm font-semibold text-ink">Draft (Unpublished)</div>
                                        <div className="mt-0.5 text-xs text-ink-muted">
                                            Hidden from guests and checkout paused. Only you can preview.
                                        </div>
                                    </div>
                                </button>
                            </div>
                        </div>

                        <div className="border-t border-line pt-5">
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
                                        Forces all tier prices to 0 with instant signed QR passes.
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
                                />
                            </Field>

                            <Field label="Description" error={errors.description}>
                                <Textarea
                                    required
                                    rows={3}
                                    value={data.description}
                                    invalid={Boolean(errors.description)}
                                    onChange={(e) => setData('description', e.target.value)}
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
                                    />
                                </Field>

                                <Field label="City" error={errors.city}>
                                    <Input
                                        type="text"
                                        required
                                        value={data.city}
                                        invalid={Boolean(errors.city)}
                                        onChange={(e) => setData('city', e.target.value)}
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
                                    hint={
                                        totalAllocated > 0
                                            ? `Min ${totalAllocated} already sold or held across all tiers. Leave blank to use the sum of tier capacities.`
                                            : 'Limits total tickets sold across all tiers combined (including hidden tiers). Leave blank to use the sum of tier capacities.'
                                    }
                                    error={errorMap.max_capacity}
                                >
                                    <Input
                                        type="number"
                                        mono
                                        min={Math.max(1, totalAllocated)}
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
                                    const parsedCap = Number.parseInt(tier.capacity, 10) || 0;
                                    const projectedRemaining = Math.max(0, parsedCap - tier.allocated);

                                    return (
                                        <Card key={tier.key} variant="inset" padding="sm" className="space-y-3">
                                            <div className="flex flex-wrap items-center justify-between gap-2">
                                                <div className="flex flex-wrap items-center gap-2">
                                                    <span className="font-mono text-xs font-medium text-ink-muted">
                                                        Tier #{index + 1}
                                                    </span>
                                                    {tier.id !== null ? (
                                                        <Badge tone={tier.allocated > 0 ? 'brand' : 'neutral'} mono>
                                                            {tier.allocated} sold/held · {projectedRemaining} left
                                                        </Badge>
                                                    ) : (
                                                        <Badge tone="info">New</Badge>
                                                    )}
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
                                                        <Button
                                                            variant="danger-ghost"
                                                            size="xs"
                                                            onClick={() => removeTier(index)}
                                                        >
                                                            <Trash2 className="h-3.5 w-3.5" />
                                                            <span>Remove</span>
                                                        </Button>
                                                    )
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

                                                <Field
                                                    label="Capacity"
                                                    hint={
                                                        tier.allocated > 0 ? `Min ${tier.allocated} claimed` : undefined
                                                    }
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

                        <div className="flex items-center justify-end gap-3 border-t border-line pt-5">
                            <ButtonLink href={`/dashboard/events/${event.slug}`} variant="ghost" size="md">
                                Cancel
                            </ButtonLink>
                            <Button type="submit" disabled={processing} size="md">
                                {processing ? 'Saving...' : 'Save Changes'}
                            </Button>
                        </div>
                    </form>
                </Card>

                <Card padding="md" className="mt-6 border-danger/30">
                    <div className="flex items-center gap-2">
                        <AlertTriangle className="h-4 w-4 text-danger-soft" />
                        <SectionLabel className="text-danger-soft">Danger Zone — Delete Event</SectionLabel>
                    </div>

                    {deleteError && (
                        <Banner tone="danger" role="alert" className="mt-4">
                            {deleteError}
                        </Banner>
                    )}

                    {hasActivity ? (
                        <div className="mt-4 space-y-3">
                            <Banner tone="warning">
                                This event already has{' '}
                                <span className="font-mono tabular-nums">{activity.ordersCount}</span> order(s) and{' '}
                                <span className="font-mono tabular-nums">{activity.ticketsCount}</span> issued
                                ticket(s). To protect attendee records, deletion is disabled — switch the event to{' '}
                                <strong>Draft (Unpublished)</strong> above instead.
                            </Banner>
                            <div className="flex justify-end">
                                <Button variant="danger" size="sm" disabled>
                                    <Trash2 className="h-3.5 w-3.5" />
                                    <span>Delete Event</span>
                                </Button>
                            </div>
                        </div>
                    ) : (
                        <div className="mt-3 flex flex-wrap items-center justify-between gap-4">
                            <p className="max-w-md text-xs leading-relaxed text-ink-muted">
                                This event has no orders or issued tickets yet. Permanently deleting it removes the
                                event and all of its ticket tiers immediately.
                            </p>

                            {confirmingDelete ? (
                                <div className="flex items-center gap-2">
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        disabled={deleteForm.processing}
                                        onClick={() => setConfirmingDelete(false)}
                                    >
                                        Cancel
                                    </Button>
                                    <Button
                                        variant="danger"
                                        size="sm"
                                        disabled={deleteForm.processing}
                                        onClick={handleDelete}
                                    >
                                        <Trash2 className="h-3.5 w-3.5" />
                                        <span>
                                            {deleteForm.processing ? 'Deleting...' : 'Confirm Permanent Delete'}
                                        </span>
                                    </Button>
                                </div>
                            ) : (
                                <Button variant="danger" size="sm" onClick={() => setConfirmingDelete(true)}>
                                    <Trash2 className="h-3.5 w-3.5" />
                                    <span>Delete Event</span>
                                </Button>
                            )}
                        </div>
                    )}
                </Card>
            </div>
        </AppLayout>
    );
}
