import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, CreditCard, Plus, Sparkles, Trash2 } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { Button, ButtonLink, Card, cn, Field, Input, SectionLabel, Select, Textarea } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

interface Props {
    defaults: {
        organizerName: string;
        currency: string;
        paymentProvider: string;
        paymentInstructions: string | null;
    };
}

export default function Create({ defaults }: Props) {
    const { props } = usePage<SharedPageProps>();
    const [showSecondTier, setShowSecondTier] = useState(false);

    const { data, setData, post, processing, errors, transform } = useForm({
        title: '',
        description: '',
        venue: '',
        city: 'Kuala Lumpur',
        organizer_name: defaults.organizerName || '',
        starts_in_days: '14',
        currency: defaults.currency || props.site?.defaultCurrency || 'MYR',
        is_free: defaults.paymentProvider === 'free',
        payment_provider: defaults.paymentProvider === 'free' ? 'manual_qr' : defaults.paymentProvider || 'manual_qr',
        payment_reference: '',
        payment_instructions: defaults.paymentInstructions ?? '',
        tier_name: 'General Admission',
        tier_description: 'Standard entry with signed QR pass',
        tier_price_major: '35',
        tier_price_sen: 3500,
        tier_capacity: '50',
        second_tier_name: 'VIP Pass',
        second_tier_price_major: '80',
        second_tier_price_sen: 8000,
        second_tier_capacity: '20',
    });

    function handleSubmit(event: FormEvent) {
        event.preventDefault();

        transform((values) => {
            const tierPriceSen = values.is_free
                ? 0
                : Math.max(0, Math.round((Number.parseFloat(values.tier_price_major) || 0) * 100));
            const secondTierPriceSen = values.is_free
                ? 0
                : Math.max(0, Math.round((Number.parseFloat(values.second_tier_price_major) || 0) * 100));

            return {
                title: values.title,
                description: values.description,
                venue: values.venue,
                city: values.city,
                organizer_name: values.organizer_name,
                starts_in_days: Number.parseInt(values.starts_in_days, 10) || 14,
                currency: values.currency.toUpperCase(),
                is_free: values.is_free,
                payment_provider: values.is_free ? 'free' : values.payment_provider,
                payment_reference: values.is_free ? null : values.payment_reference || null,
                payment_instructions: values.is_free ? null : values.payment_instructions || null,
                tier_name: values.tier_name,
                tier_description: values.tier_description || null,
                tier_price_sen: tierPriceSen,
                tier_capacity: Number.parseInt(values.tier_capacity, 10) || 50,
                second_tier_name: showSecondTier ? values.second_tier_name : null,
                second_tier_price_sen: showSecondTier ? secondTierPriceSen : null,
                second_tier_capacity: showSecondTier ? Number.parseInt(values.second_tier_capacity, 10) || 20 : null,
            };
        });

        post('/events');
    }

    return (
        <AppLayout>
            <Head title={`Host an Event — ${props.site?.name ?? 'TicketRS'}`} />

            <div className="mx-auto max-w-2xl">
                <Link
                    href="/dashboard"
                    className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                >
                    <ArrowLeft className="h-4 w-4" />
                    <span>Back to Organizer Dashboard</span>
                </Link>

                <div className="mt-4">
                    <h1 className="text-2xl font-semibold tracking-tight text-ink">Launch a New Event</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        Choose a free instant-RSVP event or paid tickets with your own payment method.
                    </p>
                </div>

                <Card padding="md" className="mt-6">
                    <form onSubmit={handleSubmit} className="space-y-6">
                        <div>
                            <SectionLabel className="mb-2.5">Event Pricing Mode</SectionLabel>
                            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                                <button
                                    type="button"
                                    onClick={() => setData('is_free', true)}
                                    className={cn(
                                        'flex cursor-pointer flex-col items-start rounded-2xl border p-4 text-left transition-all',
                                        'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas',
                                        data.is_free
                                            ? 'border-brand bg-brand/10 ring-1 ring-brand/40'
                                            : 'border-line bg-surface-inset hover:border-line-strong',
                                    )}
                                >
                                    <Sparkles className="h-5 w-5 text-brand-text" />
                                    <span className="mt-2 text-sm font-semibold text-ink">Free / RSVP Event</span>
                                    <span className="mt-0.5 text-xs text-ink-muted">
                                        No payment setup. Instant signed QR passes.
                                    </span>
                                </button>

                                <button
                                    type="button"
                                    onClick={() => setData('is_free', false)}
                                    className={cn(
                                        'flex cursor-pointer flex-col items-start rounded-2xl border p-4 text-left transition-all',
                                        'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas',
                                        !data.is_free
                                            ? 'border-brand bg-brand/10 ring-1 ring-brand/40'
                                            : 'border-line bg-surface-inset hover:border-line-strong',
                                    )}
                                >
                                    <CreditCard className="h-5 w-5 text-brand-text" />
                                    <span className="mt-2 text-sm font-semibold text-ink">Paid Tickets</span>
                                    <span className="mt-0.5 text-xs text-ink-muted">
                                        Manual DuitNow/Bank QR or BYO webhook gateway.
                                    </span>
                                </button>
                            </div>
                        </div>

                        <div className="space-y-4 border-t border-line pt-5">
                            <SectionLabel>Event Details</SectionLabel>

                            <Field label="Event Title" error={errors.title}>
                                <Input
                                    type="text"
                                    required
                                    value={data.title}
                                    invalid={Boolean(errors.title)}
                                    onChange={(e) => setData('title', e.target.value)}
                                    placeholder="e.g. Saturday Pickleball Social or Tech Meetup #5"
                                />
                            </Field>

                            <Field label="Description" error={errors.description}>
                                <Textarea
                                    required
                                    rows={3}
                                    value={data.description}
                                    invalid={Boolean(errors.description)}
                                    onChange={(e) => setData('description', e.target.value)}
                                    placeholder="What's included, dress code, parking info..."
                                />
                            </Field>

                            <div className="grid gap-4 sm:grid-cols-2">
                                <Field label="Venue" error={errors.venue}>
                                    <Input
                                        type="text"
                                        required
                                        value={data.venue}
                                        invalid={Boolean(errors.venue)}
                                        onChange={(e) => setData('venue', e.target.value)}
                                        placeholder="e.g. PJ Arena Hall B"
                                    />
                                </Field>

                                <Field label="City" error={errors.city}>
                                    <Input
                                        type="text"
                                        required
                                        value={data.city}
                                        invalid={Boolean(errors.city)}
                                        onChange={(e) => setData('city', e.target.value)}
                                        placeholder="Kuala Lumpur"
                                    />
                                </Field>
                            </div>

                            <div className="grid gap-4 sm:grid-cols-2">
                                <Field label="Organizer / Club Name" error={errors.organizer_name}>
                                    <Input
                                        type="text"
                                        required
                                        value={data.organizer_name}
                                        invalid={Boolean(errors.organizer_name)}
                                        onChange={(e) => setData('organizer_name', e.target.value)}
                                    />
                                </Field>

                                <Field label="Starts In (Days from today)" error={errors.starts_in_days}>
                                    <Input
                                        type="number"
                                        mono
                                        min={1}
                                        max={365}
                                        required
                                        value={data.starts_in_days}
                                        invalid={Boolean(errors.starts_in_days)}
                                        onChange={(e) => setData('starts_in_days', e.target.value)}
                                    />
                                </Field>
                            </div>
                        </div>

                        {!data.is_free && (
                            <div className="space-y-4 border-t border-line pt-5">
                                <SectionLabel>Payment Setup</SectionLabel>

                                <div className="grid gap-4 sm:grid-cols-3">
                                    <Field label="Currency" error={errors.currency}>
                                        <Select
                                            value={data.currency}
                                            invalid={Boolean(errors.currency)}
                                            onChange={(e) => setData('currency', e.target.value)}
                                        >
                                            <option value="MYR">MYR (RM)</option>
                                            <option value="USD">USD ($)</option>
                                            <option value="SGD">SGD (S$)</option>
                                            <option value="EUR">EUR (€)</option>
                                            <option value="GBP">GBP (£)</option>
                                            <option value="IDR">IDR (Rp)</option>
                                        </Select>
                                    </Field>

                                    <Field label="Payment Rail" error={errors.payment_provider}>
                                        <Select
                                            value={data.payment_provider}
                                            invalid={Boolean(errors.payment_provider)}
                                            onChange={(e) => setData('payment_provider', e.target.value)}
                                        >
                                            <option value="manual_qr">Manual QR / Bank Transfer</option>
                                            <option value="toyyibpay">ToyyibPay (FPX)</option>
                                            <option value="billplz">Billplz (FPX)</option>
                                            <option value="stripe">Stripe</option>
                                            <option value="sandbox">Sandbox Demo</option>
                                        </Select>
                                    </Field>

                                    <Field label="Reference / ID (Optional)" error={errors.payment_reference}>
                                        <Input
                                            type="text"
                                            mono
                                            value={data.payment_reference}
                                            invalid={Boolean(errors.payment_reference)}
                                            onChange={(e) => setData('payment_reference', e.target.value)}
                                            placeholder="e.g. DUITNOW-01"
                                        />
                                    </Field>
                                </div>

                                <Field
                                    label="Transfer / Payment Instructions shown to buyers"
                                    error={errors.payment_instructions}
                                >
                                    <Textarea
                                        rows={2}
                                        value={data.payment_instructions}
                                        invalid={Boolean(errors.payment_instructions)}
                                        onChange={(e) => setData('payment_instructions', e.target.value)}
                                        placeholder="e.g. Transfer via DuitNow QR and put your TK-XXXXXX code in reference. Organizer approves in 1 tap."
                                    />
                                </Field>
                            </div>
                        )}

                        <div className="space-y-4 border-t border-line pt-5">
                            <div className="flex items-center justify-between">
                                <SectionLabel>Ticket Tiers</SectionLabel>
                                {!showSecondTier && (
                                    <Button variant="subtle" size="xs" onClick={() => setShowSecondTier(true)}>
                                        <Plus className="h-3.5 w-3.5" />
                                        <span>Add 2nd Tier</span>
                                    </Button>
                                )}
                            </div>

                            <Card variant="inset" padding="sm" className="space-y-3">
                                <div className={cn('grid gap-3', data.is_free ? 'sm:grid-cols-2' : 'sm:grid-cols-3')}>
                                    <Field label="Tier Name" error={errors.tier_name}>
                                        <Input
                                            type="text"
                                            required
                                            value={data.tier_name}
                                            invalid={Boolean(errors.tier_name)}
                                            onChange={(e) => setData('tier_name', e.target.value)}
                                        />
                                    </Field>
                                    {!data.is_free && (
                                        <Field label={`Price (${data.currency})`} error={errors.tier_price_sen}>
                                            <Input
                                                type="number"
                                                mono
                                                min={0}
                                                step="0.50"
                                                required
                                                value={data.tier_price_major}
                                                invalid={Boolean(errors.tier_price_sen)}
                                                onChange={(e) => setData('tier_price_major', e.target.value)}
                                            />
                                        </Field>
                                    )}
                                    <Field label="Capacity" error={errors.tier_capacity}>
                                        <Input
                                            type="number"
                                            mono
                                            min={1}
                                            max={100000}
                                            required
                                            value={data.tier_capacity}
                                            invalid={Boolean(errors.tier_capacity)}
                                            onChange={(e) => setData('tier_capacity', e.target.value)}
                                        />
                                    </Field>
                                </div>
                                <Field label="Tier Perks (Optional)" error={errors.tier_description}>
                                    <Input
                                        type="text"
                                        value={data.tier_description}
                                        invalid={Boolean(errors.tier_description)}
                                        onChange={(e) => setData('tier_description', e.target.value)}
                                    />
                                </Field>
                            </Card>

                            {showSecondTier && (
                                <Card variant="inset" padding="sm" className="space-y-3">
                                    <div className="flex items-center justify-between">
                                        <span className="text-xs font-medium text-ink-muted">Second Tier</span>
                                        <Button
                                            variant="danger-ghost"
                                            size="xs"
                                            onClick={() => setShowSecondTier(false)}
                                        >
                                            <Trash2 className="h-3.5 w-3.5" />
                                            <span>Remove</span>
                                        </Button>
                                    </div>
                                    <div
                                        className={cn('grid gap-3', data.is_free ? 'sm:grid-cols-2' : 'sm:grid-cols-3')}
                                    >
                                        <Field label="Tier Name" error={errors.second_tier_name}>
                                            <Input
                                                type="text"
                                                required
                                                value={data.second_tier_name}
                                                invalid={Boolean(errors.second_tier_name)}
                                                onChange={(e) => setData('second_tier_name', e.target.value)}
                                            />
                                        </Field>
                                        {!data.is_free && (
                                            <Field
                                                label={`Price (${data.currency})`}
                                                error={errors.second_tier_price_sen}
                                            >
                                                <Input
                                                    type="number"
                                                    mono
                                                    min={0}
                                                    step="0.50"
                                                    required
                                                    value={data.second_tier_price_major}
                                                    invalid={Boolean(errors.second_tier_price_sen)}
                                                    onChange={(e) => setData('second_tier_price_major', e.target.value)}
                                                />
                                            </Field>
                                        )}
                                        <Field label="Capacity" error={errors.second_tier_capacity}>
                                            <Input
                                                type="number"
                                                mono
                                                min={1}
                                                max={100000}
                                                required
                                                value={data.second_tier_capacity}
                                                invalid={Boolean(errors.second_tier_capacity)}
                                                onChange={(e) => setData('second_tier_capacity', e.target.value)}
                                            />
                                        </Field>
                                    </div>
                                </Card>
                            )}
                        </div>

                        <div className="flex items-center justify-end gap-3 border-t border-line pt-5">
                            <ButtonLink href="/dashboard" variant="ghost" size="md">
                                Cancel
                            </ButtonLink>
                            <Button type="submit" disabled={processing} size="md">
                                {processing ? 'Publishing...' : 'Publish Event'}
                            </Button>
                        </div>
                    </form>
                </Card>
            </div>
        </AppLayout>
    );
}
