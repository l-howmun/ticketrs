import { Link, useForm } from '@inertiajs/react';
import { CalendarClock, Repeat } from 'lucide-react';
import type { FormEvent } from 'react';

import { formatEventDate, type EventRecord, type EventSeriesView, type SeriesCadence } from '../types/ticketing';
import { Badge, Banner, Button, Card, Field, Input, SectionLabel, Select } from './ui';

const CADENCE_LABELS: Record<SeriesCadence, string> = {
    weekly: 'Weekly',
    biweekly: 'Biweekly',
    monthly: 'Monthly',
};

interface Props {
    event: EventRecord;
    eventSeries: EventSeriesView | null;
    canPublishEvents: boolean;
    locale: string;
}

export default function EventSeriesPanel({ event, eventSeries, canPublishEvents, locale }: Props) {
    const form = useForm<{
        cadence: SeriesCadence;
        count: number;
        publish: boolean;
    }>({
        cadence: eventSeries?.cadence ?? 'weekly',
        count: 3,
        publish: false,
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        form.post(`/dashboard/events/${event.slug}/series`, {
            preserveScroll: true,
        });
    }

    return (
        <Card padding="md" className="p-5 sm:p-6">
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                    <div className="flex flex-wrap items-center gap-2">
                        <Repeat aria-hidden="true" className="h-4 w-4 text-brand-text" />
                        <SectionLabel>Recurring Event Series</SectionLabel>
                        {eventSeries && (
                            <Badge tone="brand" size="sm">
                                {CADENCE_LABELS[eventSeries.cadence]}
                            </Badge>
                        )}
                    </div>
                    <p className="mt-1 text-xs leading-relaxed text-ink-muted">
                        Clone this event into future dates with fresh ticket capacity, shifted tier sales windows, and
                        copied registration questions. Month-end dates clamp cleanly without drifting.
                    </p>
                </div>
                {eventSeries && (
                    <span className="font-mono text-xs text-ink-subtle tabular-nums">
                        {eventSeries.occurrences.length} total dates
                    </span>
                )}
            </div>

            {!canPublishEvents && (
                <Banner tone="warning" className="mt-4 text-xs">
                    Your organizer account is pending admin approval. New series occurrences will be generated as Drafts
                    until approved.
                </Banner>
            )}

            <form onSubmit={handleSubmit} className="mt-4 grid gap-4 sm:grid-cols-4 sm:items-end">
                <Field id="series-cadence" label="Cadence" error={form.errors.cadence}>
                    <Select
                        id="series-cadence"
                        name="cadence"
                        value={form.data.cadence}
                        onChange={(e) => form.setData('cadence', e.target.value as SeriesCadence)}
                    >
                        <option value="weekly">Weekly (+7 days)</option>
                        <option value="biweekly">Biweekly (+14 days)</option>
                        <option value="monthly">Monthly (+1 calendar month)</option>
                    </Select>
                </Field>

                <Field id="series-count" label="New Dates" hint="1 to 12 at a time" error={form.errors.count}>
                    <Input
                        id="series-count"
                        name="count"
                        type="number"
                        min={1}
                        max={12}
                        mono
                        value={form.data.count}
                        invalid={Boolean(form.errors.count)}
                        onChange={(e) => {
                            const parsed = Number.parseInt(e.target.value, 10);
                            form.setData('count', Number.isNaN(parsed) ? 1 : Math.min(12, Math.max(1, parsed)));
                        }}
                    />
                </Field>

                <div className="space-y-1.5">
                    <label className="flex cursor-pointer items-center gap-2 rounded-xl border border-line bg-surface-inset px-3 py-2.5 text-xs text-ink-secondary">
                        <input
                            type="checkbox"
                            name="publish"
                            checked={canPublishEvents && form.data.publish}
                            disabled={!canPublishEvents}
                            onChange={(e) => form.setData('publish', e.target.checked)}
                            className="h-4 w-4 rounded border-line-strong text-brand focus:ring-brand/40 disabled:opacity-50"
                        />
                        <span>Publish immediately</span>
                    </label>
                    {form.errors.publish && <p className="text-xs text-danger-soft">{form.errors.publish}</p>}
                </div>

                <div>
                    <Button type="submit" variant="secondary" fullWidth disabled={form.processing}>
                        <CalendarClock className="h-4 w-4" />
                        <span>
                            {form.processing
                                ? 'Generating...'
                                : eventSeries
                                  ? 'Add More Dates'
                                  : 'Generate Series Dates'}
                        </span>
                    </Button>
                </div>
            </form>

            {eventSeries && eventSeries.occurrences.length > 0 && (
                <div className="mt-5 border-t border-line pt-4">
                    <p className="mb-2 text-[11px] font-medium uppercase tracking-wider text-ink-subtle">
                        Series Occurrences
                    </p>
                    <div className="divide-y divide-line/80">
                        {eventSeries.occurrences.map((occ) => (
                            <div
                                key={occ.id}
                                className="flex flex-wrap items-center justify-between gap-2 py-2.5 text-xs"
                            >
                                <div className="flex min-w-0 items-center gap-2.5">
                                    <span className="shrink-0 font-mono text-[11px] font-semibold text-ink-subtle tabular-nums">
                                        #{occ.series_position ?? '—'}
                                    </span>
                                    <Link
                                        href={`/dashboard/events/${occ.slug}`}
                                        className="truncate font-medium text-ink transition-colors hover:text-brand-text"
                                    >
                                        {formatEventDate(occ.starts_at, locale, occ.timezone)}
                                    </Link>
                                    {occ.is_current && (
                                        <Badge tone="brand" size="sm">
                                            Current
                                        </Badge>
                                    )}
                                    <Badge tone={occ.published ? 'success' : 'warning'} size="sm">
                                        {occ.published ? 'Published' : 'Draft'}
                                    </Badge>
                                </div>
                                <Link
                                    href={`/dashboard/events/${occ.slug}`}
                                    className="font-mono text-[11px] text-ink-muted hover:text-ink"
                                >
                                    Open →
                                </Link>
                            </div>
                        ))}
                    </div>
                </div>
            )}
        </Card>
    );
}
