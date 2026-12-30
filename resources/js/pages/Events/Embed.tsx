import { Head, usePage } from '@inertiajs/react';
import { CalendarDays, ExternalLink, MapPin } from 'lucide-react';
import { useEffect } from 'react';

import { Badge, ButtonAnchor, Card } from '../../components/ui';
import { useI18n } from '../../lib/i18n';
import {
    applyBrandColor,
    formatEventSchedule,
    formatMoney,
    formatTaxPct,
    type EventRecord,
    type SharedPageProps,
    type TicketTier,
} from '../../types/ticketing';

interface Props {
    event: EventRecord;
    tiers: TicketTier[];
    brandColor?: string | null;
    publicEventUrl: string;
    sharedRemaining?: number | null;
}

export default function Embed({ event, tiers, brandColor = null, publicEventUrl, sharedRemaining = null }: Props) {
    const page = usePage<SharedPageProps>();
    const { t, intlLocale: locale } = useI18n();
    const effectiveBrandColor =
        brandColor ?? page.props.site?.customDomain?.brandColor ?? page.props.site?.brandColor ?? null;
    const siteName = page.props.site?.name ?? 'TicketRS';
    const showPoweredBy = page.props.site?.showPoweredBy !== false;
    const hasActiveTier = tiers.some(
        (tier) => (!tier.sales_status || tier.sales_status === 'on_sale') && tier.remaining > 0,
    );
    const hasTax = !event.is_free && (event.tax_rate_bps ?? 0) > 0;
    const taxLabel = event.tax_label?.trim() || 'Tax';

    useEffect(() => {
        applyBrandColor(effectiveBrandColor);
    }, [effectiveBrandColor]);

    const ctaLabel = hasActiveTier ? (event.is_free ? t('RSVP Free') : t('Get Tickets')) : t('View Event');

    return (
        <div className="flex min-h-screen flex-col justify-between bg-canvas p-4 text-ink">
            <Head title={event.title} />

            <div className="mx-auto flex w-full max-w-lg flex-1 flex-col gap-4">
                <Card variant="elevated" padding="md" className="space-y-4">
                    <div className="space-y-2">
                        <div className="flex items-start justify-between gap-3">
                            <h1 className="text-lg font-semibold tracking-tight text-ink">{event.title}</h1>
                            {event.is_free && <Badge tone="success">{t('Free')}</Badge>}
                        </div>

                        <div className="space-y-1 text-xs text-ink-muted">
                            <p className="flex items-center gap-1.5">
                                <CalendarDays aria-hidden="true" className="h-3.5 w-3.5 shrink-0 text-brand-text" />
                                <span>
                                    {formatEventSchedule(event.starts_at, event.ends_at, locale, event.timezone)}
                                </span>
                            </p>
                            <p className="flex items-center gap-1.5">
                                <MapPin aria-hidden="true" className="h-3.5 w-3.5 shrink-0 text-ink-subtle" />
                                <span>
                                    {event.venue}, {event.city}
                                </span>
                            </p>
                        </div>

                        {sharedRemaining !== null && event.max_capacity != null && (
                            <p className="font-mono text-[11px] text-ink-subtle tabular-nums">
                                {t(':remaining of :max venue seats left', {
                                    remaining: sharedRemaining,
                                    max: event.max_capacity,
                                })}
                            </p>
                        )}
                    </div>

                    {tiers.length === 0 ? (
                        <Card variant="inset" padding="sm" className="py-6 text-center text-xs text-ink-muted">
                            {t('Sales Open Soon')}
                        </Card>
                    ) : (
                        <ul className="space-y-2" aria-label={t('Available Seats')}>
                            {tiers.map((tier) => {
                                const status = tier.sales_status ?? (tier.remaining > 0 ? 'on_sale' : 'sold_out');
                                const unavailable = status !== 'on_sale' || tier.remaining <= 0;

                                return (
                                    <li key={tier.id}>
                                        <Card
                                            variant="inset"
                                            padding="sm"
                                            className="flex items-center justify-between gap-3"
                                        >
                                            <div className="min-w-0">
                                                <div className="flex flex-wrap items-center gap-1.5">
                                                    <span className="truncate text-sm font-medium text-ink">
                                                        {tier.name}
                                                    </span>
                                                    {status === 'scheduled' && (
                                                        <Badge tone="info" size="sm">
                                                            {t('Starts Soon')}
                                                        </Badge>
                                                    )}
                                                    {status === 'ended' && (
                                                        <Badge tone="neutral" size="sm">
                                                            {t('Sales Ended')}
                                                        </Badge>
                                                    )}
                                                    {(status === 'sold_out' ||
                                                        (status === 'on_sale' && tier.remaining <= 0)) && (
                                                        <Badge tone="danger" size="sm">
                                                            {t('Sold Out')}
                                                        </Badge>
                                                    )}
                                                </div>
                                                {tier.description && (
                                                    <p className="mt-0.5 line-clamp-1 text-xs text-ink-muted">
                                                        {tier.description}
                                                    </p>
                                                )}
                                                {!unavailable && (
                                                    <p className="mt-0.5 font-mono text-[11px] text-ink-subtle tabular-nums">
                                                        {t(':remaining / :capacity left', {
                                                            remaining: tier.remaining,
                                                            capacity: tier.capacity,
                                                        })}
                                                    </p>
                                                )}
                                            </div>
                                            <span
                                                className={
                                                    unavailable
                                                        ? 'shrink-0 font-mono text-sm font-semibold text-ink-subtle tabular-nums'
                                                        : 'shrink-0 font-mono text-sm font-semibold text-brand-text tabular-nums'
                                                }
                                            >
                                                {formatMoney(tier.price_sen, event.currency, locale, t('Free'))}
                                            </span>
                                        </Card>
                                    </li>
                                );
                            })}
                        </ul>
                    )}

                    {hasTax && (
                        <p className="font-mono text-[11px] text-ink-subtle tabular-nums">
                            {event.tax_inclusive
                                ? t(':label (:rate%, included)', {
                                      label: taxLabel,
                                      rate: formatTaxPct(event.tax_rate_bps ?? 0),
                                  })
                                : t(':label (:rate%)', {
                                      label: taxLabel,
                                      rate: formatTaxPct(event.tax_rate_bps ?? 0),
                                  })}
                        </p>
                    )}

                    <ButtonAnchor
                        href={publicEventUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                        variant="primary"
                        size="md"
                        fullWidth
                    >
                        <span>{ctaLabel}</span>
                        <ExternalLink aria-hidden="true" className="h-4 w-4" />
                    </ButtonAnchor>
                </Card>
            </div>

            {showPoweredBy && (
                <footer className="mt-3 text-center text-[11px] text-ink-subtle">
                    <a
                        href={publicEventUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="transition hover:text-ink-muted"
                    >
                        {t('Powered by :brand', { brand: siteName })}
                    </a>
                </footer>
            )}
        </div>
    );
}
