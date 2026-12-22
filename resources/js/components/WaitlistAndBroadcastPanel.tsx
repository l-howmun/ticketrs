import { router, useForm } from '@inertiajs/react';
import { Bell, Mail, Megaphone, Send, Users } from 'lucide-react';
import { useId, useState, type FormEvent } from 'react';

import { formatEventDate, type EventBroadcast, type EventRecord, type WaitlistEntry } from '../types/ticketing';
import { Badge, Banner, Button, Card, Field, Input, SectionLabel, Textarea } from './ui';

interface WaitlistAndBroadcastPanelProps {
    event: EventRecord;
    totalRemaining: number;
    waitlistEntries: WaitlistEntry[];
    waitlistCount: number;
    unnotifiedWaitlistCount: number;
    paidRecipientCount: number;
    broadcasts: EventBroadcast[];
    locale: string;
}

export default function WaitlistAndBroadcastPanel({
    event,
    totalRemaining,
    waitlistEntries,
    waitlistCount,
    unnotifiedWaitlistCount,
    paidRecipientCount,
    broadcasts,
    locale,
}: WaitlistAndBroadcastPanelProps) {
    const [notifying, setNotifying] = useState(false);
    const [confirmingSend, setConfirmingSend] = useState(false);
    const waitlistHeadingId = useId();

    const { data, setData, post, processing, errors, reset } = useForm({
        subject: '',
        body: '',
    });

    const canNotify = event.published && totalRemaining > 0 && unnotifiedWaitlistCount > 0;
    const notifyDisabledReason = !event.published
        ? 'Publish this event before notifying waitlisted guests.'
        : unnotifiedWaitlistCount === 0
          ? 'No unnotified guests on the waitlist right now.'
          : totalRemaining <= 0
            ? 'Increase tier capacity or void an order so at least 1 seat is available.'
            : null;

    function handleNotifyWaitlist() {
        setNotifying(true);
        router.post(
            `/dashboard/events/${event.slug}/waitlist/notify`,
            {},
            {
                preserveScroll: true,
                onFinish: () => setNotifying(false),
            },
        );
    }

    function handleBroadcastSubmit(e: FormEvent) {
        e.preventDefault();
        if (!confirmingSend) {
            setConfirmingSend(true);
            return;
        }

        post(`/dashboard/events/${event.slug}/broadcasts`, {
            preserveScroll: true,
            onSuccess: () => {
                reset('subject', 'body');
                setConfirmingSend(false);
            },
            onError: () => {
                setConfirmingSend(false);
            },
        });
    }

    return (
        <div className="mt-6 grid gap-6 lg:grid-cols-2">
            <Card padding="md" className="p-5">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div>
                        <div className="flex flex-wrap items-center gap-2">
                            <Users aria-hidden="true" className="h-4 w-4 text-brand-text" />
                            <SectionLabel id={waitlistHeadingId}>Waitlist</SectionLabel>
                            <Badge tone="neutral" mono>
                                {waitlistCount} total
                            </Badge>
                            {unnotifiedWaitlistCount > 0 && (
                                <Badge tone="warning" mono>
                                    {unnotifiedWaitlistCount} waiting
                                </Badge>
                            )}
                        </div>
                        <p className="mt-1 text-xs text-ink-muted">
                            Guests who opted in while tickets were sold out. Reopening seats notifies them
                            automatically.
                        </p>
                    </div>

                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        disabled={!canNotify || notifying}
                        onClick={handleNotifyWaitlist}
                    >
                        <Bell className="h-3.5 w-3.5" />
                        <span>{notifying ? 'Queueing...' : 'Notify Waitlist'}</span>
                    </Button>
                </div>

                {notifyDisabledReason && waitlistCount > 0 && (
                    <p className="mt-3 text-xs text-ink-subtle">{notifyDisabledReason}</p>
                )}

                {waitlistEntries.length === 0 ? (
                    <p className="py-10 text-center text-xs text-ink-subtle">
                        No waitlist signups yet. Guests see the waitlist form automatically when all tiers sell out.
                    </p>
                ) : (
                    <div
                        tabIndex={0}
                        role="region"
                        aria-labelledby={waitlistHeadingId}
                        className="mt-4 overflow-x-auto focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                    >
                        <table className="w-full text-left text-xs">
                            <caption className="sr-only">Waitlisted guests for {event.title}</caption>
                            <thead className="border-b border-line text-[11px] uppercase tracking-wider text-ink-subtle">
                                <tr>
                                    <th scope="col" className="py-2 pr-3 font-medium">
                                        Guest
                                    </th>
                                    <th scope="col" className="py-2 pr-3 font-medium">
                                        Tier
                                    </th>
                                    <th scope="col" className="py-2 pr-3 font-medium">
                                        Status
                                    </th>
                                    <th scope="col" className="py-2 text-right font-medium">
                                        Joined
                                    </th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-line/70">
                                {waitlistEntries.map((entry) => (
                                    <tr key={entry.id}>
                                        <th scope="row" className="py-2.5 pr-3 text-left font-normal">
                                            <div className="font-medium text-ink">{entry.name}</div>
                                            <div className="font-mono text-[11px] text-ink-subtle">{entry.email}</div>
                                        </th>
                                        <td className="py-2.5 pr-3 text-ink-muted">{entry.tier_name ?? 'Any tier'}</td>
                                        <td className="py-2.5 pr-3">
                                            {entry.notified_at ? (
                                                <Badge tone="success">Notified</Badge>
                                            ) : (
                                                <Badge tone="warning">Waiting</Badge>
                                            )}
                                        </td>
                                        <td className="whitespace-nowrap py-2.5 text-right font-mono text-[11px] text-ink-subtle tabular-nums">
                                            {formatEventDate(entry.created_at, locale, event.timezone)}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                        {waitlistCount > waitlistEntries.length && (
                            <p className="mt-2 text-right text-[11px] text-ink-subtle">
                                Showing the {waitlistEntries.length} most recent entries of {waitlistCount}.
                            </p>
                        )}
                    </div>
                )}
            </Card>

            <Card padding="md" className="p-5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                        <Megaphone className="h-4 w-4 text-brand-text" />
                        <SectionLabel>Message Paid Attendees</SectionLabel>
                    </div>
                    <Badge tone={paidRecipientCount > 0 ? 'brand' : 'neutral'} mono>
                        {paidRecipientCount} recipient{paidRecipientCount === 1 ? '' : 's'}
                    </Badge>
                </div>
                <p className="mt-1 text-xs text-ink-muted">
                    Send schedule changes, parking notes, or door updates via queued email to unique paid buyers only.
                </p>

                <form onSubmit={handleBroadcastSubmit} className="mt-4 space-y-3">
                    <Field label="Subject" error={errors.subject}>
                        <Input
                            controlSize="sm"
                            type="text"
                            required
                            maxLength={160}
                            value={data.subject}
                            disabled={paidRecipientCount === 0 || processing}
                            invalid={Boolean(errors.subject)}
                            onChange={(e) => {
                                setData('subject', e.target.value);
                                setConfirmingSend(false);
                            }}
                            placeholder="e.g. Doors open 30 minutes early"
                        />
                    </Field>

                    <Field label="Message Body" error={errors.body} hint={`${data.body.length}/4000 characters`}>
                        <Textarea
                            controlSize="sm"
                            rows={4}
                            required
                            maxLength={4000}
                            value={data.body}
                            disabled={paidRecipientCount === 0 || processing}
                            invalid={Boolean(errors.body)}
                            onChange={(e) => {
                                setData('body', e.target.value);
                                setConfirmingSend(false);
                            }}
                            placeholder="Share important updates with everyone who holds a paid ticket..."
                        />
                    </Field>

                    {confirmingSend ? (
                        <Banner tone="warning" className="flex flex-wrap items-center justify-between gap-3 p-3">
                            <span className="text-xs text-ink-secondary">
                                Queue this update to{' '}
                                <strong className="font-mono text-ink tabular-nums">{paidRecipientCount}</strong> paid
                                attendee{paidRecipientCount === 1 ? '' : 's'}?
                            </span>
                            <div className="flex items-center gap-2">
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="xs"
                                    disabled={processing}
                                    onClick={() => setConfirmingSend(false)}
                                >
                                    Cancel
                                </Button>
                                <Button type="submit" variant="primary" size="xs" disabled={processing}>
                                    <Send className="h-3 w-3" />
                                    <span>{processing ? 'Queueing...' : 'Confirm & Send'}</span>
                                </Button>
                            </div>
                        </Banner>
                    ) : (
                        <Button
                            type="submit"
                            variant="secondary"
                            size="sm"
                            fullWidth
                            disabled={
                                paidRecipientCount === 0 || processing || !data.subject.trim() || !data.body.trim()
                            }
                        >
                            <Mail className="h-3.5 w-3.5" />
                            <span>
                                {paidRecipientCount === 0
                                    ? 'No Paid Attendees Yet'
                                    : `Send Update to ${paidRecipientCount} Paid Attendee${paidRecipientCount === 1 ? '' : 's'}`}
                            </span>
                        </Button>
                    )}
                </form>

                <div className="mt-5 border-t border-line pt-4">
                    <SectionLabel>Past Broadcasts ({broadcasts.length})</SectionLabel>
                    {broadcasts.length === 0 ? (
                        <p className="mt-3 text-xs text-ink-subtle">No attendee updates sent yet.</p>
                    ) : (
                        <div className="mt-3 space-y-2.5">
                            {broadcasts.map((broadcast) => (
                                <Card key={broadcast.id} variant="inset" padding="none" className="p-3">
                                    <div className="flex flex-wrap items-start justify-between gap-2">
                                        <div className="min-w-0 flex-1">
                                            <div className="truncate text-xs font-semibold text-ink">
                                                {broadcast.subject}
                                            </div>
                                            <div className="mt-1 font-mono text-[11px] text-ink-subtle tabular-nums">
                                                {broadcast.recipient_count} recipient
                                                {broadcast.recipient_count === 1 ? '' : 's'} ·{' '}
                                                {broadcast.sent_at
                                                    ? formatEventDate(broadcast.sent_at, locale, event.timezone)
                                                    : 'Queued for delivery'}
                                            </div>
                                        </div>
                                        {broadcast.sent_at ? (
                                            <Badge tone="success">Sent</Badge>
                                        ) : (
                                            <Badge tone="warning">Queued</Badge>
                                        )}
                                    </div>
                                </Card>
                            ))}
                        </div>
                    )}
                </div>
            </Card>
        </div>
    );
}
