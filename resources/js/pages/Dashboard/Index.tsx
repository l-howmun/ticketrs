import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import { Copy, ExternalLink, KeyRound, Plus, QrCode, Settings, ShieldCheck, SlidersHorizontal } from 'lucide-react';
import type { FormEvent } from 'react';

import AppLayout from '../../layouts/AppLayout';
import { formatEventDate, formatMoney, type SharedPageProps } from '../../types/ticketing';

interface OrganizerEventRow {
    id: number;
    title: string;
    slug: string;
    city: string;
    venue: string;
    starts_at: string;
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
                    <h1 className="text-2xl font-semibold text-white">Organizer Dashboard</h1>
                    <p className="mt-1 text-sm text-zinc-400">
                        Manage your events, approve manual QR transfers, export attendees, and share volunteer
                        door-scanner links.
                    </p>
                </div>

                <Link
                    href="/events/create"
                    className="inline-flex items-center gap-2 rounded-xl bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-zinc-950 transition-colors hover:bg-emerald-400"
                >
                    <Plus className="h-4 w-4" />
                    <span>New Event</span>
                </Link>
            </div>

            <div className="mt-6 grid grid-cols-1 gap-3 sm:grid-cols-3">
                <KpiCard
                    label="Collected Revenue"
                    value={formatMoney(summary.revenueSen, defaultCurrency, defaultLocale)}
                    accent
                />
                <KpiCard label="QR Tickets Issued" value={String(summary.ticketsIssued)} />
                <KpiCard label="Checked In at Door" value={String(summary.ticketsCheckedIn)} />
            </div>

            <div className="mt-8 grid gap-8 lg:grid-cols-3">
                <section className="space-y-4 lg:col-span-2">
                    <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-400">
                        Your Events ({events.length})
                    </h2>

                    {events.length === 0 ? (
                        <div className="rounded-2xl border border-dashed border-zinc-800 bg-zinc-900/40 p-10 text-center">
                            <p className="text-sm text-zinc-400">You haven&apos;t created any events yet.</p>
                            <Link
                                href="/events/create"
                                className="mt-4 inline-flex rounded-xl bg-emerald-500 px-4 py-2 text-sm font-semibold text-zinc-950"
                            >
                                Create Your First Event
                            </Link>
                        </div>
                    ) : (
                        <div className="space-y-3">
                            {events.map((event) => (
                                <div
                                    key={event.id}
                                    className="rounded-2xl border border-zinc-800 bg-zinc-900/60 p-5 transition-colors hover:border-zinc-700"
                                >
                                    <div className="flex flex-wrap items-start justify-between gap-3">
                                        <div>
                                            <div className="flex flex-wrap items-center gap-2">
                                                <Link
                                                    href={`/dashboard/events/${event.slug}`}
                                                    className="text-base font-semibold text-white hover:text-emerald-400"
                                                >
                                                    {event.title}
                                                </Link>
                                                <span
                                                    className={`rounded-full px-2 py-0.5 text-[11px] font-medium ${
                                                        event.is_free
                                                            ? 'bg-sky-500/15 text-sky-300'
                                                            : 'bg-emerald-500/15 text-emerald-300'
                                                    }`}
                                                >
                                                    {event.is_free ? 'Free RSVP' : event.payment_provider}
                                                </span>
                                                {event.pending_orders > 0 && (
                                                    <span className="rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-300">
                                                        {event.pending_orders} pending
                                                    </span>
                                                )}
                                            </div>
                                            <p className="mt-1 text-xs text-zinc-400">
                                                {formatEventDate(event.starts_at, defaultLocale)} · {event.venue},{' '}
                                                {event.city}
                                            </p>
                                        </div>

                                        <div className="text-right font-mono text-sm font-semibold text-white">
                                            {event.is_free
                                                ? `${event.tickets_issued} RSVPs`
                                                : formatMoney(event.revenue_sen, event.currency, defaultLocale)}
                                        </div>
                                    </div>

                                    <div className="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-zinc-800/80 pt-3.5 text-xs">
                                        <span className="font-mono text-zinc-400">
                                            Issued: <strong className="text-zinc-200">{event.tickets_issued}</strong> ·
                                            Checked in:{' '}
                                            <strong className="text-emerald-400">{event.tickets_checked_in}</strong> ·
                                            Left: {event.total_remaining}/{event.total_capacity}
                                        </span>

                                        <div className="flex flex-wrap items-center gap-2">
                                            <Link
                                                href={`/dashboard/events/${event.slug}`}
                                                className="inline-flex items-center gap-1 rounded-lg bg-white px-3 py-1.5 font-semibold text-zinc-950 hover:bg-zinc-200"
                                            >
                                                <SlidersHorizontal className="h-3.5 w-3.5" />
                                                <span>Manage</span>
                                            </Link>
                                            <Link
                                                href={`/events/${event.slug}/scanner`}
                                                className="inline-flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-medium text-emerald-300 hover:border-emerald-500/50"
                                            >
                                                <QrCode className="h-3.5 w-3.5" />
                                                <span>Scanner</span>
                                            </Link>
                                            <button
                                                type="button"
                                                onClick={() => duplicateEvent(event.slug)}
                                                className="inline-flex items-center gap-1 rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-zinc-300 hover:border-zinc-700 hover:text-white"
                                            >
                                                <Copy className="h-3.5 w-3.5" />
                                                <span>Duplicate</span>
                                            </button>
                                            <Link
                                                href={`/events/${event.slug}`}
                                                title="View public event page"
                                                className="inline-flex items-center rounded-lg border border-zinc-800 p-1.5 text-zinc-400 hover:text-white"
                                            >
                                                <ExternalLink className="h-3.5 w-3.5" />
                                            </Link>
                                        </div>
                                    </div>
                                </div>
                            ))}
                        </div>
                    )}
                </section>

                <aside className="space-y-4">
                    <div className="rounded-2xl border border-zinc-800 bg-zinc-900/70 p-5">
                        <div className="flex items-center gap-2 text-white">
                            <Settings className="h-4 w-4 text-emerald-400" />
                            <h2 className="text-sm font-semibold">Default Payment Settings</h2>
                        </div>
                        <p className="mt-1 text-xs text-zinc-400">
                            Pre-fills new paid events. Gateway secrets are encrypted at rest with AES-256 via{' '}
                            <code className="text-emerald-400">laravel::crypt</code>.
                        </p>

                        <form onSubmit={savePaymentSettings} className="mt-4 space-y-3.5">
                            <label className="block">
                                <span className="mb-1 block text-xs font-medium text-zinc-300">
                                    Default Payment Mode
                                </span>
                                <select
                                    value={data.default_payment_provider}
                                    onChange={(e) => setData('default_payment_provider', e.target.value)}
                                    className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3 py-2 text-xs text-white focus:border-emerald-500 focus:outline-none"
                                >
                                    <option value="free">Free / RSVP Events</option>
                                    <option value="manual_qr">Manual QR / Bank Transfer (DuitNow, PayNow)</option>
                                    <option value="toyyibpay">ToyyibPay (FPX Webhook)</option>
                                    <option value="billplz">Billplz (FPX Webhook)</option>
                                    <option value="stripe">Stripe (Webhook)</option>
                                    <option value="sandbox">Sandbox Demo</option>
                                </select>
                                {errors.default_payment_provider && (
                                    <span className="mt-1 block text-xs text-rose-400">
                                        {errors.default_payment_provider}
                                    </span>
                                )}
                            </label>

                            <label className="block">
                                <span className="mb-1 block text-xs font-medium text-zinc-300">
                                    Buyer Transfer / QR Instructions
                                </span>
                                <textarea
                                    rows={3}
                                    value={data.payment_instructions}
                                    onChange={(e) => setData('payment_instructions', e.target.value)}
                                    placeholder="e.g. Scan DuitNow QR or transfer to Maybank 5140-xxxx-xxxx and include order code TK-XXXXXX."
                                    className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3 py-2 text-xs text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
                                />
                            </label>

                            <label className="block">
                                <span className="mb-1 flex items-center justify-between text-xs font-medium text-zinc-300">
                                    <span className="inline-flex items-center gap-1">
                                        <KeyRound className="h-3.5 w-3.5 text-zinc-400" />
                                        BYO Gateway API / Webhook Secret
                                    </span>
                                    {paymentSettings.hasGatewaySecret && (
                                        <span className="inline-flex items-center gap-1 text-[11px] text-emerald-400">
                                            <ShieldCheck className="h-3 w-3" /> Saved
                                        </span>
                                    )}
                                </span>
                                <input
                                    type="password"
                                    value={data.payment_gateway_secret}
                                    onChange={(e) => setData('payment_gateway_secret', e.target.value)}
                                    placeholder={
                                        paymentSettings.hasGatewaySecret
                                            ? '•••••••• (leave blank to keep)'
                                            : 'Optional API key / secret'
                                    }
                                    className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3 py-2 text-xs text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
                                />
                            </label>

                            <div className="rounded-xl border border-zinc-800 bg-zinc-950/70 p-2.5 font-mono text-[11px] text-zinc-400">
                                <div className="text-zinc-500">Webhook Endpoint:</div>
                                <div className="mt-0.5 break-all text-emerald-400">
                                    {paymentSettings.webhookBaseUrl}/{data.default_payment_provider}
                                </div>
                            </div>

                            <button
                                type="submit"
                                disabled={processing}
                                className="w-full rounded-xl bg-white px-4 py-2 text-xs font-semibold text-zinc-950 transition-colors hover:bg-zinc-200 disabled:opacity-50"
                            >
                                {processing ? 'Saving...' : 'Save Payment Settings'}
                            </button>
                        </form>
                    </div>
                </aside>
            </div>
        </AppLayout>
    );
}

function KpiCard({ label, value, accent = false }: { label: string; value: string; accent?: boolean }) {
    return (
        <div className="rounded-2xl border border-zinc-800 bg-zinc-900/60 p-4">
            <div className="text-[11px] font-medium uppercase tracking-wider text-zinc-500">{label}</div>
            <div className={`mt-1 font-mono text-2xl font-semibold ${accent ? 'text-emerald-400' : 'text-white'}`}>
                {value}
            </div>
        </div>
    );
}
