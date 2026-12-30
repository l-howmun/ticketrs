import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { AlertTriangle, ArrowLeft, Image as ImageIcon, QrCode, Trash2, Upload } from 'lucide-react';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import EventForm, { buildEventPayload, type EventFormTier, type EventFormValues } from '../../components/EventForm';
import { Badge, Banner, Button, Card, Field, FileInput, SectionLabel } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { isZeroDecimalCurrency, type EventRecord, type SharedPageProps } from '../../types/ticketing';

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
    canDeleteEvent?: boolean;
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

function formatMajorPrice(priceSen: number, currency: string): string {
    if (isZeroDecimalCurrency(currency)) {
        return String(priceSen);
    }
    const major = priceSen / 100;
    return Number.isInteger(major) ? String(major) : major.toFixed(2);
}

export default function Edit({
    event,
    tiers,
    canPublishEvents = true,
    canDeleteEvent = true,
    schedule,
    activity,
    media,
}: Props) {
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

    const { data, setData, put, processing, errors, transform } = useForm<EventFormValues>({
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
        tax_label: event.tax_label ?? '',
        tax_rate_pct:
            event.tax_rate_bps && event.tax_rate_bps > 0 ? String(Number((event.tax_rate_bps / 100).toFixed(2))) : '',
        tax_inclusive: Boolean(event.tax_inclusive),
        send_reminders: event.send_reminders ?? true,
        published: event.published,
        cover_image: null,
        payment_qr: null,
        tiers: tiers.map((tier): EventFormTier => ({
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

    function handleSubmit(formEvent: FormEvent) {
        formEvent.preventDefault();
        transform((values) => buildEventPayload(values, true) as unknown as EventFormValues);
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
                    <EventForm
                        mode="edit"
                        data={data}
                        errors={errorMap}
                        processing={processing}
                        canPublishEvents={canPublishEvents}
                        cancelHref={`/dashboard/events/${event.slug}`}
                        submitLabel="Save Changes"
                        processingLabel="Saving..."
                        totalAllocated={totalAllocated}
                        setField={setData}
                        onSubmit={handleSubmit}
                    />
                </Card>

                {canDeleteEvent && (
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
                )}
            </div>
        </AppLayout>
    );
}
