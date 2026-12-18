import { Head, Link, useForm, usePage } from '@inertiajs/react';
import {
    ArrowLeft,
    Calendar,
    CheckCircle2,
    MapPin,
    QrCode,
    ShieldCheck,
    SlidersHorizontal,
    Ticket,
} from 'lucide-react';
import { type FormEvent } from 'react';

import AppLayout from '../../layouts/AppLayout';
import {
    formatEventDate,
    formatMoney,
    type EventRecord,
    type SharedPageProps,
    type TicketTier,
} from '../../types/ticketing';

interface Props {
    event: EventRecord;
    tiers: TicketTier[];
    canManage: boolean;
    attendance: {
        issued: number;
        checkedIn: number;
    };
}

export default function Show({ event, tiers, canManage, attendance }: Props) {
    const { props } = usePage<SharedPageProps>();
    const locale = props.site?.defaultLocale ?? 'en-MY';
    const firstAvailable = tiers.find((t) => t.remaining > 0) ?? tiers[0];

    const { data, setData, post, processing, errors } = useForm({
        ticket_tier_id: firstAvailable ? firstAvailable.id : 0,
        buyer_name: '',
        buyer_email: '',
        quantity: 1,
    });

    const selectedTier = tiers.find((t) => t.id === data.ticket_tier_id) ?? firstAvailable;
    const maxQty = selectedTier ? Math.min(selectedTier.max_per_order, selectedTier.remaining) : 1;
    const totalSen = selectedTier ? selectedTier.price_sen * data.quantity : 0;

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        post(`/events/${event.slug}/orders`);
    }

    return (
        <AppLayout>
            <Head title={`${event.title} — ${props.site?.name ?? 'TicketRS'}`} />

            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <Link
                    href="/"
                    className="inline-flex items-center gap-1.5 text-sm text-zinc-400 transition-colors hover:text-white"
                >
                    <ArrowLeft className="h-4 w-4" />
                    <span>All events</span>
                </Link>

                {canManage && (
                    <div className="flex flex-wrap items-center gap-2">
                        <Link
                            href={`/dashboard/events/${event.slug}`}
                            className="inline-flex items-center gap-1.5 rounded-xl border border-zinc-700 bg-zinc-900 px-3.5 py-2 text-xs font-medium text-zinc-200 transition-colors hover:border-zinc-500"
                        >
                            <SlidersHorizontal className="h-3.5 w-3.5" />
                            <span>Manage Event</span>
                        </Link>
                        <Link
                            href={`/events/${event.slug}/scanner`}
                            className="inline-flex items-center gap-1.5 rounded-xl border border-emerald-500/40 bg-emerald-500/10 px-3.5 py-2 text-xs font-medium text-emerald-300 transition-colors hover:bg-emerald-500/20"
                        >
                            <QrCode className="h-3.5 w-3.5" />
                            <span>
                                Door Scanner ({attendance.checkedIn}/{attendance.issued})
                            </span>
                        </Link>
                    </div>
                )}
            </div>

            <div className="grid gap-8 lg:grid-cols-5">
                <div className="space-y-6 lg:col-span-3">
                    <div className="rounded-3xl border border-zinc-800 bg-zinc-900/60 p-6 sm:p-8">
                        <div className="flex flex-wrap items-center gap-2">
                            <span className="rounded-full bg-emerald-500/15 px-3 py-1 text-xs font-medium text-emerald-300 ring-1 ring-emerald-500/30">
                                {event.city}
                            </span>
                            <span className="rounded-full border border-zinc-800 bg-zinc-950 px-3 py-1 font-mono text-xs text-zinc-400">
                                {event.is_free ? 'Free RSVP' : `Payment: ${event.payment_provider}`}
                            </span>
                        </div>

                        <h1 className="mt-4 text-3xl font-semibold tracking-tight text-white">{event.title}</h1>

                        <p className="mt-4 text-sm leading-relaxed text-zinc-300">{event.description}</p>

                        <div className="mt-6 grid gap-3 border-t border-zinc-800 pt-6 sm:grid-cols-3">
                            <InfoItem icon={Calendar} label="When" value={formatEventDate(event.starts_at, locale)} />
                            <InfoItem icon={MapPin} label="Venue" value={event.venue} />
                            <InfoItem icon={ShieldCheck} label="Organizer" value={event.organizer_name} />
                        </div>
                    </div>

                    <div className="space-y-3">
                        <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-400">
                            Select Ticket Tier
                        </h2>

                        {tiers.map((tier) => {
                            const selected = selectedTier?.id === tier.id;
                            const soldOut = tier.remaining <= 0;

                            return (
                                <button
                                    key={tier.id}
                                    type="button"
                                    disabled={soldOut}
                                    onClick={() => {
                                        setData('ticket_tier_id', tier.id);
                                        if (data.quantity > Math.min(tier.max_per_order, tier.remaining)) {
                                            setData('quantity', 1);
                                        }
                                    }}
                                    className={`w-full rounded-2xl border p-4 text-left transition-all ${
                                        soldOut
                                            ? 'cursor-not-allowed border-zinc-800/60 bg-zinc-900/30 opacity-50'
                                            : selected
                                              ? 'border-emerald-500 bg-emerald-500/10 ring-1 ring-emerald-500/40'
                                              : 'border-zinc-800 bg-zinc-900/60 hover:border-zinc-700'
                                    }`}
                                >
                                    <div className="flex items-start justify-between gap-4">
                                        <div>
                                            <div className="flex items-center gap-2">
                                                <span className="font-semibold text-white">{tier.name}</span>
                                                {selected && !soldOut && (
                                                    <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                                                )}
                                            </div>
                                            {tier.description && (
                                                <p className="mt-1 text-xs text-zinc-400">{tier.description}</p>
                                            )}
                                            <p className="mt-2 font-mono text-xs text-zinc-500">
                                                {soldOut
                                                    ? 'SOLD OUT'
                                                    : `${tier.remaining} of ${tier.capacity} left · max ${tier.max_per_order}/order`}
                                            </p>
                                        </div>

                                        <div className="text-right font-mono text-lg font-semibold text-emerald-400">
                                            {formatMoney(tier.price_sen, event.currency, locale)}
                                        </div>
                                    </div>
                                </button>
                            );
                        })}
                    </div>
                </div>

                <div className="lg:col-span-2">
                    <form
                        onSubmit={handleSubmit}
                        className="sticky top-24 rounded-3xl border border-zinc-800 bg-zinc-900/80 p-6 shadow-xl"
                    >
                        <div className="flex items-center gap-2 text-white">
                            <Ticket className="h-5 w-5 text-emerald-400" />
                            <h2 className="text-lg font-semibold">
                                {totalSen === 0 ? 'Claim Free Pass' : 'Reserve Tickets'}
                            </h2>
                        </div>
                        <p className="mt-1 text-xs text-zinc-400">
                            {totalSen === 0
                                ? 'No account needed — get your HMAC-signed QR pass immediately.'
                                : 'Seats lock atomically with a 10-minute Durable Workflow hold.'}
                        </p>

                        <div className="mt-5 space-y-4">
                            <label className="block">
                                <span className="mb-1.5 block text-xs font-medium text-zinc-300">
                                    Full Name (printed on QR pass)
                                </span>
                                <input
                                    type="text"
                                    required
                                    value={data.buyer_name}
                                    onChange={(e) => setData('buyer_name', e.target.value)}
                                    placeholder="e.g. Aiman Hakim"
                                    className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
                                />
                                {errors.buyer_name && (
                                    <span className="mt-1 block text-xs text-rose-400">{errors.buyer_name}</span>
                                )}
                            </label>

                            <label className="block">
                                <span className="mb-1.5 block text-xs font-medium text-zinc-300">Email Address</span>
                                <input
                                    type="email"
                                    required
                                    value={data.buyer_email}
                                    onChange={(e) => setData('buyer_email', e.target.value)}
                                    placeholder="you@example.com"
                                    className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
                                />
                                {errors.buyer_email && (
                                    <span className="mt-1 block text-xs text-rose-400">{errors.buyer_email}</span>
                                )}
                            </label>

                            <label className="block">
                                <span className="mb-1.5 block text-xs font-medium text-zinc-300">Quantity</span>
                                <input
                                    type="number"
                                    min={1}
                                    max={Math.max(1, maxQty)}
                                    required
                                    value={data.quantity}
                                    onChange={(e) =>
                                        setData('quantity', Math.max(1, Number.parseInt(e.target.value, 10) || 1))
                                    }
                                    className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 font-mono text-sm text-white focus:border-emerald-500 focus:outline-none"
                                />
                                {errors.quantity && (
                                    <span className="mt-1 block text-xs text-rose-400">{errors.quantity}</span>
                                )}
                                {errors.ticket_tier_id && (
                                    <span className="mt-1 block text-xs text-rose-400">{errors.ticket_tier_id}</span>
                                )}
                            </label>
                        </div>

                        <div className="mt-6 rounded-2xl border border-zinc-800 bg-zinc-950/70 p-4">
                            <div className="flex items-center justify-between text-xs text-zinc-400">
                                <span>
                                    {selectedTier?.name ?? 'Ticket'} × {data.quantity}
                                </span>
                                <span className="font-mono">{formatMoney(totalSen, event.currency, locale)}</span>
                            </div>
                            <div className="mt-2 flex items-center justify-between text-xs text-zinc-500">
                                <span>Platform Fee</span>
                                <span className="font-mono text-emerald-400">0%</span>
                            </div>
                            <div className="mt-3 flex items-center justify-between border-t border-zinc-800 pt-3">
                                <span className="text-sm font-medium text-white">Total</span>
                                <span className="font-mono text-xl font-semibold text-white">
                                    {formatMoney(totalSen, event.currency, locale)}
                                </span>
                            </div>
                        </div>

                        <button
                            type="submit"
                            disabled={processing || !selectedTier || selectedTier.remaining <= 0}
                            className="mt-5 w-full rounded-xl bg-emerald-500 px-4 py-3 text-sm font-semibold text-zinc-950 transition-colors hover:bg-emerald-400 disabled:cursor-not-allowed disabled:opacity-50"
                        >
                            {!selectedTier || selectedTier.remaining <= 0
                                ? 'Sold Out'
                                : processing
                                  ? 'Locking seats...'
                                  : totalSen === 0
                                    ? 'Claim Free QR Tickets'
                                    : 'Hold Tickets for 10 Minutes'}
                        </button>
                    </form>
                </div>
            </div>
        </AppLayout>
    );
}

function InfoItem({
    icon: Icon,
    label,
    value,
}: {
    icon: React.ComponentType<{ className?: string }>;
    label: string;
    value: string;
}) {
    return (
        <div className="rounded-xl border border-zinc-800/70 bg-zinc-950/60 p-3">
            <div className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-wider text-zinc-500">
                <Icon className="h-3.5 w-3.5 text-emerald-400" />
                <span>{label}</span>
            </div>
            <div className="mt-1 text-xs font-medium text-zinc-200">{value}</div>
        </div>
    );
}
