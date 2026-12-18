import { Head, Link, usePage } from '@inertiajs/react';
import { Calendar, MapPin, ShieldCheck, Ticket, Zap } from 'lucide-react';

import AppLayout from '../../layouts/AppLayout';
import { formatEventDate, formatMoney, type EventCard, type SharedPageProps } from '../../types/ticketing';

interface Stats {
    eventsCount: number;
    ticketsIssued: number;
    ticketsCheckedIn: number;
    laravelVersion: string;
}

interface Props {
    events: EventCard[];
    stats: Stats;
}

export default function Index({ events, stats }: Props) {
    const { props } = usePage<SharedPageProps>();
    const site = props.site;
    const locale = site?.defaultLocale ?? 'en-MY';
    const siteName = site?.name ?? 'TicketRS';

    return (
        <AppLayout>
            <Head title={`${siteName} — Self-Hosted Event Ticketing in Laravel Rust`} />

            <section className="relative overflow-hidden rounded-3xl border border-zinc-800 bg-gradient-to-br from-zinc-900 via-zinc-950 to-emerald-950/30 p-6 sm:p-10">
                <div className="max-w-3xl">
                    <div className="mb-4 inline-flex items-center gap-2 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3 py-1 text-xs font-medium text-emerald-300">
                        <Zap className="h-3.5 w-3.5" />
                        <span>Laravel Rust v{stats.laravelVersion} · Single Binary · Zero Oversells</span>
                    </div>

                    <h1 className="text-3xl font-semibold tracking-tight text-white sm:text-5xl">
                        {siteName} — <span className="text-emerald-400">zero-bloat</span> event ticketing.
                    </h1>

                    <p className="mt-4 max-w-2xl text-base leading-relaxed text-zinc-400">
                        {site?.tagline ??
                            'Self-hosted, single-binary ticketing with atomic seat holds, Durable Workflows, BYO payments, and mobile signed QR check-in.'}
                    </p>

                    <div className="mt-6 flex flex-wrap gap-3">
                        <Link
                            href={props.auth?.user ? '/events/create' : '/login'}
                            className="inline-flex items-center gap-2 rounded-xl bg-emerald-500 px-5 py-2.5 text-sm font-semibold text-zinc-950 transition-colors hover:bg-emerald-400"
                        >
                            {props.auth?.user ? 'Launch an Event' : 'Organizer Sign In'}
                        </Link>
                        <a
                            href="#events-grid"
                            className="inline-flex items-center gap-2 rounded-xl border border-zinc-700 bg-zinc-900/80 px-5 py-2.5 text-sm font-medium text-zinc-200 transition-colors hover:border-zinc-600 hover:bg-zinc-900"
                        >
                            Browse Live Events
                        </a>
                    </div>
                </div>

                <div className="mt-8 grid grid-cols-2 gap-3 border-t border-zinc-800/80 pt-6 sm:grid-cols-4">
                    <StatBox label="Live Events" value={String(stats.eventsCount)} />
                    <StatBox label="QR Passes Issued" value={String(stats.ticketsIssued)} />
                    <StatBox label="Checked In" value={String(stats.ticketsCheckedIn)} />
                    <StatBox label="Oversell Tolerance" value="0.00%" accent />
                </div>
            </section>

            <section id="events-grid" className="mt-10">
                <div className="mb-6 flex items-end justify-between gap-4">
                    <div>
                        <h2 className="text-xl font-semibold text-white">Upcoming Events</h2>
                        <p className="mt-1 text-sm text-zinc-400">
                            Free instant RSVPs and paid events with atomic seat locks and HMAC-signed QR passes.
                        </p>
                    </div>
                </div>

                {events.length === 0 ? (
                    <div className="rounded-2xl border border-dashed border-zinc-800 bg-zinc-900/40 p-12 text-center">
                        <Ticket className="mx-auto h-10 w-10 text-zinc-600" />
                        <h3 className="mt-3 text-base font-medium text-white">No events published yet</h3>
                        <p className="mt-1 text-sm text-zinc-400">
                            Sign in as an organizer to publish your first event.
                        </p>
                        <Link
                            href="/events/create"
                            className="mt-4 inline-flex rounded-xl bg-emerald-500 px-4 py-2 text-sm font-medium text-zinc-950 hover:bg-emerald-400"
                        >
                            Create Event
                        </Link>
                    </div>
                ) : (
                    <div className="grid gap-5 md:grid-cols-2 lg:grid-cols-3">
                        {events.map((event) => {
                            const sold = Math.max(0, event.total_capacity - event.total_remaining);
                            const pct =
                                event.total_capacity > 0
                                    ? Math.min(100, Math.round((sold / event.total_capacity) * 100))
                                    : 0;
                            const isSoldOut = event.total_remaining === 0;

                            return (
                                <article
                                    key={event.id}
                                    className="flex flex-col justify-between rounded-2xl border border-zinc-800 bg-zinc-900/60 p-5 transition-colors hover:border-zinc-700"
                                >
                                    <div>
                                        <div className="flex items-center justify-between gap-2">
                                            <span className="inline-flex items-center gap-1 rounded-full bg-zinc-800 px-2.5 py-0.5 text-xs font-medium text-zinc-300">
                                                {event.city}
                                            </span>
                                            <span className="font-mono text-xs font-semibold text-emerald-400">
                                                {event.is_free || event.min_price_sen === 0
                                                    ? 'FREE RSVP'
                                                    : `From ${formatMoney(event.min_price_sen, event.currency, locale)}`}
                                            </span>
                                        </div>

                                        <Link
                                            href={`/events/${event.slug}`}
                                            prefetch
                                            className="mt-3 block text-lg font-semibold leading-snug text-white transition-colors hover:text-emerald-400"
                                        >
                                            {event.title}
                                        </Link>

                                        <p className="mt-2 line-clamp-2 text-sm text-zinc-400">{event.description}</p>

                                        <div className="mt-4 space-y-1.5 text-xs text-zinc-400">
                                            <div className="flex items-center gap-2">
                                                <Calendar className="h-3.5 w-3.5 text-zinc-500" />
                                                <span>{formatEventDate(event.starts_at, locale)}</span>
                                            </div>
                                            <div className="flex items-center gap-2">
                                                <MapPin className="h-3.5 w-3.5 text-zinc-500" />
                                                <span>{event.venue}</span>
                                            </div>
                                            <div className="flex items-center gap-2">
                                                <ShieldCheck className="h-3.5 w-3.5 text-zinc-500" />
                                                <span>By {event.organizer_name}</span>
                                            </div>
                                        </div>
                                    </div>

                                    <div className="mt-5 border-t border-zinc-800/80 pt-4">
                                        <div className="mb-1.5 flex items-center justify-between text-xs">
                                            <span className={isSoldOut ? 'font-medium text-rose-400' : 'text-zinc-400'}>
                                                {isSoldOut
                                                    ? 'Sold out'
                                                    : `${event.total_remaining} / ${event.total_capacity} left`}
                                            </span>
                                            <span className="font-mono text-zinc-500">{pct}% claimed</span>
                                        </div>
                                        <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                                            <div
                                                className={`h-full rounded-full transition-all ${
                                                    isSoldOut ? 'bg-rose-500' : 'bg-emerald-500'
                                                }`}
                                                style={{ width: `${pct}%` }}
                                            />
                                        </div>

                                        <div className="mt-4">
                                            <Link
                                                href={`/events/${event.slug}`}
                                                prefetch
                                                className="block w-full rounded-xl bg-white px-3.5 py-2 text-center text-xs font-semibold text-zinc-950 transition-colors hover:bg-zinc-200"
                                            >
                                                {isSoldOut ? 'View Event' : event.is_free ? 'RSVP Free' : 'Get Tickets'}
                                            </Link>
                                        </div>
                                    </div>
                                </article>
                            );
                        })}
                    </div>
                )}
            </section>
        </AppLayout>
    );
}

function StatBox({ label, value, accent = false }: { label: string; value: string; accent?: boolean }) {
    return (
        <div className="rounded-xl border border-zinc-800/80 bg-zinc-900/60 px-4 py-3">
            <div className="text-[11px] font-medium uppercase tracking-wider text-zinc-500">{label}</div>
            <div className={`mt-1 font-mono text-2xl font-semibold ${accent ? 'text-emerald-400' : 'text-white'}`}>
                {value}
            </div>
        </div>
    );
}
