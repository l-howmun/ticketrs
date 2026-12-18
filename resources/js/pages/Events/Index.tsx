import { Head, Link, usePage } from '@inertiajs/react';
import { Calendar, MapPin, ShieldCheck, Ticket, Zap } from 'lucide-react';

import { Badge, ButtonAnchor, ButtonLink, Card, EmptyState, StatCard } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { formatEventSchedule, formatMoney, type EventCard, type SharedPageProps } from '../../types/ticketing';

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

            <Card variant="hero" padding="lg" className="sm:p-10">
                <div className="max-w-3xl">
                    <Badge tone="brand" size="md" className="mb-4">
                        <Zap className="h-3.5 w-3.5" />
                        <span>Laravel Rust v{stats.laravelVersion} · Single Binary · Zero Oversells</span>
                    </Badge>

                    <h1 className="text-3xl font-semibold tracking-tight text-ink sm:text-5xl">
                        {siteName} — <span className="text-brand-text">zero-bloat</span> event ticketing.
                    </h1>

                    <p className="mt-4 max-w-2xl text-base leading-relaxed text-ink-muted">
                        {site?.tagline ??
                            'Self-hosted, single-binary ticketing with atomic seat holds, Durable Workflows, BYO payments, and mobile signed QR check-in.'}
                    </p>

                    <div className="mt-6 flex flex-wrap gap-3">
                        <ButtonLink href={props.auth?.user ? '/events/create' : '/login'} variant="primary" size="md">
                            {props.auth?.user ? 'Launch an Event' : 'Organizer Sign In'}
                        </ButtonLink>
                        <ButtonAnchor href="#events-grid" variant="secondary" size="md">
                            Browse Live Events
                        </ButtonAnchor>
                    </div>
                </div>

                <div className="mt-8 grid grid-cols-2 gap-3 border-t border-line/80 pt-6 sm:grid-cols-4">
                    <StatCard variant="inset" label="Live Events" value={String(stats.eventsCount)} />
                    <StatCard variant="inset" label="QR Passes Issued" value={String(stats.ticketsIssued)} />
                    <StatCard variant="inset" label="Checked In" value={String(stats.ticketsCheckedIn)} />
                    <StatCard variant="inset" label="Oversell Tolerance" value="0.00%" accent />
                </div>
            </Card>

            <section id="events-grid" className="mt-10">
                <div className="mb-6 flex items-end justify-between gap-4">
                    <div>
                        <h2 className="text-xl font-semibold tracking-tight text-ink">Upcoming Events</h2>
                        <p className="mt-1 text-sm text-ink-muted">
                            Free instant RSVPs and paid events with atomic seat locks and HMAC-signed QR passes.
                        </p>
                    </div>
                </div>

                {events.length === 0 ? (
                    <EmptyState
                        icon={<Ticket className="h-10 w-10" />}
                        title="No events published yet"
                        description="Sign in as an organizer to publish your first event."
                        action={
                            <ButtonLink href="/events/create" variant="primary" size="sm">
                                Create Event
                            </ButtonLink>
                        }
                    />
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
                                <Card
                                    key={event.id}
                                    interactive
                                    padding="none"
                                    className="flex flex-col overflow-hidden"
                                >
                                    <Link
                                        href={`/events/${event.slug}`}
                                        prefetch
                                        className="group relative block aspect-[16/9] w-full overflow-hidden border-b border-line bg-surface-inset"
                                    >
                                        {event.cover_image_url ? (
                                            <img
                                                src={event.cover_image_url}
                                                alt={event.title}
                                                loading="lazy"
                                                className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.02]"
                                            />
                                        ) : (
                                            <div className="flex h-full w-full flex-col justify-between bg-gradient-to-br from-surface-elevated via-surface-inset to-brand/15 p-4">
                                                <div className="flex items-center justify-between">
                                                    <span className="font-mono text-[11px] font-medium uppercase tracking-wider text-ink-subtle">
                                                        {event.organizer_name}
                                                    </span>
                                                    <Ticket className="h-4 w-4 text-brand-text/70" />
                                                </div>
                                                <div className="line-clamp-1 text-sm font-medium text-ink-muted">
                                                    {event.venue}
                                                </div>
                                            </div>
                                        )}
                                    </Link>

                                    <div className="flex flex-1 flex-col justify-between p-5">
                                        <div>
                                            <div className="flex items-center justify-between gap-2">
                                                <Badge tone="neutral">{event.city}</Badge>
                                                <span className="font-mono text-xs font-semibold text-brand-text tabular-nums">
                                                    {event.is_free || event.min_price_sen === 0
                                                        ? 'FREE RSVP'
                                                        : `From ${formatMoney(event.min_price_sen, event.currency, locale)}`}
                                                </span>
                                            </div>

                                            <Link
                                                href={`/events/${event.slug}`}
                                                prefetch
                                                className="mt-3 block text-lg font-semibold leading-snug text-ink transition-colors hover:text-brand-text"
                                            >
                                                {event.title}
                                            </Link>

                                            <p className="mt-2 line-clamp-2 text-sm text-ink-muted">
                                                {event.description}
                                            </p>

                                            <div className="mt-4 space-y-1.5 text-xs text-ink-muted">
                                                <div className="flex items-center gap-2">
                                                    <Calendar className="h-3.5 w-3.5 shrink-0 text-ink-subtle" />
                                                    <span>
                                                        {formatEventSchedule(
                                                            event.starts_at,
                                                            event.ends_at,
                                                            event.timezone,
                                                            locale,
                                                        )}
                                                    </span>
                                                </div>
                                                <div className="flex items-center gap-2">
                                                    <MapPin className="h-3.5 w-3.5 shrink-0 text-ink-subtle" />
                                                    <span>{event.venue}</span>
                                                </div>
                                                <div className="flex items-center gap-2">
                                                    <ShieldCheck className="h-3.5 w-3.5 shrink-0 text-ink-subtle" />
                                                    <span>By {event.organizer_name}</span>
                                                </div>
                                            </div>
                                        </div>

                                        <div className="mt-5 border-t border-line/80 pt-4">
                                            <div className="mb-1.5 flex items-center justify-between text-xs tabular-nums">
                                                <span
                                                    className={
                                                        isSoldOut ? 'font-medium text-danger-soft' : 'text-ink-muted'
                                                    }
                                                >
                                                    {isSoldOut
                                                        ? 'Sold out'
                                                        : `${event.total_remaining} / ${event.total_capacity} left`}
                                                </span>
                                                <span className="font-mono text-ink-subtle">{pct}% claimed</span>
                                            </div>
                                            <div className="h-1.5 w-full overflow-hidden rounded-full bg-surface-elevated">
                                                <div
                                                    className={`h-full rounded-full transition-all ${
                                                        isSoldOut ? 'bg-danger' : 'bg-brand'
                                                    }`}
                                                    style={{ width: `${pct}%` }}
                                                />
                                            </div>

                                            <div className="mt-4">
                                                <ButtonLink
                                                    href={`/events/${event.slug}`}
                                                    prefetch
                                                    variant={isSoldOut ? 'subtle' : 'secondary'}
                                                    size="sm"
                                                    fullWidth
                                                    className="font-semibold"
                                                >
                                                    {isSoldOut
                                                        ? 'View Event'
                                                        : event.is_free
                                                          ? 'RSVP Free'
                                                          : 'Get Tickets'}
                                                </ButtonLink>
                                            </div>
                                        </div>
                                    </div>
                                </Card>
                            );
                        })}
                    </div>
                )}
            </section>
        </AppLayout>
    );
}
