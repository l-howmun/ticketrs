import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import EventForm, { buildEventPayload, MAX_EVENT_TIERS, type EventFormValues } from '../../components/EventForm';
import { Card } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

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

export default function Create({ defaults }: Props) {
    const { props } = usePage<SharedPageProps>();
    const canPublishEvents = defaults.canPublishEvents ?? true;
    const defaultTimezone = defaults.timezone || props.site?.defaultTimezone || 'Asia/Kuala_Lumpur';

    const { data, setData, post, processing, errors, transform } = useForm<EventFormValues>({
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
        tax_label: '',
        tax_rate_pct: '',
        tax_inclusive: false,
        send_reminders: true,
        published: canPublishEvents,
        cover_image: null,
        payment_qr: null,
        tiers: [
            {
                key: 'tier-1',
                id: null,
                name: 'General Admission',
                description: 'Standard entry with signed QR pass',
                price_major: '35',
                capacity: '50',
                max_per_order: '5',
                allocated: 0,
                has_orders: false,
                sales_start_at: '',
                sales_end_at: '',
                is_hidden: false,
                access_code: '',
            },
        ],
    });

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

    function handleSubmit(event: FormEvent) {
        event.preventDefault();
        transform((values) => buildEventPayload(values, false) as unknown as EventFormValues);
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
                        Schedule your event, configure up to {MAX_EVENT_TIERS} ticket tiers, and publish live or save as
                        a draft.
                    </p>
                </div>

                <Card padding="md" className="mt-6">
                    <EventForm
                        mode="create"
                        data={data}
                        errors={errors as Record<string, string | undefined>}
                        processing={processing}
                        canPublishEvents={canPublishEvents}
                        cancelHref="/dashboard"
                        submitLabel={data.published ? 'Publish Event' : 'Save as Draft'}
                        processingLabel={data.published ? 'Publishing...' : 'Saving draft...'}
                        defaultPaymentQrUrl={defaults.defaultPaymentQrUrl}
                        coverPreviewUrl={coverPreviewUrl}
                        qrPreviewUrl={qrPreviewUrl}
                        coverInputRef={coverInputRef}
                        qrInputRef={qrInputRef}
                        onClearCover={clearCoverImage}
                        onClearQr={clearPaymentQr}
                        setField={setData}
                        onSubmit={handleSubmit}
                    />
                </Card>
            </div>
        </AppLayout>
    );
}
