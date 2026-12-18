import { Head, Link, router, usePage } from '@inertiajs/react';
import { ArrowLeft, Check, CheckCircle2, Copy, Download, ExternalLink, QrCode, Share2, Webhook } from 'lucide-react';
import { useState } from 'react';

import AppLayout from '../../layouts/AppLayout';
import {
    formatEventDate,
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
                    className="inline-flex items-center gap-1.5 text-sm text-zinc-400 hover:text-white"
                >
                    <ArrowLeft className="h-4 w-4" />
                    <span>Organizer Dashboard</span>
                </Link>

                <div className="flex flex-wrap items-center gap-2">
                    <a
                        href={links.csvExportUrl}
                        className="inline-flex items-center gap-1.5 rounded-xl border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs font-medium text-zinc-200 hover:border-zinc-500"
                    >
                        <Download className="h-3.5 w-3.5" />
                        <span>Export CSV</span>
                    </a>
                    <Link
                        href={`/events/${event.slug}`}
                        className="inline-flex items-center gap-1.5 rounded-xl border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs font-medium text-zinc-200 hover:border-zinc-500"
                    >
                        <ExternalLink className="h-3.5 w-3.5" />
                        <span>Public Page</span>
                    </Link>
                    <Link
                        href={`/events/${event.slug}/scanner`}
                        className="inline-flex items-center gap-1.5 rounded-xl bg-emerald-500 px-3.5 py-2 text-xs font-semibold text-zinc-950 hover:bg-emerald-400"
                    >
                        <QrCode className="h-3.5 w-3.5" />
                        <span>Open Door Scanner</span>
                    </Link>
                </div>
            </div>

            <div className="rounded-3xl border border-zinc-800 bg-zinc-900/70 p-6">
                <div className="flex flex-wrap items-start justify-between gap-4">
                    <div>
                        <span className="rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-xs font-medium text-emerald-300">
                            {event.is_free ? 'Free RSVP Event' : `Paid · ${event.payment_provider}`}
                        </span>
                        <h1 className="mt-2 text-2xl font-semibold text-white">{event.title}</h1>
                        <p className="mt-1 text-xs text-zinc-400">
                            {formatEventDate(event.starts_at, locale)} · {event.venue}, {event.city}
                        </p>
                    </div>

                    <div className="flex gap-4 font-mono">
                        <div className="text-right">
                            <div className="text-[11px] uppercase text-zinc-500">Revenue</div>
                            <div className="text-lg font-semibold text-emerald-400">
                                {formatMoney(stats.revenueSen, event.currency, locale)}
                            </div>
                        </div>
                        <div className="text-right">
                            <div className="text-[11px] uppercase text-zinc-500">Checked In</div>
                            <div className="text-lg font-semibold text-white">
                                {stats.ticketsCheckedIn}/{stats.ticketsIssued}
                            </div>
                        </div>
                    </div>
                </div>

                <div className="mt-6 grid gap-3 border-t border-zinc-800 pt-5 md:grid-cols-2">
                    <div className="rounded-2xl border border-emerald-500/30 bg-emerald-500/5 p-4">
                        <div className="flex items-center justify-between gap-2">
                            <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-emerald-300">
                                <Share2 className="h-3.5 w-3.5" />
                                Volunteer Mobile Scanner Link (24h Signed)
                            </span>
                            <button
                                type="button"
                                onClick={() => void copyText('scanner', links.signedScannerUrl)}
                                className="inline-flex items-center gap-1 rounded-lg bg-emerald-500 px-2.5 py-1 text-[11px] font-semibold text-zinc-950 hover:bg-emerald-400"
                            >
                                {copiedKey === 'scanner' ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                                <span>{copiedKey === 'scanner' ? 'Copied!' : 'Copy for Crew'}</span>
                            </button>
                        </div>
                        <p className="mt-1.5 text-xs text-zinc-400">
                            Share this link with door volunteers on WhatsApp — they can scan QRs on their phone without
                            needing your organizer login.
                        </p>
                    </div>

                    <div className="rounded-2xl border border-zinc-800 bg-zinc-950/60 p-4">
                        <div className="flex items-center justify-between gap-2">
                            <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-zinc-300">
                                <Webhook className="h-3.5 w-3.5 text-zinc-400" />
                                Payment Gateway Webhook URL
                            </span>
                            <button
                                type="button"
                                onClick={() => void copyText('webhook', links.webhookUrl)}
                                className="inline-flex items-center gap-1 rounded-lg border border-zinc-700 px-2.5 py-1 text-[11px] font-medium text-zinc-200 hover:border-zinc-500"
                            >
                                {copiedKey === 'webhook' ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                                <span>{copiedKey === 'webhook' ? 'Copied!' : 'Copy URL'}</span>
                            </button>
                        </div>
                        <p className="mt-1.5 break-all font-mono text-[11px] text-zinc-400">{links.webhookUrl}</p>
                    </div>
                </div>
            </div>

            {pendingOrders.length > 0 && (
                <section className="mt-8">
                    <h2 className="mb-3 text-sm font-semibold uppercase tracking-wider text-amber-300">
                        Pending Orders — Manual DuitNow / Bank Approval ({pendingOrders.length})
                    </h2>
                    <div className="space-y-2.5">
                        {pendingOrders.map((order) => (
                            <div
                                key={order.id}
                                className="flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-amber-500/30 bg-amber-500/5 p-4"
                            >
                                <div>
                                    <div className="flex items-center gap-2">
                                        <span className="font-mono text-xs font-semibold text-amber-300">
                                            {order.reference}
                                        </span>
                                        <span className="text-sm font-semibold text-white">{order.buyer_name}</span>
                                        <span className="text-xs text-zinc-400">({order.buyer_email})</span>
                                    </div>
                                    <div className="mt-0.5 text-xs text-zinc-400">
                                        {order.tier_name} × {order.quantity} ·{' '}
                                        <strong className="font-mono text-white">
                                            {formatMoney(order.total_sen, event.currency, locale)}
                                        </strong>
                                    </div>
                                </div>

                                <button
                                    type="button"
                                    onClick={() => approveOrder(order.reference)}
                                    className="inline-flex items-center gap-1.5 rounded-xl bg-emerald-500 px-4 py-2 text-xs font-semibold text-zinc-950 hover:bg-emerald-400"
                                >
                                    <CheckCircle2 className="h-4 w-4" />
                                    <span>Approve Payment & Issue QR</span>
                                </button>
                            </div>
                        ))}
                    </div>
                </section>
            )}

            <div className="mt-8 grid gap-6 lg:grid-cols-3">
                <section className="rounded-2xl border border-zinc-800 bg-zinc-900/60 p-5">
                    <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-400">Ticket Tiers</h2>
                    <div className="mt-3 space-y-2.5">
                        {tiers.map((tier) => (
                            <div
                                key={tier.id}
                                className="flex items-center justify-between rounded-xl border border-zinc-800 bg-zinc-950/60 p-3"
                            >
                                <div>
                                    <div className="text-sm font-medium text-white">{tier.name}</div>
                                    <div className="font-mono text-xs text-zinc-500">
                                        {tier.capacity - tier.remaining} / {tier.capacity} claimed
                                    </div>
                                </div>
                                <div className="font-mono text-sm font-semibold text-emerald-400">
                                    {formatMoney(tier.price_sen, event.currency, locale)}
                                </div>
                            </div>
                        ))}
                    </div>
                </section>

                <section className="rounded-2xl border border-zinc-800 bg-zinc-900/60 p-5 lg:col-span-2">
                    <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-400">
                        Issued Attendees ({attendees.length})
                    </h2>

                    {attendees.length === 0 ? (
                        <p className="py-10 text-center text-xs text-zinc-500">No tickets issued yet.</p>
                    ) : (
                        <div className="mt-3 divide-y divide-zinc-800/80">
                            {attendees.map((attendee) => (
                                <div
                                    key={attendee.id}
                                    className="flex flex-wrap items-center justify-between gap-2 py-2.5 text-sm"
                                >
                                    <div>
                                        <div className="font-medium text-white">{attendee.attendee_name}</div>
                                        <div className="font-mono text-xs text-zinc-500">
                                            {attendee.code} · {attendee.tier_name} · {attendee.attendee_email}
                                        </div>
                                    </div>
                                    {attendee.checked_in_at ? (
                                        <span className="rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-xs font-medium text-emerald-300">
                                            Checked In
                                        </span>
                                    ) : (
                                        <span className="rounded-full bg-zinc-800 px-2.5 py-0.5 text-xs text-zinc-400">
                                            Not Yet Scanned
                                        </span>
                                    )}
                                </div>
                            ))}
                        </div>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
