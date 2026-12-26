import { router, useForm } from '@inertiajs/react';
import { PackagePlus, Pause, Pencil, Play, Plus, Trash2, X } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { formatMoney, isZeroDecimalCurrency, type EventAddonRecord, type EventRecord } from '../types/ticketing';
import { Badge, Banner, Button, Card, Field, Input, SectionLabel } from './ui';

interface Props {
    event: EventRecord;
    addons: EventAddonRecord[];
    locale: string;
}

interface AddonFormData {
    name: string;
    description: string;
    price: string;
    capacity: string;
    max_per_order: string;
    is_active: boolean;
}

function makeEmptyForm(): AddonFormData {
    return {
        name: '',
        description: '',
        price: '0',
        capacity: '',
        max_per_order: '5',
        is_active: true,
    };
}

function parsePriceToMinor(raw: string, currency: string): number {
    const trimmed = raw.trim();
    if (!trimmed) {
        return 0;
    }
    const parsed = Number.parseFloat(trimmed);
    if (!Number.isFinite(parsed) || parsed < 0) {
        return 0;
    }
    return isZeroDecimalCurrency(currency) ? Math.round(parsed) : Math.round(parsed * 100);
}

function minorToPriceInput(amountSen: number, currency: string): string {
    if (isZeroDecimalCurrency(currency)) {
        return String(amountSen);
    }
    return (amountSen / 100).toFixed(2);
}

export default function EventAddonsPanel({ event, addons, locale }: Props) {
    const zeroDecimal = isZeroDecimalCurrency(event.currency);
    const [editingId, setEditingId] = useState<number | null>(null);
    const [confirmDeleteId, setConfirmDeleteId] = useState<number | null>(null);
    const [busyId, setBusyId] = useState<number | null>(null);

    const { data, setData, transform, post, put, processing, errors, clearErrors } =
        useForm<AddonFormData>(makeEmptyForm());
    const formErrors = errors as Record<string, string | undefined>;
    const isEditing = editingId !== null;

    function startEdit(addon: EventAddonRecord) {
        clearErrors();
        setConfirmDeleteId(null);
        setEditingId(addon.id);
        setData({
            name: addon.name,
            description: addon.description ?? '',
            price: minorToPriceInput(addon.price_sen, event.currency),
            capacity: addon.capacity !== null ? String(addon.capacity) : '',
            max_per_order: String(addon.max_per_order),
            is_active: addon.is_active,
        });
    }

    function resetForm() {
        clearErrors();
        setEditingId(null);
        setData(makeEmptyForm());
    }

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        transform((current) => ({
            name: current.name,
            description: current.description.trim() || null,
            price_sen: event.is_free ? 0 : parsePriceToMinor(current.price, event.currency),
            capacity: current.capacity.trim() ? Number.parseInt(current.capacity, 10) : null,
            max_per_order: current.max_per_order.trim() ? Number.parseInt(current.max_per_order, 10) : 5,
            is_active: current.is_active,
        }));

        if (editingId !== null) {
            put(`/dashboard/events/${event.slug}/addons/${editingId}`, {
                preserveScroll: true,
                onSuccess: resetForm,
            });
        } else {
            post(`/dashboard/events/${event.slug}/addons`, {
                preserveScroll: true,
                onSuccess: resetForm,
            });
        }
    }

    function toggleActive(addon: EventAddonRecord) {
        setBusyId(addon.id);
        router.put(
            `/dashboard/events/${event.slug}/addons/${addon.id}`,
            {
                name: addon.name,
                description: addon.description,
                price_sen: addon.price_sen,
                capacity: addon.capacity,
                max_per_order: addon.max_per_order,
                sort_order: addon.sort_order,
                is_active: !addon.is_active,
            },
            {
                preserveScroll: true,
                onFinish: () => setBusyId(null),
            },
        );
    }

    function deleteAddon(id: number) {
        setBusyId(id);
        router.delete(`/dashboard/events/${event.slug}/addons/${id}`, {
            preserveScroll: true,
            onSuccess: () => {
                setConfirmDeleteId(null);
                if (editingId === id) {
                    resetForm();
                }
            },
            onFinish: () => setBusyId(null),
        });
    }

    return (
        <Card padding="md" className="p-5 sm:p-6">
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                    <div className="flex items-center gap-2">
                        <PackagePlus aria-hidden="true" className="h-4 w-4 text-brand-text" />
                        <SectionLabel>Ticket Add-Ons & Merchandise ({addons.length})</SectionLabel>
                    </div>
                    <p className="mt-1 text-xs leading-relaxed text-ink-muted">
                        Offer optional t-shirts, lunch vouchers, or parking passes alongside tickets. Promo codes
                        discount ticket prices only; finite stock locks atomically with each order hold.
                    </p>
                </div>
            </div>

            {event.is_free && (
                <Banner tone="neutral" className="mt-4 text-xs">
                    This is a free RSVP event, so add-ons are restricted to <span className="font-mono">$0</span>{' '}
                    options (e.g. dietary packs or free swag selection).
                </Banner>
            )}

            <form onSubmit={handleSubmit} className="mt-4 rounded-2xl border border-line bg-surface-inset p-4">
                <div className="mb-3 flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-ink">
                        {isEditing ? 'Edit Add-On' : 'Add New Optional Add-On'}
                    </span>
                    {isEditing && (
                        <Button type="button" variant="subtle" size="xs" onClick={resetForm}>
                            <X className="h-3.5 w-3.5" />
                            <span>Cancel Edit</span>
                        </Button>
                    )}
                </div>

                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                    <Field id="addon-name" label="Name" error={formErrors.name} className="sm:col-span-2">
                        <Input
                            id="addon-name"
                            name="name"
                            type="text"
                            maxLength={120}
                            value={data.name}
                            invalid={Boolean(formErrors.name)}
                            onChange={(e) => setData('name', e.target.value)}
                            placeholder="e.g. Event T-Shirt (Unisex)"
                        />
                    </Field>

                    <Field id="addon-price" label={`Price (${event.currency})`} error={formErrors.price_sen}>
                        <Input
                            id="addon-price"
                            name="price"
                            type="number"
                            min={0}
                            step={zeroDecimal ? '1' : '0.01'}
                            mono
                            disabled={event.is_free}
                            value={event.is_free ? '0' : data.price}
                            invalid={Boolean(formErrors.price_sen)}
                            onChange={(e) => setData('price', e.target.value)}
                        />
                    </Field>

                    <Field
                        id="addon-capacity"
                        label="Stock Limit (Optional)"
                        hint="Leave blank for unlimited"
                        error={formErrors.capacity}
                    >
                        <Input
                            id="addon-capacity"
                            name="capacity"
                            type="number"
                            min={1}
                            max={100000}
                            mono
                            value={data.capacity}
                            invalid={Boolean(formErrors.capacity)}
                            onChange={(e) => setData('capacity', e.target.value)}
                            placeholder="Unlimited"
                        />
                    </Field>

                    <Field
                        id="addon-description"
                        label="Description (Optional)"
                        error={formErrors.description}
                        className="sm:col-span-2"
                    >
                        <Input
                            id="addon-description"
                            name="description"
                            type="text"
                            maxLength={300}
                            value={data.description}
                            invalid={Boolean(formErrors.description)}
                            onChange={(e) => setData('description', e.target.value)}
                            placeholder="e.g. Pick up at the registration desk"
                        />
                    </Field>

                    <Field id="addon-max-per-order" label="Max Per Order" error={formErrors.max_per_order}>
                        <Input
                            id="addon-max-per-order"
                            name="max_per_order"
                            type="number"
                            min={1}
                            max={20}
                            mono
                            value={data.max_per_order}
                            invalid={Boolean(formErrors.max_per_order)}
                            onChange={(e) => setData('max_per_order', e.target.value)}
                        />
                    </Field>

                    <div className="flex flex-col justify-end gap-2">
                        <label className="flex cursor-pointer items-center gap-2 rounded-xl border border-line bg-surface px-3 py-2 text-xs text-ink-secondary">
                            <input
                                type="checkbox"
                                checked={data.is_active}
                                onChange={(e) => setData('is_active', e.target.checked)}
                                className="h-4 w-4 rounded border-line-strong text-brand focus:ring-brand/40"
                            />
                            <span>Visible at checkout</span>
                        </label>
                    </div>
                </div>

                <div className="mt-4 flex justify-end">
                    <Button type="submit" variant="secondary" size="sm" disabled={processing}>
                        <Plus className="h-3.5 w-3.5" />
                        <span>{processing ? 'Saving...' : isEditing ? 'Save Add-On' : 'Create Add-On'}</span>
                    </Button>
                </div>
            </form>

            {addons.length > 0 && (
                <div className="mt-4 divide-y divide-line/80">
                    {addons.map((addon) => (
                        <div key={addon.id} className="flex flex-wrap items-center justify-between gap-3 py-3 text-xs">
                            <div className="min-w-0 flex-1">
                                <div className="flex flex-wrap items-center gap-2">
                                    <span className="font-medium text-ink">{addon.name}</span>
                                    <Badge tone={addon.is_active ? 'success' : 'neutral'} size="sm">
                                        {addon.is_active ? 'Active' : 'Paused'}
                                    </Badge>
                                    <span className="font-mono font-semibold text-brand-text tabular-nums">
                                        {addon.price_sen === 0
                                            ? 'Free'
                                            : formatMoney(addon.price_sen, event.currency, locale)}
                                    </span>
                                    <span className="font-mono text-[11px] text-ink-subtle tabular-nums">
                                        {addon.capacity === null
                                            ? `Unlimited · ${addon.sold} sold`
                                            : `${addon.remaining ?? 0}/${addon.capacity} left · ${addon.sold} sold`}
                                    </span>
                                </div>
                                {addon.description && <p className="mt-0.5 text-ink-muted">{addon.description}</p>}
                            </div>

                            <div className="flex flex-wrap items-center gap-1.5">
                                <Button
                                    type="button"
                                    variant="subtle"
                                    size="xs"
                                    disabled={busyId === addon.id}
                                    onClick={() => toggleActive(addon)}
                                >
                                    {addon.is_active ? (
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
                                <Button type="button" variant="subtle" size="xs" onClick={() => startEdit(addon)}>
                                    <Pencil className="h-3 w-3" />
                                    <span>Edit</span>
                                </Button>
                                {confirmDeleteId === addon.id ? (
                                    <Button
                                        type="button"
                                        variant="danger"
                                        size="xs"
                                        disabled={busyId === addon.id}
                                        onClick={() => deleteAddon(addon.id)}
                                    >
                                        Confirm Delete
                                    </Button>
                                ) : (
                                    <Button
                                        type="button"
                                        variant="subtle"
                                        size="xs"
                                        onClick={() => setConfirmDeleteId(addon.id)}
                                    >
                                        <Trash2 className="h-3 w-3" />
                                        <span>Delete</span>
                                    </Button>
                                )}
                            </div>
                        </div>
                    ))}
                </div>
            )}
        </Card>
    );
}
