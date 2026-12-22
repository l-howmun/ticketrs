import { router, useForm } from '@inertiajs/react';
import { Pause, Pencil, Play, Plus, Tag, Trash2, X } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import {
    formatEventDate,
    formatMoney,
    isZeroDecimalCurrency,
    type EventRecord,
    type PromoCodeRecord,
    type PromoDiscountType,
    type TicketTier,
} from '../types/ticketing';
import { Badge, Button, Card, Field, Input, SectionLabel, Select } from './ui';

interface Props {
    event: EventRecord;
    tiers: TicketTier[];
    promoCodes: PromoCodeRecord[];
    locale: string;
}

interface PromoFormData {
    code: string;
    discount_type: PromoDiscountType;
    discount_value: string;
    ticket_tier_id: string;
    max_redemptions: string;
    expires_at: string;
    is_active: boolean;
}

function makeEmptyForm(): PromoFormData {
    return {
        code: '',
        discount_type: 'percentage',
        discount_value: '20',
        ticket_tier_id: '',
        max_redemptions: '',
        expires_at: '',
        is_active: true,
    };
}

function toLocalDatetimeInput(iso: string | null, timezone: string): string {
    if (!iso) {
        return '';
    }

    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) {
        return '';
    }

    try {
        const formatted = new Intl.DateTimeFormat('sv-SE', {
            timeZone: timezone,
            hourCycle: 'h23',
            year: 'numeric',
            month: '2-digit',
            day: '2-digit',
            hour: '2-digit',
            minute: '2-digit',
        }).format(parsed);
        return formatted.replace(' ', 'T');
    } catch {
        return iso.slice(0, 16);
    }
}

function formatDiscountLabel(promo: PromoCodeRecord, currency: string, locale: string): string {
    switch (promo.discount_type) {
        case 'comp':
            return '100% COMP';
        case 'percentage':
            return `${promo.discount_value}% OFF`;
        case 'fixed':
            return `${formatMoney(promo.discount_value, currency, locale)} OFF`;
    }
}

export default function PromoCodesPanel({ event, tiers, promoCodes, locale }: Props) {
    const [editingId, setEditingId] = useState<number | null>(null);
    const [confirmDeleteId, setConfirmDeleteId] = useState<number | null>(null);
    const [busyId, setBusyId] = useState<number | null>(null);

    const { data, setData, transform, post, put, processing, errors, clearErrors } =
        useForm<PromoFormData>(makeEmptyForm());
    const formErrors = errors as Record<string, string | undefined>;
    const isEditing = editingId !== null;

    const zeroDecimal = isZeroDecimalCurrency(event.currency);

    function startEdit(promo: PromoCodeRecord) {
        clearErrors();
        setConfirmDeleteId(null);
        setEditingId(promo.id);
        setData({
            code: promo.code,
            discount_type: promo.discount_type,
            discount_value:
                promo.discount_type === 'fixed'
                    ? zeroDecimal
                        ? String(promo.discount_value)
                        : (promo.discount_value / 100).toFixed(2).replace(/\.00$/, '')
                    : String(promo.discount_value),
            ticket_tier_id: promo.ticket_tier_id !== null ? String(promo.ticket_tier_id) : '',
            max_redemptions: promo.max_redemptions !== null ? String(promo.max_redemptions) : '',
            expires_at: toLocalDatetimeInput(promo.expires_at, event.timezone),
            is_active: promo.is_active,
        });
    }

    function resetForm() {
        clearErrors();
        setEditingId(null);
        setData(makeEmptyForm());
    }

    function handleSubmit(e: FormEvent) {
        e.preventDefault();

        transform((current) => {
            const rawValue = Number.parseFloat(current.discount_value);
            const discountValue =
                current.discount_type === 'comp'
                    ? 100
                    : current.discount_type === 'fixed'
                      ? Number.isNaN(rawValue)
                          ? 0
                          : Math.round(rawValue * (zeroDecimal ? 1 : 100))
                      : Number.isNaN(rawValue)
                        ? 0
                        : Math.trunc(rawValue);

            const parsedTier = Number.parseInt(current.ticket_tier_id, 10);
            const parsedMax = Number.parseInt(current.max_redemptions, 10);

            return {
                code: current.code.trim().toUpperCase(),
                discount_type: current.discount_type,
                discount_value: discountValue,
                ticket_tier_id: current.ticket_tier_id && !Number.isNaN(parsedTier) ? parsedTier : null,
                max_redemptions: current.max_redemptions && !Number.isNaN(parsedMax) ? parsedMax : null,
                expires_at: current.expires_at.trim() || null,
                is_active: current.is_active,
            };
        });

        if (isEditing && editingId !== null) {
            put(`/dashboard/events/${event.slug}/promo-codes/${editingId}`, {
                preserveScroll: true,
                onSuccess: () => resetForm(),
            });
            return;
        }

        post(`/dashboard/events/${event.slug}/promo-codes`, {
            preserveScroll: true,
            onSuccess: () => resetForm(),
        });
    }

    function toggleActive(promo: PromoCodeRecord) {
        setBusyId(promo.id);
        router.put(
            `/dashboard/events/${event.slug}/promo-codes/${promo.id}`,
            {
                code: promo.code,
                discount_type: promo.discount_type,
                discount_value: promo.discount_value,
                ticket_tier_id: promo.ticket_tier_id,
                max_redemptions: promo.max_redemptions,
                expires_at: promo.expires_at,
                is_active: !promo.is_active,
            },
            {
                preserveScroll: true,
                onFinish: () => setBusyId(null),
            },
        );
    }

    function deletePromo(promoId: number) {
        setBusyId(promoId);
        router.delete(`/dashboard/events/${event.slug}/promo-codes/${promoId}`, {
            preserveScroll: true,
            onFinish: () => {
                setBusyId(null);
                setConfirmDeleteId(null);
                if (editingId === promoId) {
                    resetForm();
                }
            },
        });
    }

    return (
        <Card padding="md" className="p-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                    <SectionLabel>Promo &amp; Early-Bird Codes</SectionLabel>
                    <p className="mt-1 text-xs text-ink-muted">
                        Offer percentage discounts, fixed amount rebates, or 100% complimentary access codes scoped by
                        tier, usage cap, or expiry date.
                    </p>
                </div>
                <Badge tone="neutral" mono>
                    {promoCodes.length}
                </Badge>
            </div>

            {promoCodes.length > 0 ? (
                <div className="mt-4 divide-y divide-line/80 rounded-xl border border-line bg-surface-inset">
                    {promoCodes.map((promo) => {
                        const isConfirming = confirmDeleteId === promo.id;
                        const isCurrentEdit = editingId === promo.id;
                        const isBusy = busyId === promo.id;

                        return (
                            <div key={promo.id} className="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
                                <div className="min-w-0 flex-1 space-y-1">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="inline-flex items-center gap-1 font-mono text-sm font-semibold text-ink">
                                            <Tag className="h-3.5 w-3.5 text-brand-text" />
                                            {promo.code}
                                        </span>
                                        <Badge tone={promo.discount_type === 'comp' ? 'info' : 'brand'} mono>
                                            {formatDiscountLabel(promo, event.currency, locale)}
                                        </Badge>
                                        {!promo.is_active ? (
                                            <Badge tone="neutral">Paused</Badge>
                                        ) : promo.is_expired ? (
                                            <Badge tone="danger">Expired</Badge>
                                        ) : promo.is_exhausted ? (
                                            <Badge tone="warning">Exhausted</Badge>
                                        ) : (
                                            <Badge tone="success">Active</Badge>
                                        )}
                                        {isCurrentEdit && <Badge tone="brand">Editing</Badge>}
                                    </div>

                                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ink-muted">
                                        <span className="font-mono tabular-nums">
                                            Used: {promo.redeemed_count} / {promo.max_redemptions ?? '∞'}
                                        </span>
                                        <span>Tier: {promo.tier_name ?? 'All tiers'}</span>
                                        <span>
                                            Expires:{' '}
                                            {promo.expires_at
                                                ? formatEventDate(promo.expires_at, locale, event.timezone)
                                                : 'Never'}
                                        </span>
                                    </div>
                                </div>

                                <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                                    <Button
                                        variant="subtle"
                                        size="xs"
                                        disabled={isBusy}
                                        onClick={() => toggleActive(promo)}
                                        aria-label={
                                            promo.is_active
                                                ? `Pause promo code ${promo.code}`
                                                : `Activate promo code ${promo.code}`
                                        }
                                    >
                                        {promo.is_active ? (
                                            <>
                                                <Pause className="h-3 w-3" />
                                                <span>Pause</span>
                                            </>
                                        ) : (
                                            <>
                                                <Play className="h-3 w-3" />
                                                <span>Activate</span>
                                            </>
                                        )}
                                    </Button>

                                    <Button
                                        variant="subtle"
                                        size="xs"
                                        disabled={isBusy}
                                        onClick={() => startEdit(promo)}
                                        aria-label={`Edit promo code ${promo.code}`}
                                    >
                                        <Pencil className="h-3 w-3" />
                                        <span>Edit</span>
                                    </Button>

                                    {isConfirming ? (
                                        <>
                                            <Button
                                                variant="danger"
                                                size="xs"
                                                disabled={isBusy}
                                                onClick={() => deletePromo(promo.id)}
                                            >
                                                <span>{isBusy ? 'Removing...' : 'Confirm'}</span>
                                            </Button>
                                            <Button variant="ghost" size="xs" onClick={() => setConfirmDeleteId(null)}>
                                                <span>Cancel</span>
                                            </Button>
                                        </>
                                    ) : (
                                        <Button
                                            variant="danger-ghost"
                                            size="xs"
                                            disabled={isBusy}
                                            onClick={() => setConfirmDeleteId(promo.id)}
                                            aria-label={`Delete promo code ${promo.code}`}
                                        >
                                            <Trash2 className="h-3 w-3" />
                                            <span>Delete</span>
                                        </Button>
                                    )}
                                </div>
                            </div>
                        );
                    })}
                </div>
            ) : (
                <div className="mt-4 rounded-xl border border-dashed border-line bg-surface-inset px-4 py-5 text-center text-xs text-ink-subtle">
                    No promo codes yet. Create an early-bird, partner discount, or speaker comp code below.
                </div>
            )}

            <form onSubmit={handleSubmit} className="mt-5 space-y-4 border-t border-line pt-4">
                <div className="flex items-center justify-between gap-2">
                    <h3 className="text-xs font-semibold text-ink-secondary">
                        {isEditing ? 'Edit Promo Code' : 'Add Promo Code'}
                    </h3>
                    {isEditing && (
                        <Button variant="ghost" size="xs" onClick={resetForm}>
                            <X className="h-3 w-3" />
                            <span>Cancel Edit</span>
                        </Button>
                    )}
                </div>

                <div className="grid gap-3 sm:grid-cols-6">
                    <div className="sm:col-span-2">
                        <Field label="Promo Code" error={formErrors.code}>
                            <Input
                                controlSize="sm"
                                mono
                                type="text"
                                maxLength={40}
                                required
                                value={data.code}
                                invalid={Boolean(formErrors.code)}
                                onChange={(e) => setData('code', e.target.value.toUpperCase())}
                                placeholder="EARLY20"
                            />
                        </Field>
                    </div>

                    <div className="sm:col-span-2">
                        <Field label="Discount Type" error={formErrors.discount_type}>
                            <Select
                                controlSize="sm"
                                value={data.discount_type}
                                invalid={Boolean(formErrors.discount_type)}
                                onChange={(e) => {
                                    const nextType = e.target.value as PromoDiscountType;
                                    setData((current) => ({
                                        ...current,
                                        discount_type: nextType,
                                        discount_value:
                                            nextType === 'comp' ? '100' : nextType === 'percentage' ? '20' : '10',
                                    }));
                                }}
                            >
                                <option value="percentage">Percentage (%)</option>
                                <option value="fixed">Fixed Amount ({event.currency})</option>
                                <option value="comp">100% Comp (Free)</option>
                            </Select>
                        </Field>
                    </div>

                    <div className="sm:col-span-2">
                        <Field
                            label={
                                data.discount_type === 'percentage'
                                    ? 'Percentage (1–100)'
                                    : data.discount_type === 'fixed'
                                      ? `Discount (${event.currency})`
                                      : 'Value'
                            }
                            error={formErrors.discount_value}
                        >
                            <Input
                                controlSize="sm"
                                mono
                                type="number"
                                min={data.discount_type === 'fixed' ? (zeroDecimal ? '1' : '0.01') : 1}
                                max={data.discount_type === 'percentage' ? 100 : undefined}
                                step={data.discount_type === 'fixed' ? (zeroDecimal ? '1' : '0.01') : 1}
                                required={data.discount_type !== 'comp'}
                                disabled={data.discount_type === 'comp'}
                                value={data.discount_type === 'comp' ? '100' : data.discount_value}
                                invalid={Boolean(formErrors.discount_value)}
                                onChange={(e) => setData('discount_value', e.target.value)}
                            />
                        </Field>
                    </div>
                </div>

                <div className="grid gap-3 sm:grid-cols-6">
                    <div className="sm:col-span-2">
                        <Field label="Tier Scope" error={formErrors.ticket_tier_id}>
                            <Select
                                controlSize="sm"
                                value={data.ticket_tier_id}
                                invalid={Boolean(formErrors.ticket_tier_id)}
                                onChange={(e) => setData('ticket_tier_id', e.target.value)}
                            >
                                <option value="">All ticket tiers</option>
                                {tiers.map((tier) => (
                                    <option key={tier.id} value={tier.id}>
                                        {tier.name} ({formatMoney(tier.price_sen, event.currency, locale)})
                                    </option>
                                ))}
                            </Select>
                        </Field>
                    </div>

                    <div className="sm:col-span-2">
                        <Field label="Max Uses (Optional)" error={formErrors.max_redemptions}>
                            <Input
                                controlSize="sm"
                                mono
                                type="number"
                                min={1}
                                value={data.max_redemptions}
                                invalid={Boolean(formErrors.max_redemptions)}
                                onChange={(e) => setData('max_redemptions', e.target.value)}
                                placeholder="Unlimited"
                            />
                        </Field>
                    </div>

                    <div className="sm:col-span-2">
                        <Field label={`Expires (${event.timezone})`} error={formErrors.expires_at}>
                            <Input
                                controlSize="sm"
                                type="datetime-local"
                                value={data.expires_at}
                                invalid={Boolean(formErrors.expires_at)}
                                onChange={(e) => setData('expires_at', e.target.value)}
                            />
                        </Field>
                    </div>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-3">
                    <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-ink-secondary">
                        <input
                            type="checkbox"
                            checked={data.is_active}
                            onChange={(e) => setData('is_active', e.target.checked)}
                            className="h-4 w-4 rounded border-line-strong bg-surface-inset accent-brand focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                        />
                        <span>Active and redeemable at checkout</span>
                    </label>

                    <Button type="submit" variant="primary" size="sm" disabled={processing}>
                        {!isEditing && <Plus className="h-3.5 w-3.5" />}
                        <span>
                            {processing
                                ? isEditing
                                    ? 'Saving...'
                                    : 'Adding...'
                                : isEditing
                                  ? 'Save Promo Code'
                                  : 'Add Promo Code'}
                        </span>
                    </Button>
                </div>
            </form>
        </Card>
    );
}
