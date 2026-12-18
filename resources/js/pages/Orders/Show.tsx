import { Head, Link, router, usePage } from '@inertiajs/react';
import {
    AlertTriangle,
    ArrowLeft,
    Check,
    CheckCircle2,
    Clock,
    Copy,
    CreditCard,
    QrCode as QrIcon,
    ShieldCheck,
    XCircle,
} from 'lucide-react';
import { useEffect, useState } from 'react';

import QrCode from '../../components/QrCode';
import AppLayout from '../../layouts/AppLayout';
import {
    formatEventDate,
    formatMoney,
    type EventRecord,
    type OrderRecord,
    type SharedPageProps,
    type TicketRecord,
    type TicketTier,
} from '../../types/ticketing';

interface Props {
    order: OrderRecord;
    event: EventRecord;
    tier: TicketTier;
    tickets: TicketRecord[];
    remainingHoldSeconds: number;
    paymentUrl: string;
    cancelUrl: string;
}

export default function Show({ order, event, tier, tickets, remainingHoldSeconds, paymentUrl, cancelUrl }: Props) {
    const { props } = usePage<SharedPageProps>();
    const site = props.site;
    const locale = site?.defaultLocale ?? 'en-MY';
    const isLoggedIn = Boolean(props.auth?.user);

    const [secondsLeft, setSecondsLeft] = useState(remainingHoldSeconds);
    const [paying, setPaying] = useState(false);
    const [copiedId, setCopiedId] = useState<number | null>(null);

    useEffect(() => {
        setSecondsLeft(remainingHoldSeconds);
    }, [remainingHoldSeconds]);

    useEffect(() => {
        if (order.status !== 'pending' || secondsLeft <= 0) {
            return;
        }

        const timer = window.setInterval(() => {
            setSecondsLeft((prev) => {
                if (prev <= 1) {
                    window.clearInterval(timer);
                    router.reload();
                    return 0;
                }
                return prev - 1;
            });
        }, 1000);

        return () => window.clearInterval(timer);
    }, [order.status, secondsLeft]);

    function simulatePay(method: string) {
        setPaying(true);
        router.post(
            paymentUrl,
            { method },
            {
                onFinish: () => setPaying(false),
            },
        );
    }

    function cancelHold() {
        router.post(cancelUrl);
    }

    async function copyPayload(ticket: TicketRecord) {
        try {
            await navigator.clipboard.writeText(ticket.qr_payload);
            setCopiedId(ticket.id);
            window.setTimeout(() => setCopiedId(null), 2000);
        } catch {
            // Clipboard unavailable in insecure contexts.
        }
    }

    const minutes = Math.floor(secondsLeft / 60);
    const secs = secondsLeft % 60;

    return (
        <AppLayout>
            <Head title={`Order ${order.reference} — ${site?.name ?? 'TicketRS'}`} />

            <div className="mx-auto max-w-4xl">
                <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                    <Link
                        href={`/events/${event.slug}`}
                        className="inline-flex items-center gap-1.5 text-sm text-zinc-400 transition-colors hover:text-white"
                    >
                        <ArrowLeft className="h-4 w-4" />
                        <span>Back to {event.title}</span>
                    </Link>

                    {isLoggedIn && (
                        <Link
                            href={`/dashboard/events/${event.slug}`}
                            className="inline-flex items-center gap-1.5 rounded-xl border border-zinc-700 bg-zinc-900 px-3.5 py-2 text-xs font-medium text-emerald-300 transition-colors hover:border-emerald-500/50"
                        >
                            <QrIcon className="h-4 w-4" />
                            <span>Organizer Console & Scanner</span>
                        </Link>
                    )}
                </div>

                <div className="rounded-3xl border border-zinc-800 bg-zinc-900/70 p-6 sm:p-8">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div>
                            <div className="font-mono text-xs text-zinc-400">ORDER {order.reference}</div>
                            <h1 className="mt-1 text-2xl font-semibold text-white">{event.title}</h1>
                            <p className="mt-1 text-sm text-zinc-400">
                                {tier.name} × {order.quantity} · {formatMoney(order.total_sen, event.currency, locale)}{' '}
                                · {order.buyer_name}
                            </p>
                        </div>

                        <StatusBadge status={order.status} />
                    </div>

                    {order.status === 'pending' && (
                        <div className="mt-6 space-y-5 rounded-2xl border border-amber-500/30 bg-amber-500/10 p-5">
                            <div className="flex flex-wrap items-center justify-between gap-3">
                                <div className="flex items-center gap-2.5 text-amber-200">
                                    <Clock className="h-5 w-5 text-amber-400" />
                                    <div>
                                        <div className="text-sm font-semibold">
                                            Seats locked via Laravel Rust Durable Workflow
                                        </div>
                                        <div className="text-xs text-amber-200/80">
                                            Unpaid reservations auto-release back to inventory when the timer hits zero.
                                        </div>
                                    </div>
                                </div>

                                <div className="rounded-xl bg-zinc-950/80 px-4 py-2 font-mono text-xl font-bold text-amber-300">
                                    {String(minutes).padStart(2, '0')}:{String(secs).padStart(2, '0')}
                                </div>
                            </div>

                            {event.payment_instructions && (
                                <div className="rounded-xl border border-amber-500/20 bg-zinc-950/70 p-4 text-xs text-zinc-200">
                                    <div className="font-semibold uppercase tracking-wider text-amber-300">
                                        Payment Instructions ({event.payment_provider})
                                    </div>
                                    <p className="mt-1.5 whitespace-pre-line leading-relaxed text-zinc-300">
                                        {event.payment_instructions}
                                    </p>
                                    <p className="mt-2 font-mono text-emerald-400">
                                        Include Reference: {order.reference}
                                    </p>
                                </div>
                            )}

                            <div className="border-t border-amber-500/20 pt-4">
                                {site?.sandboxEnabled && (
                                    <div className="mb-3 text-xs font-medium uppercase tracking-wider text-amber-200/80">
                                        Demo Sandbox Payment (fires real idempotent webhook)
                                    </div>
                                )}
                                <div className="flex flex-wrap gap-2.5">
                                    {site?.sandboxEnabled && (
                                        <>
                                            <button
                                                type="button"
                                                disabled={paying}
                                                onClick={() => simulatePay('duitnow_qr')}
                                                className="inline-flex items-center gap-2 rounded-xl bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-zinc-950 transition-colors hover:bg-emerald-400 disabled:opacity-50"
                                            >
                                                <QrIcon className="h-4 w-4" />
                                                <span>Pay via DuitNow QR (Sandbox)</span>
                                            </button>

                                            <button
                                                type="button"
                                                disabled={paying}
                                                onClick={() => simulatePay('fpx_sandbox')}
                                                className="inline-flex items-center gap-2 rounded-xl border border-zinc-700 bg-zinc-900 px-4 py-2.5 text-sm font-medium text-white transition-colors hover:border-zinc-500 disabled:opacity-50"
                                            >
                                                <CreditCard className="h-4 w-4" />
                                                <span>Pay via FPX / Gateway (Sandbox)</span>
                                            </button>
                                        </>
                                    )}

                                    <button
                                        type="button"
                                        disabled={paying}
                                        onClick={cancelHold}
                                        className="ml-auto rounded-xl px-3.5 py-2.5 text-xs font-medium text-rose-300 transition-colors hover:bg-rose-500/10"
                                    >
                                        Cancel & Release Seats
                                    </button>
                                </div>
                            </div>
                        </div>
                    )}

                    {(order.status === 'expired' || order.status === 'cancelled') && (
                        <div className="mt-6 flex items-center gap-3 rounded-2xl border border-rose-500/30 bg-rose-500/10 p-5 text-sm text-rose-200">
                            <XCircle className="h-5 w-5 shrink-0 text-rose-400" />
                            <div>
                                This order was <strong>{order.status}</strong> and its {order.quantity} ticket(s) have
                                been atomically returned to the tier pool.
                            </div>
                        </div>
                    )}

                    {order.status === 'paid' && (
                        <div className="mt-6 space-y-6">
                            <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-xs text-emerald-200">
                                <div className="flex items-center gap-2">
                                    <ShieldCheck className="h-4 w-4 text-emerald-400" />
                                    <span>
                                        HMAC-SHA256 signed QR passes · Provider:{' '}
                                        <strong className="font-mono">{order.payment_provider ?? 'free'}</strong>
                                    </span>
                                </div>
                                {order.payment_ref && (
                                    <span className="font-mono text-emerald-300/80">Ref: {order.payment_ref}</span>
                                )}
                            </div>

                            <div className="grid gap-5 md:grid-cols-2">
                                {tickets.map((ticket, index) => (
                                    <div
                                        key={ticket.id}
                                        className="flex flex-col items-center rounded-2xl border border-zinc-800 bg-zinc-950 p-5 text-center"
                                    >
                                        <div className="mb-3 flex w-full items-center justify-between text-xs">
                                            <span className="font-mono text-zinc-400">
                                                PASS #{index + 1} · {ticket.code}
                                            </span>
                                            {ticket.checked_in_at ? (
                                                <span className="rounded-full bg-amber-500/15 px-2.5 py-0.5 font-medium text-amber-300">
                                                    Checked In
                                                </span>
                                            ) : (
                                                <span className="rounded-full bg-emerald-500/15 px-2.5 py-0.5 font-medium text-emerald-300">
                                                    Valid Entry
                                                </span>
                                            )}
                                        </div>

                                        <QrCode value={ticket.qr_payload} size={184} />

                                        <div className="mt-4">
                                            <div className="text-base font-semibold text-white">
                                                {ticket.attendee_name}
                                            </div>
                                            <div className="text-xs text-zinc-400">
                                                {tier.name} · {event.venue}
                                            </div>
                                            <div className="mt-0.5 text-xs text-zinc-500">
                                                {formatEventDate(event.starts_at, locale)}
                                            </div>
                                        </div>

                                        <button
                                            type="button"
                                            onClick={() => void copyPayload(ticket)}
                                            className="mt-4 inline-flex w-full items-center justify-center gap-1.5 rounded-xl border border-zinc-800 bg-zinc-900 px-3 py-2 font-mono text-[11px] text-zinc-300 transition-colors hover:border-zinc-700 hover:text-white"
                                        >
                                            {copiedId === ticket.id ? (
                                                <>
                                                    <Check className="h-3.5 w-3.5 text-emerald-400" />
                                                    <span>Copied signed TK1 token!</span>
                                                </>
                                            ) : (
                                                <>
                                                    <Copy className="h-3.5 w-3.5" />
                                                    <span>Copy Signed QR Token</span>
                                                </>
                                            )}
                                        </button>
                                    </div>
                                ))}
                            </div>
                        </div>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}

function StatusBadge({ status }: { status: OrderRecord['status'] }) {
    if (status === 'paid') {
        return (
            <span className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 px-3 py-1 text-xs font-semibold text-emerald-300 ring-1 ring-emerald-500/30">
                <CheckCircle2 className="h-3.5 w-3.5" />
                Paid & Issued
            </span>
        );
    }
    if (status === 'pending') {
        return (
            <span className="inline-flex items-center gap-1.5 rounded-full bg-amber-500/15 px-3 py-1 text-xs font-semibold text-amber-300 ring-1 ring-amber-500/30">
                <AlertTriangle className="h-3.5 w-3.5" />
                Hold Active
            </span>
        );
    }
    return (
        <span className="inline-flex items-center gap-1.5 rounded-full bg-rose-500/15 px-3 py-1 text-xs font-semibold text-rose-300 ring-1 ring-rose-500/30">
            <XCircle className="h-3.5 w-3.5" />
            {status.toUpperCase()}
        </span>
    );
}
