import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, CreditCard, Plus, Sparkles, Trash2 } from 'lucide-react';
import { useState, type FormEvent } from 'react';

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
                    className="inline-flex items-center gap-1.5 text-sm text-zinc-400 transition-colors hover:text-white"
                >
                    <ArrowLeft className="h-4 w-4" />
                    <span>Back to Organizer Dashboard</span>
                </Link>

                <div className="mt-4">
                    <h1 className="text-2xl font-semibold text-white">Launch a New Event</h1>
                    <p className="mt-1 text-sm text-zinc-400">
                        Choose a free instant-RSVP event or paid tickets with your own payment method.
                    </p>
                </div>

                <form
                    onSubmit={handleSubmit}
                    className="mt-6 space-y-6 rounded-2xl border border-zinc-800 bg-zinc-900/60 p-6"
                >
                    <div>
                        <span className="mb-2 block text-xs font-semibold uppercase tracking-wider text-zinc-400">
                            Event Pricing Mode
                        </span>
                        <div className="grid grid-cols-2 gap-3">
                            <button
                                type="button"
                                onClick={() => setData('is_free', true)}
                                className={`flex flex-col items-start rounded-2xl border p-4 text-left transition-all ${
                                    data.is_free
                                        ? 'border-emerald-500 bg-emerald-500/10 ring-1 ring-emerald-500/40'
                                        : 'border-zinc-800 bg-zinc-950/60 hover:border-zinc-700'
                                }`}
                            >
                                <Sparkles className="h-5 w-5 text-emerald-400" />
                                <span className="mt-2 text-sm font-semibold text-white">Free / RSVP Event</span>
                                <span className="mt-0.5 text-xs text-zinc-400">
                                    No payment setup. Instant signed QR passes.
                                </span>
                            </button>

                            <button
                                type="button"
                                onClick={() => setData('is_free', false)}
                                className={`flex flex-col items-start rounded-2xl border p-4 text-left transition-all ${
                                    !data.is_free
                                        ? 'border-emerald-500 bg-emerald-500/10 ring-1 ring-emerald-500/40'
                                        : 'border-zinc-800 bg-zinc-950/60 hover:border-zinc-700'
                                }`}
                            >
                                <CreditCard className="h-5 w-5 text-emerald-400" />
                                <span className="mt-2 text-sm font-semibold text-white">Paid Tickets</span>
                                <span className="mt-0.5 text-xs text-zinc-400">
                                    Manual DuitNow/Bank QR or BYO webhook gateway.
                                </span>
                            </button>
                        </div>
                    </div>

                    <div className="space-y-4 border-t border-zinc-800 pt-5">
                        <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-400">Event Details</h2>

                        <Field label="Event Title" error={errors.title}>
                            <input
                                type="text"
                                required
                                value={data.title}
                                onChange={(e) => setData('title', e.target.value)}
                                placeholder="e.g. Saturday Pickleball Social or Tech Meetup #5"
                                className={inputClass}
                            />
                        </Field>

                        <Field label="Description" error={errors.description}>
                            <textarea
                                required
                                rows={3}
                                value={data.description}
                                onChange={(e) => setData('description', e.target.value)}
                                placeholder="What's included, dress code, parking info..."
                                className={inputClass}
                            />
                        </Field>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <Field label="Venue" error={errors.venue}>
                                <input
                                    type="text"
                                    required
                                    value={data.venue}
                                    onChange={(e) => setData('venue', e.target.value)}
                                    placeholder="e.g. PJ Arena Hall B"
                                    className={inputClass}
                                />
                            </Field>

                            <Field label="City" error={errors.city}>
                                <input
                                    type="text"
                                    required
                                    value={data.city}
                                    onChange={(e) => setData('city', e.target.value)}
                                    placeholder="Kuala Lumpur"
                                    className={inputClass}
                                />
                            </Field>
                        </div>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <Field label="Organizer / Club Name" error={errors.organizer_name}>
                                <input
                                    type="text"
                                    required
                                    value={data.organizer_name}
                                    onChange={(e) => setData('organizer_name', e.target.value)}
                                    className={inputClass}
                                />
                            </Field>

                            <Field label="Starts In (Days from today)" error={errors.starts_in_days}>
                                <input
                                    type="number"
                                    min={1}
                                    max={365}
                                    required
                                    value={data.starts_in_days}
                                    onChange={(e) => setData('starts_in_days', e.target.value)}
                                    className={inputClass}
                                />
                            </Field>
                        </div>
                    </div>

                    {!data.is_free && (
                        <div className="space-y-4 border-t border-zinc-800 pt-5">
                            <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-400">
                                Payment Setup
                            </h2>

                            <div className="grid gap-4 sm:grid-cols-3">
                                <Field label="Currency" error={errors.currency}>
                                    <select
                                        value={data.currency}
                                        onChange={(e) => setData('currency', e.target.value)}
                                        className={inputClass}
                                    >
                                        <option value="MYR">MYR (RM)</option>
                                        <option value="USD">USD ($)</option>
                                        <option value="SGD">SGD (S$)</option>
                                        <option value="EUR">EUR (€)</option>
                                        <option value="GBP">GBP (£)</option>
                                        <option value="IDR">IDR (Rp)</option>
                                    </select>
                                </Field>

                                <Field label="Payment Rail" error={errors.payment_provider}>
                                    <select
                                        value={data.payment_provider}
                                        onChange={(e) => setData('payment_provider', e.target.value)}
                                        className={inputClass}
                                    >
                                        <option value="manual_qr">Manual QR / Bank Transfer</option>
                                        <option value="toyyibpay">ToyyibPay (FPX)</option>
                                        <option value="billplz">Billplz (FPX)</option>
                                        <option value="stripe">Stripe</option>
                                        <option value="sandbox">Sandbox Demo</option>
                                    </select>
                                </Field>

                                <Field label="Reference / ID (Optional)" error={errors.payment_reference}>
                                    <input
                                        type="text"
                                        value={data.payment_reference}
                                        onChange={(e) => setData('payment_reference', e.target.value)}
                                        placeholder="e.g. DUITNOW-01"
                                        className={inputClass}
                                    />
                                </Field>
                            </div>

                            <Field
                                label="Transfer / Payment Instructions shown to buyers"
                                error={errors.payment_instructions}
                            >
                                <textarea
                                    rows={2}
                                    value={data.payment_instructions}
                                    onChange={(e) => setData('payment_instructions', e.target.value)}
                                    placeholder="e.g. Transfer via DuitNow QR and put your TK-XXXXXX code in reference. Organizer approves in 1 tap."
                                    className={inputClass}
                                />
                            </Field>
                        </div>
                    )}

                    <div className="space-y-4 border-t border-zinc-800 pt-5">
                        <div className="flex items-center justify-between">
                            <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-400">
                                Ticket Tiers
                            </h2>
                            {!showSecondTier && (
                                <button
                                    type="button"
                                    onClick={() => setShowSecondTier(true)}
                                    className="inline-flex items-center gap-1 rounded-lg border border-zinc-700 px-2.5 py-1 text-xs font-medium text-zinc-300 hover:border-zinc-600 hover:text-white"
                                >
                                    <Plus className="h-3.5 w-3.5" />
                                    Add 2nd Tier
                                </button>
                            )}
                        </div>

                        <div className="space-y-3 rounded-xl border border-zinc-800 bg-zinc-950/60 p-4">
                            <div className={`grid gap-3 ${data.is_free ? 'sm:grid-cols-2' : 'sm:grid-cols-3'}`}>
                                <Field label="Tier Name" error={errors.tier_name}>
                                    <input
                                        type="text"
                                        required
                                        value={data.tier_name}
                                        onChange={(e) => setData('tier_name', e.target.value)}
                                        className={inputClass}
                                    />
                                </Field>
                                {!data.is_free && (
                                    <Field label={`Price (${data.currency})`} error={errors.tier_price_sen}>
                                        <input
                                            type="number"
                                            min={0}
                                            step="0.50"
                                            required
                                            value={data.tier_price_major}
                                            onChange={(e) => setData('tier_price_major', e.target.value)}
                                            className={inputClass}
                                        />
                                    </Field>
                                )}
                                <Field label="Capacity" error={errors.tier_capacity}>
                                    <input
                                        type="number"
                                        min={1}
                                        max={100000}
                                        required
                                        value={data.tier_capacity}
                                        onChange={(e) => setData('tier_capacity', e.target.value)}
                                        className={inputClass}
                                    />
                                </Field>
                            </div>
                            <Field label="Tier Perks (Optional)" error={errors.tier_description}>
                                <input
                                    type="text"
                                    value={data.tier_description}
                                    onChange={(e) => setData('tier_description', e.target.value)}
                                    className={inputClass}
                                />
                            </Field>
                        </div>

                        {showSecondTier && (
                            <div className="space-y-3 rounded-xl border border-zinc-800 bg-zinc-950/60 p-4">
                                <div className="flex items-center justify-between">
                                    <span className="text-xs font-medium text-zinc-400">Second Tier</span>
                                    <button
                                        type="button"
                                        onClick={() => setShowSecondTier(false)}
                                        className="inline-flex items-center gap-1 text-xs text-rose-400 hover:text-rose-300"
                                    >
                                        <Trash2 className="h-3.5 w-3.5" />
                                        Remove
                                    </button>
                                </div>
                                <div className={`grid gap-3 ${data.is_free ? 'sm:grid-cols-2' : 'sm:grid-cols-3'}`}>
                                    <Field label="Tier Name" error={errors.second_tier_name}>
                                        <input
                                            type="text"
                                            required
                                            value={data.second_tier_name}
                                            onChange={(e) => setData('second_tier_name', e.target.value)}
                                            className={inputClass}
                                        />
                                    </Field>
                                    {!data.is_free && (
                                        <Field label={`Price (${data.currency})`} error={errors.second_tier_price_sen}>
                                            <input
                                                type="number"
                                                min={0}
                                                step="0.50"
                                                required
                                                value={data.second_tier_price_major}
                                                onChange={(e) => setData('second_tier_price_major', e.target.value)}
                                                className={inputClass}
                                            />
                                        </Field>
                                    )}
                                    <Field label="Capacity" error={errors.second_tier_capacity}>
                                        <input
                                            type="number"
                                            min={1}
                                            max={100000}
                                            required
                                            value={data.second_tier_capacity}
                                            onChange={(e) => setData('second_tier_capacity', e.target.value)}
                                            className={inputClass}
                                        />
                                    </Field>
                                </div>
                            </div>
                        )}
                    </div>

                    <div className="flex items-center justify-end gap-3 border-t border-zinc-800 pt-5">
                        <Link href="/dashboard" className="rounded-xl px-4 py-2 text-sm text-zinc-400 hover:text-white">
                            Cancel
                        </Link>
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-xl bg-emerald-500 px-5 py-2.5 text-sm font-semibold text-zinc-950 transition-colors hover:bg-emerald-400 disabled:opacity-50"
                        >
                            {processing ? 'Publishing...' : 'Publish Event'}
                        </button>
                    </div>
                </form>
            </div>
        </AppLayout>
    );
}

const inputClass =
    'w-full rounded-xl border border-zinc-700/80 bg-zinc-950 px-3.5 py-2 text-sm text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none focus:ring-1 focus:ring-emerald-500';

function Field({ label, error, children }: { label: string; error?: string; children: React.ReactNode }) {
    return (
        <label className="block">
            <span className="mb-1.5 block text-xs font-medium text-zinc-300">{label}</span>
            {children}
            {error && <span className="mt-1 block text-xs text-rose-400">{error}</span>}
        </label>
    );
}
