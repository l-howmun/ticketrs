import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, Building2, CalendarClock, MapPin, Ticket } from 'lucide-react';
import type { FormEvent } from 'react';

import { Badge, Banner, Button, Card, Field, Input } from '../../components/ui';
import { useI18n } from '../../lib/i18n';
import AppLayout from '../../layouts/AppLayout';
import { formatEventSchedule, type BulkBatchStatus, type SharedPageProps } from '../../types/ticketing';

interface Props {
    batch: {
        code: string;
        company_name: string;
        quantity: number;
        claimed_count: number;
        remaining_claims: number;
        status: BulkBatchStatus;
        claims_enabled: boolean;
        can_claim: boolean;
    };
    claimUrl: string;
    event: {
        title: string;
        slug: string;
        venue: string;
        city: string;
        starts_at: string;
        ends_at: string | null;
        timezone: string;
        organizer_name: string;
        cover_image_url: string | null;
    };
    tier: {
        name: string;
        description: string | null;
    };
    brandColor?: string | null;
}

export default function Claim({ batch, claimUrl, event, tier, brandColor = null }: Props) {
    const { props } = usePage<SharedPageProps>();
    const { t, intlLocale: locale } = useI18n();
    const siteName = props.site?.name ?? 'TicketRS';

    const { data, setData, post, processing, errors } = useForm({
        attendee_name: '',
        attendee_email: '',
    });

    function submit(e: FormEvent) {
        e.preventDefault();
        post(claimUrl, { preserveScroll: true });
    }

    const unavailableMessage =
        batch.status !== 'paid'
            ? t('This sponsor batch has not been paid yet.')
            : !batch.claims_enabled
              ? t('Claiming is currently paused for this sponsor batch.')
              : batch.remaining_claims <= 0
                ? t('All seats in this sponsor batch have already been claimed.')
                : null;

    return (
        <AppLayout brandColor={brandColor}>
            <Head title={`${event.title} — ${siteName}`} />

            <div className="mx-auto max-w-xl">
                <Link
                    href={`/events/${event.slug}`}
                    className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                >
                    <ArrowLeft aria-hidden="true" className="h-4 w-4" />
                    <span>{t('Back to :title', { title: event.title })}</span>
                </Link>

                <Card variant="default" padding="lg" className="mt-5 rounded-3xl">
                    {event.cover_image_url && (
                        <div className="-mx-6 -mt-6 mb-6 overflow-hidden rounded-t-3xl border-b border-line">
                            <img src={event.cover_image_url} alt={event.title} className="h-44 w-full object-cover" />
                        </div>
                    )}

                    <div className="flex flex-wrap items-center gap-2">
                        <Badge tone="brand">
                            <Building2 aria-hidden="true" className="h-3.5 w-3.5" />
                            <span>{t('Sponsored by :company', { company: batch.company_name })}</span>
                        </Badge>
                        <Badge tone="neutral" mono>
                            {tier.name}
                        </Badge>
                    </div>

                    <h1 className="mt-3 text-2xl font-semibold tracking-tight text-ink">{event.title}</h1>

                    <div className="mt-3 space-y-1.5 text-sm text-ink-muted">
                        <div className="flex items-center gap-2">
                            <CalendarClock aria-hidden="true" className="h-4 w-4 shrink-0 text-ink-subtle" />
                            <span>{formatEventSchedule(event.starts_at, event.ends_at, event.timezone, locale)}</span>
                        </div>
                        <div className="flex items-center gap-2">
                            <MapPin aria-hidden="true" className="h-4 w-4 shrink-0 text-ink-subtle" />
                            <span>
                                {event.venue}, {event.city}
                            </span>
                        </div>
                        <div className="flex items-center gap-2 font-mono text-xs text-ink-secondary tabular-nums">
                            <Ticket aria-hidden="true" className="h-4 w-4 shrink-0 text-brand-text" />
                            <span>
                                {t(':remaining of :total seats remaining', {
                                    remaining: batch.remaining_claims,
                                    total: batch.quantity,
                                })}
                            </span>
                        </div>
                    </div>

                    <div className="mt-6 border-t border-line pt-6">
                        {batch.can_claim ? (
                            <form onSubmit={submit} className="space-y-4">
                                <p className="text-sm text-ink-muted">
                                    {t('Enter your name and email address to receive your signed QR pass right away.')}
                                </p>

                                <Field id="claim-attendee-name" label={t('Attendee Name')} error={errors.attendee_name}>
                                    <Input
                                        name="attendee_name"
                                        type="text"
                                        required
                                        maxLength={120}
                                        autoComplete="name"
                                        value={data.attendee_name}
                                        invalid={Boolean(errors.attendee_name)}
                                        onChange={(e) => setData('attendee_name', e.target.value)}
                                        placeholder={t('Full name')}
                                    />
                                </Field>

                                <Field
                                    id="claim-attendee-email"
                                    label={t('Attendee Email')}
                                    hint={t('Each attendee email can claim one pass from this batch.')}
                                    error={errors.attendee_email}
                                >
                                    <Input
                                        name="attendee_email"
                                        type="email"
                                        inputMode="email"
                                        required
                                        maxLength={160}
                                        autoComplete="email"
                                        value={data.attendee_email}
                                        invalid={Boolean(errors.attendee_email)}
                                        onChange={(e) => setData('attendee_email', e.target.value)}
                                        placeholder="you@company.com"
                                    />
                                </Field>

                                <Button type="submit" variant="primary" fullWidth disabled={processing}>
                                    {processing ? t('Claiming seat...') : t('Claim My Ticket')}
                                </Button>

                                <p className="text-center text-xs text-ink-subtle">
                                    {t('Your pass is sent immediately by email with a calendar invite (.ics).')}
                                </p>
                            </form>
                        ) : (
                            <Banner tone="warning" className="text-sm">
                                {unavailableMessage}
                            </Banner>
                        )}
                    </div>
                </Card>
            </div>
        </AppLayout>
    );
}
