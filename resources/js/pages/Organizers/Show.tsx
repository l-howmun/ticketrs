import { Head, Link, usePage } from '@inertiajs/react';
import { ArrowLeft, Calendar, ExternalLink, MapPin, Ticket } from 'lucide-react';
import type { CSSProperties } from 'react';

import { Badge, ButtonAnchor, ButtonLink, Card, EmptyState, StatCard } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { useI18n, type TranslationParams } from '../../lib/i18n';
import { formatEventSchedule, formatMoney, type EventCard, type SharedPageProps } from '../../types/ticketing';

interface OrganizerProfile {
    name: string;
    handle: string;
    bio: string | null;
    website: string | null;
    avatar: string | null;
    brandColor?: string | null;
    customDomain?: string | null;
}

interface Props {
    organizer: OrganizerProfile;
    events: EventCard[];
    pastEvents: EventCard[];
    stats: {
        upcomingCount: number;
        pastCount: number;
        availableSeats: number;
    };
}

function OrganizerEventCard({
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

export default function Show({ organizer, events, pastEvents, stats }: Props) {
    const { props } = usePage<SharedPageProps>();
    const { t, intlLocale } = useI18n();
    const site = props.site;
    const siteName = site?.name ?? 'TicketRS';
    const isCustomDomain = Boolean(site?.customDomain);
    const initials = organizer.name
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((part) => part[0]?.toUpperCase() ?? '')
        .join('');

    return (
        <AppLayout brandColor={organizer.brandColor}>
            <Head title={`${organizer.name} (@${organizer.handle}) — ${siteName}`} />

            {!isCustomDomain && (
                <div className="mb-6">
                    <Link
                        href="/"
                        className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                    >
                        <ArrowLeft aria-hidden="true" className="h-4 w-4" />
                        <span>{t('All events')}</span>
                    </Link>
                </div>
            )}

            <Card variant="hero" padding="lg" className="sm:p-8">
                <div className="flex flex-wrap items-start justify-between gap-6">
                    <div className="flex min-w-0 flex-1 items-start gap-4">
                        {organizer.avatar ? (
                            <img
                                src={organizer.avatar}
                                alt={organizer.name}
                                width={64}
                                height={64}
                                className="h-16 w-16 shrink-0 rounded-2xl border border-line object-cover"
                            />
                        ) : (
                            <div className="flex h-16 w-16 shrink-0 items-center justify-center rounded-2xl border border-brand/30 bg-brand/15 font-mono text-lg font-semibold text-brand-text">
                                {initials || 'OR'}
                            </div>
                        )}
                        <div className="min-w-0 flex-1">
                            <div className="flex flex-wrap items-center gap-2">
                                <h1 className="text-2xl font-semibold tracking-tight text-ink sm:text-3xl">
                                    {organizer.name}
                                </h1>
                                <Badge tone="brand" mono>
                                    @{organizer.handle}
                                </Badge>
                                {organizer.customDomain && (
                                    <Badge tone="neutral" mono>
                                        {organizer.customDomain}
                                    </Badge>
                                )}
                            </div>
                            {organizer.bio ? (
                                <p className="mt-2 max-w-2xl text-sm leading-relaxed text-ink-secondary">
                                    {organizer.bio}
                                </p>
                            ) : (
                                <p className="mt-2 text-sm text-ink-muted">
                                    {t('Verified community organizer hosting events on :name.', { name: siteName })}
                                </p>
                            )}
                            {organizer.website && (
                                <div className="mt-4">
                                    <ButtonAnchor
                                        href={organizer.website}
                                        target="_blank"
                                        rel="noopener noreferrer"
                                        variant="secondary"
                                        size="sm"
                                    >
                                        <ExternalLink className="h-3.5 w-3.5" />
                                        <span>{t('Visit Website')}</span>
                                    </ButtonAnchor>
                                </div>
                            )}
                        </div>
                    </div>

                    <div className="grid w-full grid-cols-3 gap-3 sm:w-auto sm:min-w-[320px]">
                        <StatCard variant="inset" label={t('Upcoming')} value={String(stats.upcomingCount)} />
                        <StatCard variant="inset" label={t('Seats Left')} value={String(stats.availableSeats)} accent />
                        <StatCard variant="inset" label={t('Past')} value={String(stats.pastCount)} />
                    </div>
                </div>
            </Card>

            <section className="mt-10">
                <h2 className="mb-5 text-xl font-semibold tracking-tight text-ink">{t('Upcoming Events')}</h2>
                {events.length === 0 ? (
                    <EmptyState
                        icon={<Ticket className="h-10 w-10" />}
                        title={t('No upcoming events right now')}
                        description={t('Check back soon for new events hosted by :name.', { name: organizer.name })}
                        action={
                            <ButtonLink href="/" variant="secondary" size="sm">
                                {t('Browse All Events')}
                            </ButtonLink>
                        }
                    />
                ) : (
                    <div className="grid gap-5 md:grid-cols-2 lg:grid-cols-3">
                        {events.map((event, index) => (
                            <OrganizerEventCard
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
                    <h2 className="mb-5 text-lg font-semibold tracking-tight text-ink-secondary">{t('Past Events')}</h2>
                    <div className="grid gap-5 opacity-85 md:grid-cols-2 lg:grid-cols-3">
                        {pastEvents.map((event, index) => (
                            <OrganizerEventCard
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
