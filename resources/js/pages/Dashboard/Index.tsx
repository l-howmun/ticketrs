import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import {
    Copy,
    ExternalLink,
    KeyRound,
    Pencil,
    Plus,
    QrCode,
    Settings,
    ShieldCheck,
    SlidersHorizontal,
} from 'lucide-react';
import type { FormEvent } from 'react';

import {
    Badge,
    Button,
    ButtonLink,
    Card,
    EmptyState,
    Field,
    Input,
    SectionLabel,
    Select,
    StatCard,
    Textarea,
} from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { formatEventSchedule, formatMoney, type SharedPageProps } from '../../types/ticketing';

interface OrganizerEventRow {
    id: number;
    title: string;
    slug: string;
    city: string;
    venue: string;
    starts_at: string;
    ends_at: string | null;
    timezone: string;
    currency: string;
    is_free: boolean;
    payment_provider: string;
    published: boolean;
    total_capacity: number;
    total_remaining: number;
    tickets_issued: number;
    tickets_checked_in: number;
    pending_orders: number;
    revenue_sen: number;
}

interface Props {
    events: OrganizerEventRow[];
    summary: {
        revenueSen: number;
        ticketsIssued: number;
        ticketsCheckedIn: number;
    };
    paymentSettings: {
        defaultProvider: string;
        paymentInstructions: string | null;
        hasGatewaySecret: boolean;
        webhookBaseUrl: string;
    };
}

export default function Index({ events, summary, paymentSettings }: Props) {
    const { props } = usePage<SharedPageProps>();
    const site = props.site;
    const defaultCurrency = site?.defaultCurrency ?? 'MYR';
    const defaultLocale = site?.defaultLocale ?? 'en-MY';

    const { data, setData, put, processing, errors } = useForm({
        default_payment_provider: paymentSettings.defaultProvider || 'manual_qr',
        payment_instructions: paymentSettings.paymentInstructions ?? '',
        payment_gateway_secret: '',
        clear_gateway_secret: false,
    });

    function savePaymentSettings(e: FormEvent) {
        e.preventDefault();
        put('/dashboard/payment-settings', {
            preserveScroll: true,
            onSuccess: () => setData('payment_gateway_secret', ''),
        });
    }

    function duplicateEvent(slug: string) {
        router.post(`/dashboard/events/${slug}/duplicate`);
    }

    return (
        <AppLayout>
            <Head title={`Organizer Dashboard — ${site?.name ?? 'TicketRS'}`} />

            <div className="flex flex-wrap items-end justify-between gap-4">
                <div>
                    <h1 className="text-2xl font-semibold tracking-tight text-ink">Organizer Dashboard</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        Manage your events, approve manual QR transfers, export attendees, and share volunteer
                        door-scanner links.
                    </p>
                </div>

                <ButtonLink href="/events/create" variant="primary" size="md">
                    <Plus className="h-4 w-4" />
                    <span>New Event</span>
                </ButtonLink>
            </div>

            <div className="mt-6 grid grid-cols-1 gap-3 sm:grid-cols-3">
                <StatCard
                    label="Collected Revenue"
                    value={formatMoney(summary.revenueSen, defaultCurrency, defaultLocale)}
                    accent
                />
                <StatCard label="QR Tickets Issued" value={String(summary.ticketsIssued)} />
                <StatCard label="Checked In at Door" value={String(summary.ticketsCheckedIn)} />
            </div>

            <div className="mt-8 grid gap-8 lg:grid-cols-3">
                <section className="space-y-4 lg:col-span-2">
                    <SectionLabel>Your Events ({events.length})</SectionLabel>

                    {events.length === 0 ? (
                        <EmptyState
                            title="No events created yet"
                            description="Publish your first free RSVP or paid ticketed event to start issuing signed QR passes."
                            action={
                                <ButtonLink href="/events/create" variant="primary" size="sm">
                                    Create Your First Event
                                </ButtonLink>
                            }
                        />
                    ) : (
                        <div className="space-y-3">
                            {events.map((event) => (
                                <Card key={event.id} interactive padding="md" className="p-5">
                                    <div className="flex flex-wrap items-start justify-between gap-3">
                                        <div>
                                            <div className="flex flex-wrap items-center gap-2">
                                                <Link
                                                    href={`/dashboard/events/${event.slug}`}
                                                    className="text-base font-semibold text-ink transition-colors hover:text-brand-text"
                                                >
                                                    {event.title}
                                                </Link>
                                                {!event.published && <Badge tone="warning">Draft</Badge>}
                                                <Badge tone={event.is_free ? 'info' : 'brand'}>
                                                    {event.is_free ? 'Free RSVP' : event.payment_provider}
                                                </Badge>
                                                {event.pending_orders > 0 && (
                                                    <Badge tone="warning" mono>
                                                        {event.pending_orders} pending
                                                    </Badge>
                                                )}
                                            </div>
                                            <p className="mt-1 text-xs text-ink-muted">
                                                {formatEventSchedule(
                                                    event.starts_at,
                                                    event.ends_at,
                                                    event.timezone,
                                                    defaultLocale,
                                                )}{' '}
                                                · {event.venue}, {event.city}
                                            </p>
                                        </div>

                                        <div className="text-right font-mono text-sm font-semibold text-ink tabular-nums">
                                            {event.is_free
                                                ? `${event.tickets_issued} RSVPs`
                                                : formatMoney(event.revenue_sen, event.currency, defaultLocale)}
                                        </div>
                                    </div>

                                    <div className="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-line/80 pt-3.5 text-xs">
                                        <span className="font-mono text-ink-muted tabular-nums">
                                            Issued:{' '}
                                            <strong className="text-ink-secondary">{event.tickets_issued}</strong> ·
                                            Checked in:{' '}
                                            <strong className="text-brand-text">{event.tickets_checked_in}</strong> ·
                                            Left: {event.total_remaining}/{event.total_capacity}
                                        </span>

                                        <div className="flex flex-wrap items-center gap-2">
                                            <ButtonLink
                                                href={`/dashboard/events/${event.slug}`}
                                                variant="secondary"
                                                size="sm"
                                                className="font-semibold"
                                            >
                                                <SlidersHorizontal className="h-3.5 w-3.5" />
                                                <span>Manage</span>
                                            </ButtonLink>
                                            <ButtonLink
                                                href={`/dashboard/events/${event.slug}/edit`}
                                                variant="subtle"
                                                size="sm"
                                            >
                                                <Pencil className="h-3.5 w-3.5" />
                                                <span>Edit Event</span>
                                            </ButtonLink>
                                            <ButtonLink
                                                href={`/events/${event.slug}/scanner`}
                                                variant="brand-outline"
                                                size="sm"
                                            >
                                                <QrCode className="h-3.5 w-3.5" />
                                                <span>Scanner</span>
                                            </ButtonLink>
                                            <Button
                                                variant="subtle"
                                                size="sm"
                                                onClick={() => duplicateEvent(event.slug)}
                                            >
                                                <Copy className="h-3.5 w-3.5" />
                                                <span>Duplicate</span>
                                            </Button>
                                            <ButtonLink
                                                href={`/events/${event.slug}`}
                                                title="View public event page"
                                                variant="subtle"
                                                size="icon"
                                            >
                                                <ExternalLink className="h-3.5 w-3.5" />
                                            </ButtonLink>
                                        </div>
                                    </div>
                                </Card>
                            ))}
                        </div>
                    )}
                </section>

                <aside className="space-y-4">
                    <Card padding="md" className="p-5">
                        <div className="flex items-center gap-2 text-ink">
                            <Settings className="h-4 w-4 text-brand-text" />
                            <h2 className="text-sm font-semibold">Default Payment Settings</h2>
                        </div>
                        <p className="mt-1 text-xs text-ink-muted">
                            Pre-fills new paid events. Gateway secrets are encrypted at rest with AES-256 via{' '}
                            <code className="font-mono text-brand-text">laravel::crypt</code>.
                        </p>

                        <form onSubmit={savePaymentSettings} className="mt-4 space-y-3.5">
                            <Field label="Default Payment Mode" error={errors.default_payment_provider}>
                                <Select
                                    controlSize="sm"
                                    value={data.default_payment_provider}
                                    invalid={Boolean(errors.default_payment_provider)}
                                    onChange={(e) => setData('default_payment_provider', e.target.value)}
                                >
                                    <option value="free">Free / RSVP Events</option>
                                    <option value="manual_qr">Manual QR / Bank Transfer (DuitNow, PayNow)</option>
                                    <option value="toyyibpay">ToyyibPay (FPX Webhook)</option>
                                    <option value="billplz">Billplz (FPX Webhook)</option>
                                    <option value="stripe">Stripe (Webhook)</option>
                                    <option value="sandbox">Sandbox Demo</option>
                                </Select>
                            </Field>

                            <Field label="Buyer Transfer / QR Instructions">
                                <Textarea
                                    controlSize="sm"
                                    rows={3}
                                    value={data.payment_instructions}
                                    onChange={(e) => setData('payment_instructions', e.target.value)}
                                    placeholder="e.g. Scan DuitNow QR or transfer to Maybank 5140-xxxx-xxxx and include order code TK-XXXXXX."
                                />
                            </Field>

                            <Field
                                label={
                                    <span className="inline-flex items-center gap-1">
                                        <KeyRound className="h-3.5 w-3.5 text-ink-muted" />
                                        <span>BYO Gateway API / Webhook Secret</span>
                                    </span>
                                }
                                hint="At least 32 random characters, e.g. from `openssl rand -hex 32`."
                                error={errors.payment_gateway_secret}
                                labelMeta={
                                    paymentSettings.hasGatewaySecret ? (
                                        <span className="inline-flex items-center gap-1 text-[11px] text-brand-text">
                                            <ShieldCheck className="h-3 w-3" /> Saved
                                        </span>
                                    ) : null
                                }
                            >
                                <Input
                                    controlSize="sm"
                                    type="password"
                                    invalid={Boolean(errors.payment_gateway_secret)}
                                    value={data.payment_gateway_secret}
                                    onChange={(e) => setData('payment_gateway_secret', e.target.value)}
                                    placeholder={
                                        paymentSettings.hasGatewaySecret
                                            ? '•••••••• (leave blank to keep)'
                                            : 'Optional API key / secret'
                                    }
                                />
                            </Field>

                            <Card variant="inset" padding="none" className="p-2.5 font-mono text-[11px] text-ink-muted">
                                <div className="text-ink-subtle">Webhook Endpoint:</div>
                                <div className="mt-0.5 break-all text-brand-text">
                                    {paymentSettings.webhookBaseUrl}/{data.default_payment_provider}
                                </div>
                            </Card>

                            <Button type="submit" variant="secondary" size="sm" fullWidth disabled={processing}>
                                {processing ? 'Saving...' : 'Save Payment Settings'}
                            </Button>
                        </form>
                    </Card>
                </aside>
            </div>
        </AppLayout>
    );
}
