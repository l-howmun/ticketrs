import { Head, Link, usePage } from '@inertiajs/react';
import { Calendar, MapPin, Search, ShieldCheck, Ticket, X } from 'lucide-react';
import { useMemo, useState, type CSSProperties } from 'react';

import {
    Badge,
    Button,
    ButtonAnchor,
    ButtonLink,
    Card,
    EmptyState,
    Input,
    Select,
    StatCard,
} from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { useI18n, type TranslationParams } from '../../lib/i18n';
import { formatEventSchedule, formatMoney, type EventCard, type SharedPageProps } from '../../types/ticketing';

interface Stats {
    eventsCount: number;
    availableSeats: number;
    ticketsIssued: number;
    ticketsCheckedIn: number;
}

interface Props {
    events: EventCard[];
    pastEvents: EventCard[];
    stats: Stats;
}

type PricingFilter = 'all' | 'free' | 'paid';

function EventCardItem({
    event,
    locale,
    isPast,
    index,
    t,
}: {
    event: EventCard;
    locale: string;
    isPast: boolean;
    index: number;
    t: (key: string, params?: TranslationParams) => string;
}) {
    const sold = Math.max(0, event.total_capacity - event.total_remaining);
    const pct = event.total_capacity > 0 ? Math.min(100, Math.round((sold / event.total_capacity) * 100)) : 0;
    const isSoldOut = event.total_remaining === 0;
    const isAboveFold = !isPast && index < 2;

    return (
        <Card interactive padding="none" className="flex flex-col overflow-hidden">
            <Link
                href={`/events/${event.slug}`}
                prefetch
                className="group relative block aspect-[16/9] w-full overflow-hidden border-b border-line bg-surface-inset"
            >
                {event.cover_image_url ? (
                    <img
                        src={event.cover_image_url}
                        alt={event.title}
                        width={1280}
                        height={720}
                        decoding="async"
                        loading={isAboveFold ? undefined : 'lazy'}
                        fetchPriority={!isPast && index === 0 ? 'high' : undefined}
                        className="h-full w-full object-cover motion-safe:transition-transform motion-safe:duration-300 motion-safe:group-hover:scale-[1.02]"
                    />
                ) : (
                    <div className="flex h-full w-full flex-col justify-between bg-gradient-to-br from-surface-elevated via-surface-inset to-brand/15 p-4">
                        <div className="flex items-center justify-between">
                            <span className="font-mono text-[11px] font-medium uppercase tracking-wider text-ink-subtle">
                                {event.organizer_name}
                            </span>
                            <Ticket aria-hidden="true" className="h-4 w-4 text-brand-text/70" />
                        </div>
                        <div className="line-clamp-1 text-sm font-medium text-ink-muted">{event.venue}</div>
                    </div>
                )}
            </Link>

            <div className="flex flex-1 flex-col justify-between p-5">
                <div>
                    <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-1.5">
                            <Badge tone="neutral">{event.city}</Badge>
                            {isPast && <Badge tone="neutral">{t('Ended')}</Badge>}
                        </div>
                        <span className="font-mono text-xs font-semibold text-brand-text tabular-nums">
                            {event.is_free || event.min_price_sen === 0
                                ? t('FREE RSVP')
                                : t('From :price', {
                                      price: formatMoney(event.min_price_sen, event.currency, locale, t('FREE')),
                                  })}
                        </span>
                    </div>

                    <Link
                        href={`/events/${event.slug}`}
                        prefetch
                        className="mt-3 block text-lg font-semibold leading-snug text-ink transition-colors hover:text-brand-text"
                    >
                        {event.title}
                    </Link>

                    <p className="mt-2 line-clamp-2 text-sm text-ink-muted">{event.description}</p>

                    <div className="mt-4 space-y-1.5 text-xs text-ink-muted">
                        <div className="flex items-center gap-2">
                            <Calendar aria-hidden="true" className="h-3.5 w-3.5 shrink-0 text-ink-subtle" />
                            <span>{formatEventSchedule(event.starts_at, event.ends_at, event.timezone, locale)}</span>
                        </div>
                        <div className="flex items-center gap-2">
                            <MapPin aria-hidden="true" className="h-3.5 w-3.5 shrink-0 text-ink-subtle" />
                            <span>{event.venue}</span>
                        </div>
                        <div className="flex items-center gap-2">
                            <ShieldCheck aria-hidden="true" className="h-3.5 w-3.5 shrink-0 text-ink-subtle" />
                            <span>
                                {t('By')}{' '}
                                {event.organizer_handle ? (
                                    <Link
                                        href={`/o/${event.organizer_handle}`}
                                        className="font-medium text-ink-secondary transition-colors hover:text-brand-text"
                                    >
                                        {event.organizer_name}
                                    </Link>
                                ) : (
                                    event.organizer_name
                                )}
                            </span>
                        </div>
                    </div>
                </div>

                <div className="mt-5 border-t border-line/80 pt-4">
                    <div className="mb-1.5 flex items-center justify-between text-xs tabular-nums">
                        <span
                            className={
                                isPast
                                    ? 'text-ink-subtle'
                                    : isSoldOut
                                      ? 'font-medium text-danger-soft'
                                      : 'text-ink-muted'
                            }
                        >
                            {isPast
                                ? t('Event ended')
                                : isSoldOut
                                  ? t('Sold out')
                                  : t(':remaining / :capacity left', {
                                        remaining: event.total_remaining,
                                        capacity: event.total_capacity,
                                    })}
                        </span>
                        <span className="font-mono text-ink-subtle">{t(':pct% claimed', { pct })}</span>
                    </div>
                    <progress
                        value={pct}
                        max={100}
                        aria-label={t(':pct% of tickets claimed for :title', { pct, title: event.title })}
                        className="capacity-progress block h-1.5 w-full"
                        style={
                            {
                                '--progress-bar-fill': isPast
                                    ? 'var(--color-ink-subtle)'
                                    : isSoldOut
                                      ? 'var(--color-danger)'
                                      : 'var(--color-brand)',
                            } as CSSProperties
                        }
                    />

                    <div className="mt-4">
                        <ButtonLink
                            href={`/events/${event.slug}`}
                            prefetch
                            variant={isPast || isSoldOut ? 'subtle' : 'secondary'}
                            size="sm"
                            fullWidth
                            className="font-semibold"
                        >
                            {isPast || isSoldOut ? t('View Event') : event.is_free ? t('RSVP Free') : t('Get Tickets')}
                        </ButtonLink>
                    </div>
                </div>
            </div>
        </Card>
    );
}

export default function Index({ events, pastEvents, stats }: Props) {
    const { props } = usePage<SharedPageProps>();
    const { t, intlLocale } = useI18n();
    const site = props.site;
    const siteName = site?.name ?? 'TicketRS';

    const [searchQuery, setSearchQuery] = useState('');
    const [selectedCity, setSelectedCity] = useState('all');
    const [pricingFilter, setPricingFilter] = useState<PricingFilter>('all');

    const cities = useMemo(() => {
        const unique = new Set<string>();
        for (const event of events) {
            const trimmed = event.city.trim();
            if (trimmed.length > 0) {
                unique.add(trimmed);
            }
        }
        return Array.from(unique).sort((a, b) => a.localeCompare(b));
    }, [events]);

    const filteredEvents = useMemo(() => {
        const needle = searchQuery.trim().toLowerCase();
        return events.filter((event) => {
            if (selectedCity !== 'all' && event.city !== selectedCity) {
                return false;
            }
            const isFreeEvent = event.is_free || event.min_price_sen === 0;
            if (pricingFilter === 'free' && !isFreeEvent) {
                return false;
            }
            if (pricingFilter === 'paid' && isFreeEvent) {
                return false;
            }
            if (needle.length > 0) {
                const haystack = `${event.title} ${event.description} ${event.venue} ${event.city} ${event.organizer_name}`;
                if (!haystack.toLowerCase().includes(needle)) {
                    return false;
                }
            }
            return true;
        });
    }, [events, searchQuery, selectedCity, pricingFilter]);

    const isFiltered = searchQuery.trim().length > 0 || selectedCity !== 'all' || pricingFilter !== 'all';

    function clearFilters() {
        setSearchQuery('');
        setSelectedCity('all');
        setPricingFilter('all');
    }

    return (
        <AppLayout>
            <Head title={t(':name — Event Ticketing', { name: siteName })} />

            <Card variant="hero" padding="lg" className="sm:p-10">
                <div className="max-w-3xl">
                    <h1 className="text-3xl font-semibold tracking-tight text-ink sm:text-5xl">
                        {siteName} — <span className="text-brand-text">{t('simple, fast')}</span>{' '}
                        {t('event ticketing.')}
                    </h1>

                    <p className="mt-4 max-w-2xl text-base leading-relaxed text-ink-muted">
                        {site?.tagline ?? t('Reserve your spot online and get your QR pass delivered instantly.')}
                    </p>

                    <div className="mt-6 flex flex-wrap gap-3">
                        <ButtonAnchor href="#events-grid" variant="primary" size="md">
                            {t('Browse Upcoming Events')}
                        </ButtonAnchor>
                        <ButtonLink href={props.auth?.user ? '/events/create' : '/login'} variant="secondary" size="md">
                            {props.auth?.user ? t('Host an Event') : t('Organizer Sign In')}
                        </ButtonLink>
                    </div>
                </div>

                <div className="mt-8 grid grid-cols-2 gap-3 border-t border-line/80 pt-6 sm:grid-cols-4">
                    <StatCard variant="inset" label={t('Upcoming Events')} value={String(stats.eventsCount)} />
                    <StatCard
                        variant="inset"
                        label={t('Available Seats')}
                        value={String(stats.availableSeats)}
                        accent
                    />
                    <StatCard variant="inset" label={t('Tickets Issued')} value={String(stats.ticketsIssued)} />
                    <StatCard variant="inset" label={t('Checked In')} value={String(stats.ticketsCheckedIn)} />
                </div>
            </Card>

            <section id="events-grid" className="mt-10">
                <div className="mb-5 flex flex-wrap items-end justify-between gap-4">
                    <div>
                        <h2 className="text-xl font-semibold tracking-tight text-ink">{t('Upcoming Events')}</h2>
                        <p className="mt-1 text-sm text-ink-muted">
                            {t('Reserve free RSVPs or paid tickets and receive your digital QR pass immediately.')}
                        </p>
                    </div>
                    {events.length > 0 && (
                        <p role="status" className="font-mono text-xs text-ink-subtle tabular-nums">
                            {isFiltered
                                ? t('Showing :shown of :total upcoming events', {
                                      shown: filteredEvents.length,
                                      total: events.length,
                                  })
                                : events.length === 1
                                  ? t(':count upcoming event', { count: events.length })
                                  : t(':count upcoming events', { count: events.length })}
                        </p>
                    )}
                </div>

                {events.length > 0 && (
                    <search aria-label={t('Filter upcoming events')} className="mb-6">
                        <Card padding="sm" className="p-3">
                            <div className="flex flex-col gap-3 md:flex-row md:items-center">
                                <div className="relative min-w-0 flex-1">
                                    <Search
                                        aria-hidden="true"
                                        className="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-ink-subtle"
                                    />
                                    <label htmlFor="events-search-input" className="sr-only">
                                        {t('Search upcoming events')}
                                    </label>
                                    <Input
                                        id="events-search-input"
                                        type="search"
                                        value={searchQuery}
                                        onChange={(e) => setSearchQuery(e.target.value)}
                                        placeholder={t('Search events, venues, cities, or organizers...')}
                                        className={searchQuery ? 'pl-9 pr-9' : 'pl-9'}
                                    />
                                    {searchQuery && (
                                        <button
                                            type="button"
                                            onClick={() => setSearchQuery('')}
                                            aria-label={t('Clear search')}
                                            className="absolute top-1/2 right-2 -translate-y-1/2 rounded-lg p-1 text-ink-subtle transition-colors hover:text-ink focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                                        >
                                            <X className="h-3.5 w-3.5" />
                                        </button>
                                    )}
                                </div>

                                <div className="flex flex-wrap items-center gap-2">
                                    {cities.length > 1 && (
                                        <div className="min-w-[140px]">
                                            <label htmlFor="events-city-filter" className="sr-only">
                                                {t('Filter by city')}
                                            </label>
                                            <Select
                                                id="events-city-filter"
                                                value={selectedCity}
                                                onChange={(e) => setSelectedCity(e.target.value)}
                                            >
                                                <option value="all">{t('All Cities')}</option>
                                                {cities.map((city) => (
                                                    <option key={city} value={city}>
                                                        {city}
                                                    </option>
                                                ))}
                                            </Select>
                                        </div>
                                    )}

                                    <div
                                        role="group"
                                        aria-label={t('Filter by pricing')}
                                        className="inline-flex items-center gap-1 rounded-xl border border-line bg-surface-inset p-1"
                                    >
                                        {(
                                            [
                                                { id: 'all', label: t('All') },
                                                { id: 'free', label: t('Free RSVP') },
                                                { id: 'paid', label: t('Paid') },
                                            ] as const
                                        ).map((option) => {
                                            const active = pricingFilter === option.id;
                                            return (
                                                <Button
                                                    key={option.id}
                                                    type="button"
                                                    size="xs"
                                                    variant={active ? 'secondary' : 'ghost'}
                                                    aria-pressed={active}
                                                    onClick={() => setPricingFilter(option.id)}
                                                    className={active ? 'ring-1 ring-line-strong' : 'text-ink-muted'}
                                                >
                                                    {option.label}
                                                </Button>
                                            );
                                        })}
                                    </div>

                                    {isFiltered && (
                                        <Button type="button" variant="ghost" size="xs" onClick={clearFilters}>
                                            <X className="h-3.5 w-3.5" />
                                            <span>{t('Clear filters')}</span>
                                        </Button>
                                    )}
                                </div>
                            </div>
                        </Card>
                    </search>
                )}

                {events.length === 0 ? (
                    <EmptyState
                        icon={<Ticket className="h-10 w-10" />}
                        title={t('No upcoming events published yet')}
                        description={t('Check back soon or sign in as an organizer to publish a new event.')}
                        action={
                            <ButtonLink href="/events/create" variant="primary" size="sm">
                                {t('Create Event')}
                            </ButtonLink>
                        }
                    />
                ) : filteredEvents.length === 0 ? (
                    <EmptyState
                        icon={<Search className="h-10 w-10" />}
                        title={t('No matching events')}
                        description={t('Try adjusting your search query, city, or pricing filter.')}
                        action={
                            <Button type="button" variant="secondary" size="sm" onClick={clearFilters}>
                                {t('Clear Filters')}
                            </Button>
                        }
                    />
                ) : (
                    <div className="grid gap-5 md:grid-cols-2 lg:grid-cols-3">
                        {filteredEvents.map((event, index) => (
                            <EventCardItem
                                key={event.id}
                                event={event}
                                locale={intlLocale}
                                isPast={false}
                                index={index}
                                t={t}
                            />
                        ))}
                    </div>
                )}
            </section>

            {pastEvents.length > 0 && (
                <section className="below-fold-section mt-14 border-t border-line/60 pt-10">
                    <div className="mb-6">
                        <h2 className="text-lg font-semibold tracking-tight text-ink-secondary">{t('Past Events')}</h2>
                        <p className="mt-1 text-sm text-ink-subtle">
                            {t('Previously held events on :name.', { name: siteName })}
                        </p>
                    </div>
                    <div className="grid gap-5 opacity-85 md:grid-cols-2 lg:grid-cols-3">
                        {pastEvents.map((event, index) => (
                            <EventCardItem
                                key={event.id}
                                event={event}
                                locale={intlLocale}
                                isPast={true}
                                index={index}
                                t={t}
                            />
                        ))}
                    </div>
                </section>
            )}
        </AppLayout>
    );
}
