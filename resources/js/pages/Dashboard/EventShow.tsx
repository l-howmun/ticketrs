import { Head, Link, router, usePage } from '@inertiajs/react';
import {
    ArrowLeft,
    Check,
    CheckCircle2,
    Copy,
    Download,
    ExternalLink,
    Pencil,
    QrCode,
    Share2,
    Webhook,
} from 'lucide-react';
import { useState } from 'react';

import { Badge, Banner, Button, ButtonAnchor, ButtonLink, Card, SectionLabel } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import {
    formatEventSchedule,
    formatMoney,
    type EventRecord,
    type OrderStatus,
    type SharedPageProps,
    type TicketTier,
} from '../../types/ticketing';

interface OrderRow {
    id: number;
    reference: string;
    buyer_name: string;
    buyer_email: string;
    tier_name: string;
    quantity: number;
    total_sen: number;
    status: OrderStatus;
    payment_provider: string | null;
    created_at: string;
}

interface AttendeeRow {
    id: number;
    code: string;
    attendee_name: string;
    attendee_email: string;
    tier_name: string;
    checked_in_at: string | null;
}

interface Props {
    event: EventRecord;
    tiers: TicketTier[];
    orders: OrderRow[];
    attendees: AttendeeRow[];
    stats: {
        revenueSen: number;
        ticketsIssued: number;
        ticketsCheckedIn: number;
    };
    links: {
        signedScannerUrl: string;
        publicEventUrl: string;
        webhookUrl: string;
        csvExportUrl: string;
    };
}

export default function EventShow({ event, tiers, orders, attendees, stats, links }: Props) {
    const { props } = usePage<SharedPageProps>();
    const locale = props.site?.defaultLocale ?? 'en-MY';
    const [copiedKey, setCopiedKey] = useState<string | null>(null);

    async function copyText(key: string, value: string) {
        try {
            await navigator.clipboard.writeText(value);
            setCopiedKey(key);
            window.setTimeout(() => setCopiedKey(null), 2000);
        } catch {
            // Clipboard unavailable.
        }
    }

    function approveOrder(reference: string) {
        router.post(`/dashboard/orders/${reference}/approve`, {}, { preserveScroll: true });
    }

    const pendingOrders = orders.filter((o) => o.status === 'pending');

    return (
        <AppLayout>
            <Head title={`Manage ${event.title} — ${props.site?.name ?? 'TicketRS'}`} />

            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <Link
                    href="/dashboard"
                    className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                >
                    <ArrowLeft className="h-4 w-4" />
                    <span>Organizer Dashboard</span>
                </Link>

                <div className="flex flex-wrap items-center gap-2">
                    <ButtonLink href={`/dashboard/events/${event.slug}/edit`} variant="secondary" size="sm">
                        <Pencil className="h-3.5 w-3.5" />
                        <span>Edit Event</span>
                    </ButtonLink>
                    <ButtonAnchor href={links.csvExportUrl} variant="secondary" size="sm">
                        <Download className="h-3.5 w-3.5" />
                        <span>Export CSV</span>
                    </ButtonAnchor>
                    <ButtonLink href={`/events/${event.slug}`} variant="secondary" size="sm">
                        <ExternalLink className="h-3.5 w-3.5" />
                        <span>Public Page</span>
                    </ButtonLink>
                    <ButtonLink href={`/events/${event.slug}/scanner`} variant="primary" size="sm">
                        <QrCode className="h-3.5 w-3.5" />
                        <span>Open Door Scanner</span>
                    </ButtonLink>
                </div>
            </div>

            <Card padding="md" className="rounded-3xl">
                <div className="flex flex-wrap items-start justify-between gap-4">
                    <div>
                        <div className="flex flex-wrap items-center gap-2">
                            {!event.published && <Badge tone="warning">Draft</Badge>}
                            <Badge tone={event.is_free ? 'info' : 'brand'}>
                                {event.is_free ? 'Free RSVP Event' : `Paid · ${event.payment_provider}`}
                            </Badge>
                        </div>
                        <h1 className="mt-2 text-2xl font-semibold tracking-tight text-ink">{event.title}</h1>
                        <p className="mt-1 text-xs text-ink-muted">
                            {formatEventSchedule(event.starts_at, event.ends_at, event.timezone, locale)} (
                            {event.timezone}) · {event.venue}, {event.city}
                        </p>
                    </div>

                    <div className="flex gap-5 font-mono tabular-nums">
                        <div className="text-right">
                            <div className="text-[11px] uppercase tracking-wider text-ink-subtle">Revenue</div>
                            <div className="text-lg font-semibold text-brand-text">
                                {formatMoney(stats.revenueSen, event.currency, locale)}
                            </div>
                        </div>
                        <div className="text-right">
                            <div className="text-[11px] uppercase tracking-wider text-ink-subtle">Checked In</div>
                            <div className="text-lg font-semibold text-ink">
                                {stats.ticketsCheckedIn}/{stats.ticketsIssued}
                            </div>
                        </div>
                    </div>
                </div>

                <div className="mt-6 grid gap-3 border-t border-line pt-5 md:grid-cols-2">
                    <Banner tone="brand" className="p-4">
                        <div className="flex items-center justify-between gap-2">
                            <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-brand-soft">
                                <Share2 className="h-3.5 w-3.5" />
                                Volunteer Mobile Scanner Link (24h Signed)
                            </span>
                            <Button
                                variant="primary"
                                size="xs"
                                onClick={() => void copyText('scanner', links.signedScannerUrl)}
                            >
                                {copiedKey === 'scanner' ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                                <span>{copiedKey === 'scanner' ? 'Copied!' : 'Copy for Crew'}</span>
                            </Button>
                        </div>
                        <p className="mt-1.5 text-xs text-ink-muted">
                            Share this link with door volunteers on WhatsApp — they can scan QRs on their phone without
                            needing your organizer login.
                        </p>
                    </Banner>

                    <Card variant="inset" padding="sm">
                        <div className="flex items-center justify-between gap-2">
                            <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-ink-secondary">
                                <Webhook className="h-3.5 w-3.5 text-ink-muted" />
                                Payment Gateway Webhook URL
                            </span>
                            <Button
                                variant="secondary"
                                size="xs"
                                onClick={() => void copyText('webhook', links.webhookUrl)}
                            >
                                {copiedKey === 'webhook' ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                                <span>{copiedKey === 'webhook' ? 'Copied!' : 'Copy URL'}</span>
                            </Button>
                        </div>
                        <p className="mt-1.5 break-all font-mono text-[11px] text-ink-muted">{links.webhookUrl}</p>
                    </Card>
                </div>
            </Card>

            {pendingOrders.length > 0 && (
                <section className="mt-8">
                    <SectionLabel className="mb-3 text-warning-soft">
                        Pending Orders — Manual DuitNow / Bank Approval ({pendingOrders.length})
                    </SectionLabel>
                    <div className="space-y-2.5">
                        {pendingOrders.map((order) => (
                            <Banner
                                key={order.id}
                                tone="warning"
                                className="flex flex-wrap items-center justify-between gap-4 p-4"
                            >
                                <div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="font-mono text-xs font-semibold text-warning-soft">
                                            {order.reference}
                                        </span>
                                        <span className="text-sm font-semibold text-ink">{order.buyer_name}</span>
                                        <span className="text-xs text-ink-muted">({order.buyer_email})</span>
                                    </div>
                                    <div className="mt-0.5 text-xs text-ink-muted">
                                        {order.tier_name} × {order.quantity} ·{' '}
                                        <strong className="font-mono text-ink tabular-nums">
                                            {formatMoney(order.total_sen, event.currency, locale)}
                                        </strong>
                                    </div>
                                </div>

                                <Button variant="primary" size="sm" onClick={() => approveOrder(order.reference)}>
                                    <CheckCircle2 className="h-4 w-4" />
                                    <span>Approve Payment &amp; Issue QR</span>
                                </Button>
                            </Banner>
                        ))}
                    </div>
                </section>
            )}

            <div className="mt-8 grid gap-6 lg:grid-cols-3">
                <Card padding="md" className="p-5">
                    <SectionLabel>Ticket Tiers</SectionLabel>
                    <div className="mt-3 space-y-2.5">
                        {tiers.map((tier) => (
                            <Card
                                key={tier.id}
                                variant="inset"
                                padding="none"
                                className="flex items-center justify-between p-3"
                            >
                                <div>
                                    <div className="text-sm font-medium text-ink">{tier.name}</div>
                                    <div className="font-mono text-xs text-ink-subtle tabular-nums">
                                        {tier.capacity - tier.remaining} / {tier.capacity} claimed
                                    </div>
                                </div>
                                <div className="font-mono text-sm font-semibold text-brand-text tabular-nums">
                                    {formatMoney(tier.price_sen, event.currency, locale)}
                                </div>
                            </Card>
                        ))}
                    </div>
                </Card>

                <Card padding="md" className="p-5 lg:col-span-2">
                    <SectionLabel>Issued Attendees ({attendees.length})</SectionLabel>

                    {attendees.length === 0 ? (
                        <p className="py-10 text-center text-xs text-ink-subtle">No tickets issued yet.</p>
                    ) : (
                        <div className="mt-3 divide-y divide-line/80">
                            {attendees.map((attendee) => (
                                <div
                                    key={attendee.id}
                                    className="flex flex-wrap items-center justify-between gap-2 py-2.5 text-sm"
                                >
                                    <div>
                                        <div className="font-medium text-ink">{attendee.attendee_name}</div>
                                        <div className="font-mono text-xs text-ink-subtle">
                                            {attendee.code} · {attendee.tier_name} · {attendee.attendee_email}
                                        </div>
                                    </div>
                                    {attendee.checked_in_at ? (
                                        <Badge tone="success">Checked In</Badge>
                                    ) : (
                                        <Badge tone="neutral" className="text-ink-muted">
                                            Not Yet Scanned
                                        </Badge>
                                    )}
                                </div>
                            ))}
                        </div>
                    )}
                </Card>
            </div>
        </AppLayout>
    );
}
