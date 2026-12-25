import { useForm } from '@inertiajs/react';
import { Gift } from 'lucide-react';
import type { FormEvent } from 'react';

import type { EventRecord, TicketTier } from '../types/ticketing';
import { Button, Card, Field, Input, SectionLabel, Select } from './ui';

interface CompTicketFormProps {
    event: EventRecord;
    tiers: TicketTier[];
    sharedRemaining?: number | null;
}

export default function CompTicketForm({ event, tiers, sharedRemaining = null }: CompTicketFormProps) {
    const getEffectiveRemaining = (tier: TicketTier) => {
        if (typeof tier.effective_remaining === 'number') {
            return tier.effective_remaining;
        }
        return sharedRemaining === null ? tier.remaining : Math.min(tier.remaining, Math.max(0, sharedRemaining));
    };

    const defaultTierId = tiers.find((t) => getEffectiveRemaining(t) > 0)?.id ?? tiers[0]?.id ?? '';

    const { data, setData, post, processing, errors, reset } = useForm({
        ticket_tier_id: defaultTierId ? String(defaultTierId) : '',
        attendee_name: '',
        attendee_email: '',
        quantity: '1',
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        post(`/dashboard/events/${event.slug}/comp-orders`, {
            preserveScroll: true,
            onSuccess: () => {
                reset('attendee_name', 'attendee_email', 'quantity');
            },
        });
    }

    const hasAvailableSeats = tiers.some((t) => getEffectiveRemaining(t) > 0);

    return (
        <Card padding="md" className="p-5">
            <div className="flex items-center gap-2">
                <Gift className="h-4 w-4 text-brand-text" />
                <SectionLabel>Issue Comp Tickets</SectionLabel>
            </div>
            <p className="mt-1 text-xs text-ink-muted">
                Mint complimentary signed QR passes for speakers, sponsors, or guests and email them automatically.
            </p>

            <form onSubmit={handleSubmit} className="mt-4 space-y-3">
                <Field label="Ticket Tier" error={errors.ticket_tier_id}>
                    <Select
                        controlSize="sm"
                        required
                        value={data.ticket_tier_id}
                        invalid={Boolean(errors.ticket_tier_id)}
                        disabled={!hasAvailableSeats}
                        onChange={(e) => setData('ticket_tier_id', e.target.value)}
                    >
                        {tiers.map((tier) => {
                            const left = getEffectiveRemaining(tier);
                            return (
                                <option key={tier.id} value={String(tier.id)} disabled={left === 0}>
                                    {tier.name} ({left} left)
                                </option>
                            );
                        })}
                    </Select>
                </Field>

                <Field label="Attendee Name" error={errors.attendee_name}>
                    <Input
                        controlSize="sm"
                        type="text"
                        required
                        maxLength={120}
                        value={data.attendee_name}
                        invalid={Boolean(errors.attendee_name)}
                        disabled={!hasAvailableSeats}
                        onChange={(e) => setData('attendee_name', e.target.value)}
                        placeholder="e.g. Aina Sofea"
                    />
                </Field>

                <Field label="Attendee Email" error={errors.attendee_email}>
                    <Input
                        controlSize="sm"
                        type="email"
                        required
                        maxLength={160}
                        value={data.attendee_email}
                        invalid={Boolean(errors.attendee_email)}
                        disabled={!hasAvailableSeats}
                        onChange={(e) => setData('attendee_email', e.target.value)}
                        placeholder="guest@example.my"
                    />
                </Field>

                <Field label="Quantity" error={errors.quantity}>
                    <Input
                        controlSize="sm"
                        type="number"
                        min={1}
                        max={20}
                        required
                        mono
                        value={data.quantity}
                        invalid={Boolean(errors.quantity)}
                        disabled={!hasAvailableSeats}
                        onChange={(e) => setData('quantity', e.target.value)}
                    />
                </Field>

                <Button
                    type="submit"
                    variant="secondary"
                    size="sm"
                    fullWidth
                    disabled={processing || !hasAvailableSeats}
                >
                    <Gift className="h-3.5 w-3.5" />
                    <span>
                        {!hasAvailableSeats ? 'No Seats Remaining' : processing ? 'Issuing...' : 'Issue Comp Pass'}
                    </span>
                </Button>
            </form>
        </Card>
    );
}
