import { BarChart3, Download } from 'lucide-react';

import { formatMoney, type EventAnalytics, type EventRecord } from '../types/ticketing';
import { ButtonAnchor, Card, SectionLabel } from './ui';

interface Props {
    event: EventRecord;
    analytics: EventAnalytics;
    ordersCsvUrl: string;
    checkInsCsvUrl: string;
    locale: string;
}

export default function EventAnalyticsPanel({ event, analytics, ordersCsvUrl, checkInsCsvUrl, locale }: Props) {
    const maxBucketCount = analytics.arrival_curve.reduce((max, bucket) => Math.max(max, bucket.count), 1);

    return (
        <Card padding="md" className="p-5 sm:p-6">
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                    <div className="flex items-center gap-2">
                        <BarChart3 aria-hidden="true" className="h-4 w-4 text-brand-text" />
                        <SectionLabel>Check-In & Revenue Analytics</SectionLabel>
                    </div>
                    <p className="mt-1 text-xs leading-relaxed text-ink-muted">
                        Order conversion, revenue breakdown, 15-minute door arrival curve ({event.timezone}), and
                        spreadsheet-safe CSV reports.
                    </p>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                    <ButtonAnchor href={ordersCsvUrl} variant="secondary" size="sm">
                        <Download className="h-3.5 w-3.5" />
                        <span>Orders & Revenue CSV</span>
                    </ButtonAnchor>
                    <ButtonAnchor href={checkInsCsvUrl} variant="secondary" size="sm">
                        <Download className="h-3.5 w-3.5" />
                        <span>Arrival Curve CSV</span>
                    </ButtonAnchor>
                </div>
            </div>

            <div className="mt-5 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                <MetricTile
                    label="Checkout Conversion"
                    value={`${analytics.conversion.conversion_rate_pct.toFixed(1)}%`}
                    hint={`${analytics.conversion.paid_orders} paid · ${analytics.conversion.expired_orders} expired · ${analytics.conversion.cancelled_orders} cancelled`}
                />
                <MetricTile
                    label="Check-In Rate"
                    value={`${analytics.conversion.check_in_rate_pct.toFixed(1)}%`}
                    hint={`${analytics.conversion.voided_orders} voided · ${analytics.conversion.comp_orders} comp`}
                />
                <MetricTile
                    label="Gross Tickets"
                    value={formatMoney(analytics.gross_ticket_sen, event.currency, locale)}
                    hint={`Discounts −${formatMoney(analytics.discount_sen, event.currency, locale)}`}
                />
                <MetricTile
                    label="Net Revenue"
                    value={formatMoney(analytics.net_revenue_sen, event.currency, locale)}
                    hint={`Includes add-ons ${formatMoney(analytics.addons_sen, event.currency, locale)}`}
                    accent
                />
            </div>

            <div className="mt-6 grid gap-6 lg:grid-cols-2">
                <div className="rounded-2xl border border-line bg-surface-inset p-4">
                    <div className="text-[11px] font-semibold uppercase tracking-wider text-ink-subtle">
                        15-Minute Door Arrival Curve
                    </div>
                    {analytics.arrival_curve.length === 0 ? (
                        <p className="mt-3 text-xs text-ink-muted">No checked-in passes yet.</p>
                    ) : (
                        <div className="mt-3 space-y-2">
                            {analytics.arrival_curve.map((bucket) => {
                                const widthPct = Math.max(4, Math.round((bucket.count / maxBucketCount) * 100));
                                return (
                                    <div
                                        key={bucket.bucket_start_utc}
                                        className="grid grid-cols-[5.5rem_1fr_auto] items-center gap-3 text-xs"
                                    >
                                        <span className="font-mono text-[11px] text-ink-muted tabular-nums">
                                            {bucket.label}
                                        </span>
                                        <div className="h-2.5 overflow-hidden rounded-full bg-surface">
                                            <div
                                                className="h-full rounded-full bg-brand"
                                                style={{ width: `${widthPct}%` }}
                                            />
                                        </div>
                                        <span className="font-mono text-[11px] text-ink-secondary tabular-nums">
                                            +{bucket.count} ({bucket.cumulative}, {bucket.cumulative_pct.toFixed(1)}%)
                                        </span>
                                    </div>
                                );
                            })}
                        </div>
                    )}
                </div>

                <div className="space-y-4">
                    <div className="overflow-x-auto rounded-2xl border border-line bg-surface-inset p-4">
                        <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-ink-subtle">
                            Revenue by Tier
                        </div>
                        {analytics.by_tier.length === 0 ? (
                            <p className="text-xs text-ink-muted">No ticket tiers configured.</p>
                        ) : (
                            <table className="w-full text-left text-xs">
                                <thead className="border-b border-line text-[11px] text-ink-subtle">
                                    <tr>
                                        <th className="py-1.5 font-medium">Tier</th>
                                        <th className="py-1.5 text-right font-medium">Sold</th>
                                        <th className="py-1.5 text-right font-medium">Checked In</th>
                                        <th className="py-1.5 text-right font-medium">Revenue</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-line/60 font-mono tabular-nums">
                                    {analytics.by_tier.map((tier) => (
                                        <tr key={tier.tier_id}>
                                            <td className="py-2 font-sans text-ink">{tier.tier_name}</td>
                                            <td className="py-2 text-right text-ink-secondary">
                                                {tier.sold}/{tier.capacity}
                                            </td>
                                            <td className="py-2 text-right text-ink-secondary">{tier.checked_in}</td>
                                            <td className="py-2 text-right font-medium text-brand-text">
                                                {formatMoney(tier.revenue_sen, event.currency, locale)}
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        )}
                    </div>

                    <div className="overflow-x-auto rounded-2xl border border-line bg-surface-inset p-4">
                        <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-ink-subtle">
                            Revenue by Payment Provider
                        </div>
                        {analytics.by_provider.length === 0 ? (
                            <p className="text-xs text-ink-muted">No paid orders yet.</p>
                        ) : (
                            <table className="w-full text-left text-xs">
                                <thead className="border-b border-line text-[11px] text-ink-subtle">
                                    <tr>
                                        <th className="py-1.5 font-medium">Provider</th>
                                        <th className="py-1.5 text-right font-medium">Orders</th>
                                        <th className="py-1.5 text-right font-medium">Revenue</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-line/60 font-mono tabular-nums">
                                    {analytics.by_provider.map((row) => (
                                        <tr key={row.provider}>
                                            <td className="py-2 text-ink">{row.provider}</td>
                                            <td className="py-2 text-right text-ink-secondary">{row.orders_count}</td>
                                            <td className="py-2 text-right font-medium text-brand-text">
                                                {formatMoney(row.revenue_sen, event.currency, locale)}
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        )}
                    </div>
                </div>
            </div>
        </Card>
    );
}

function MetricTile({
    label,
    value,
    hint,
    accent = false,
}: {
    label: string;
    value: string;
    hint: string;
    accent?: boolean;
}) {
    return (
        <div className="rounded-2xl border border-line bg-surface-inset p-3.5">
            <div className="text-[11px] font-medium uppercase tracking-wider text-ink-subtle">{label}</div>
            <div
                className={`mt-1 font-mono text-lg font-semibold tabular-nums ${accent ? 'text-brand-text' : 'text-ink'}`}
            >
                {value}
            </div>
            <div className="mt-0.5 text-[11px] text-ink-muted tabular-nums">{hint}</div>
        </div>
    );
}
