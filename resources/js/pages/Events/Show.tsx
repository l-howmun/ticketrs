import { Head, Link, useForm, usePage } from '@inertiajs/react';
import {
    ArrowLeft,
    Bell,
    Calendar,
    CheckCircle2,
    MapPin,
    Pencil,
    QrCode,
    ShieldCheck,
    SlidersHorizontal,
    Tag,
    Ticket,
    X,
} from 'lucide-react';
import { useState, type ComponentType, type FormEvent } from 'react';

import RegistrationQuestionsFields from '../../components/RegistrationQuestionsFields';
import { Badge, Banner, Button, ButtonLink, Card, cn, Field, Input, SectionLabel, Select } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import {
    formatEventSchedule,
    formatMoney,
    type EventQuestion,
    type EventRecord,
    type PromoCodePreview,
    type SharedPageProps,
    type TicketTier,
} from '../../types/ticketing';

function getXsrfToken(): string | null {
    const match = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : null;
}

interface Props {
    event: EventRecord;
    tiers: TicketTier[];
    questions: EventQuestion[];
    coverImageUrl: string | null;
    canManage: boolean;
    attendance: {
        issued: number;
        checkedIn: number;
    };
}

export default function Show({ event, tiers, questions, coverImageUrl, canManage, attendance }: Props) {
    const { props } = usePage<SharedPageProps>();
    const locale = props.site?.defaultLocale ?? 'en-MY';
    const firstAvailable = tiers.find((t) => t.remaining > 0) ?? tiers[0];

    const initialAnswers: Record<string, string> = {};
    for (const question of questions) {
        initialAnswers[String(question.id)] = question.field_type === 'checkbox' ? 'false' : '';
    }

    const { data, setData, post, processing, errors } = useForm<{
        ticket_tier_id: number;
        buyer_name: string;
        buyer_email: string;
        quantity: number;
        promo_code: string;
        answers: Record<string, string>;
    }>({
        ticket_tier_id: firstAvailable ? firstAvailable.id : 0,
        buyer_name: '',
        buyer_email: '',
        quantity: 1,
        promo_code: '',
        answers: initialAnswers,
    });
    const formErrors = errors as Record<string, string | undefined>;
    const [promoInput, setPromoInput] = useState('');
    const [promoPreview, setPromoPreview] = useState<PromoCodePreview | null>(null);
    const [promoContext, setPromoContext] = useState<{ tierId: number; quantity: number } | null>(null);
    const [promoLoading, setPromoLoading] = useState(false);

    function handleAnswerChange(questionId: number, value: string) {
        setData('answers', {
            ...data.answers,
            [String(questionId)]: value,
        });
    }

    const selectedTier = tiers.find((t) => t.id === data.ticket_tier_id) ?? firstAvailable;
    const totalRemaining = tiers.reduce((sum, tier) => sum + Math.max(0, tier.remaining), 0);
    const isCompletelySoldOut = tiers.length > 0 && totalRemaining === 0;
    const maxQty = selectedTier ? Math.min(selectedTier.max_per_order, selectedTier.remaining) : 1;
    const subtotalSen = selectedTier ? selectedTier.price_sen * data.quantity : 0;
    const previewMatchesSelection = Boolean(
        promoPreview?.valid &&
        selectedTier &&
        promoContext?.tierId === selectedTier.id &&
        promoContext?.quantity === data.quantity &&
        promoPreview.subtotal_sen === subtotalSen,
    );
    const appliedDiscountSen = previewMatchesSelection && promoPreview ? promoPreview.discount_sen : 0;
    const appliedPromoCode = previewMatchesSelection && promoPreview ? promoPreview.code : null;
    const totalSen = Math.max(0, subtotalSen - appliedDiscountSen);

    async function previewPromo(rawCode: string, tierId: number, qty: number) {
        const trimmed = rawCode.trim().toUpperCase();
        if (!trimmed) {
            clearPromo();
            return;
        }

        setPromoLoading(true);
        try {
            const xsrf = getXsrfToken();
            const response = await fetch(`/events/${event.slug}/promo-codes/preview`, {
                method: 'POST',
                credentials: 'same-origin',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    ...(xsrf ? { 'X-XSRF-TOKEN': xsrf } : {}),
                },
                body: JSON.stringify({
                    code: trimmed,
                    ticket_tier_id: tierId,
                    quantity: qty,
                }),
            });

            if (!response.ok) {
                setPromoPreview({
                    valid: false,
                    code: trimmed,
                    discount_type: null,
                    discount_sen: 0,
                    subtotal_sen: subtotalSen,
                    final_total_sen: subtotalSen,
                    message: 'Could not verify promo code right now. Please try again.',
                });
                setPromoContext(null);
                setData('promo_code', '');
                return;
            }

            const result = (await response.json()) as PromoCodePreview;
            setPromoPreview(result);
            setPromoContext({ tierId, quantity: qty });
            if (result.valid) {
                setPromoInput(result.code);
                setData('promo_code', result.code);
            } else {
                setData('promo_code', '');
            }
        } catch {
            setPromoPreview({
                valid: false,
                code: trimmed,
                discount_type: null,
                discount_sen: 0,
                subtotal_sen: subtotalSen,
                final_total_sen: subtotalSen,
                message: 'Network error while checking promo code.',
            });
            setPromoContext(null);
            setData('promo_code', '');
        } finally {
            setPromoLoading(false);
        }
    }

    function clearPromo() {
        setPromoInput('');
        setPromoPreview(null);
        setPromoContext(null);
        setData('promo_code', '');
    }

    function handleTierSelect(tier: TicketTier) {
        const nextQty = data.quantity > Math.min(tier.max_per_order, tier.remaining) ? 1 : data.quantity;
        setData((current) => ({
            ...current,
            ticket_tier_id: tier.id,
            quantity: nextQty,
        }));
        if (promoPreview?.valid && data.promo_code) {
            void previewPromo(data.promo_code, tier.id, nextQty);
        }
    }

    function handleQuantityChange(nextQty: number) {
        const safeQty = Math.max(1, nextQty);
        setData('quantity', safeQty);
        if (promoPreview?.valid && data.promo_code && selectedTier) {
            void previewPromo(data.promo_code, selectedTier.id, safeQty);
        }
    }

    const waitlistForm = useForm<{
        name: string;
        email: string;
        ticket_tier_id: string;
    }>({
        name: '',
        email: '',
        ticket_tier_id: '',
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        post(`/events/${event.slug}/orders`);
    }

    function handleWaitlistSubmit(e: FormEvent) {
        e.preventDefault();
        waitlistForm.transform((current) => ({
            name: current.name,
            email: current.email,
            ticket_tier_id: current.ticket_tier_id ? Number(current.ticket_tier_id) : null,
        }));
        waitlistForm.post(`/events/${event.slug}/waitlist`, {
            preserveScroll: true,
            onSuccess: () => waitlistForm.reset('name', 'email', 'ticket_tier_id'),
        });
    }

    return (
        <AppLayout>
            <Head title={`${event.title} — ${props.site?.name ?? 'TicketRS'}`} />

            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <Link
                    href="/"
                    className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                >
                    <ArrowLeft aria-hidden="true" className="h-4 w-4" />
                    <span>All events</span>
                </Link>

                {canManage && (
                    <div className="flex flex-wrap items-center gap-2">
                        <ButtonLink href={`/dashboard/events/${event.slug}/edit`} variant="subtle" size="sm">
                            <Pencil className="h-3.5 w-3.5" />
                            <span>Edit Event</span>
                        </ButtonLink>
                        <ButtonLink href={`/dashboard/events/${event.slug}`} variant="secondary" size="sm">
                            <SlidersHorizontal className="h-3.5 w-3.5" />
                            <span>Manage Event</span>
                        </ButtonLink>
                        <ButtonLink href={`/events/${event.slug}/scanner`} variant="brand-outline" size="sm">
                            <QrCode className="h-3.5 w-3.5" />
                            <span className="tabular-nums">
                                Door Scanner ({attendance.checkedIn}/{attendance.issued})
                            </span>
                        </ButtonLink>
                    </div>
                )}
            </div>

            {!event.published && (
                <Banner tone="warning" className="mb-6">
                    This event is currently a <strong>Draft (Unpublished)</strong>. Guests cannot view this page or
                    reserve tickets until you publish it.
                </Banner>
            )}

            <div className="grid gap-8 lg:grid-cols-5">
                <div className="space-y-6 lg:col-span-3">
                    <Card variant="default" padding="none" className="overflow-hidden rounded-3xl">
                        {coverImageUrl && (
                            <div className="aspect-[16/9] max-h-[380px] w-full overflow-hidden border-b border-line bg-surface-inset">
                                <img
                                    src={coverImageUrl}
                                    alt={event.title}
                                    width={1280}
                                    height={720}
                                    fetchPriority="high"
                                    decoding="async"
                                    className="h-full w-full object-cover"
                                />
                            </div>
                        )}

                        <div className="p-6 sm:p-8">
                            <div className="flex flex-wrap items-center gap-2">
                                {!event.published && (
                                    <Badge tone="warning" size="md">
                                        Draft
                                    </Badge>
                                )}
                                <Badge tone="brand" size="md">
                                    {event.city}
                                </Badge>
                                <Badge tone="neutral" size="md" mono>
                                    {event.is_free ? 'Free RSVP' : `Payment: ${event.payment_provider}`}
                                </Badge>
                            </div>

                            <h1 className="mt-4 text-3xl font-semibold tracking-tight text-ink">{event.title}</h1>

                            <p className="mt-4 text-sm leading-relaxed text-ink-secondary">{event.description}</p>

                            <div className="mt-6 grid gap-3 border-t border-line pt-6 sm:grid-cols-3">
                                <InfoItem
                                    icon={Calendar}
                                    label={`When (${event.timezone})`}
                                    value={formatEventSchedule(event.starts_at, event.ends_at, event.timezone, locale)}
                                />
                                <InfoItem icon={MapPin} label="Venue" value={event.venue} />
                                <InfoItem icon={ShieldCheck} label="Organizer" value={event.organizer_name} />
                            </div>
                        </div>
                    </Card>

                    <div className="space-y-3" role="group" aria-labelledby="ticket-tier-heading">
                        <SectionLabel id="ticket-tier-heading">Select Ticket Tier</SectionLabel>

                        {tiers.map((tier) => {
                            const selected = selectedTier?.id === tier.id;
                            const soldOut = tier.remaining <= 0;

                            return (
                                <button
                                    key={tier.id}
                                    type="button"
                                    aria-pressed={selected}
                                    disabled={soldOut}
                                    onClick={() => handleTierSelect(tier)}
                                    className={cn(
                                        'w-full cursor-pointer rounded-2xl border p-4 text-left transition-all',
                                        'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas',
                                        soldOut
                                            ? 'cursor-not-allowed border-line/60 bg-surface/40 opacity-50'
                                            : selected
                                              ? 'border-brand bg-brand/10 ring-1 ring-brand/40'
                                              : 'border-line bg-surface hover:border-line-strong',
                                    )}
                                >
                                    <div className="flex items-start justify-between gap-4">
                                        <div>
                                            <div className="flex items-center gap-2">
                                                <span className="font-semibold text-ink">{tier.name}</span>
                                                {selected && !soldOut && (
                                                    <CheckCircle2
                                                        aria-hidden="true"
                                                        className="h-4 w-4 text-brand-text"
                                                    />
                                                )}
                                            </div>
                                            {tier.description && (
                                                <p className="mt-1 text-xs text-ink-muted">{tier.description}</p>
                                            )}
                                            <p className="mt-2 font-mono text-xs text-ink-subtle tabular-nums">
                                                {soldOut
                                                    ? 'SOLD OUT'
                                                    : `${tier.remaining} of ${tier.capacity} left · max ${tier.max_per_order}/order`}
                                            </p>
                                        </div>

                                        <div className="text-right font-mono text-lg font-semibold text-brand-text tabular-nums">
                                            {formatMoney(tier.price_sen, event.currency, locale)}
                                        </div>
                                    </div>
                                </button>
                            );
                        })}
                    </div>
                </div>

                <div className="lg:col-span-2">
                    <Card variant="elevated" padding="md" className="sticky top-24">
                        {isCompletelySoldOut ? (
                            <form onSubmit={handleWaitlistSubmit}>
                                <div className="flex items-center justify-between gap-2">
                                    <div className="flex items-center gap-2 text-ink">
                                        <Bell aria-hidden="true" className="h-5 w-5 text-brand-text" />
                                        <h2 className="text-lg font-semibold">Join Waitlist</h2>
                                    </div>
                                    <Badge tone="danger" mono>
                                        Sold Out
                                    </Badge>
                                </div>
                                <p className="mt-1 text-xs text-ink-muted">
                                    All tickets are currently claimed. Leave your details and we&apos;ll email you the
                                    moment seats reopen.
                                </p>

                                {event.published ? (
                                    <>
                                        <div className="mt-5 space-y-4">
                                            <Field
                                                id="waitlist-name"
                                                label="Full Name"
                                                error={waitlistForm.errors.name}
                                            >
                                                <Input
                                                    name="name"
                                                    type="text"
                                                    autoComplete="name"
                                                    enterKeyHint="next"
                                                    required
                                                    maxLength={120}
                                                    value={waitlistForm.data.name}
                                                    invalid={Boolean(waitlistForm.errors.name)}
                                                    onChange={(e) => waitlistForm.setData('name', e.target.value)}
                                                    placeholder="e.g. Aiman Hakim"
                                                />
                                            </Field>

                                            <Field
                                                id="waitlist-email"
                                                label="Email Address"
                                                error={waitlistForm.errors.email}
                                            >
                                                <Input
                                                    name="email"
                                                    type="email"
                                                    inputMode="email"
                                                    autoComplete="email"
                                                    spellCheck={false}
                                                    enterKeyHint="next"
                                                    required
                                                    maxLength={160}
                                                    value={waitlistForm.data.email}
                                                    invalid={Boolean(waitlistForm.errors.email)}
                                                    onChange={(e) => waitlistForm.setData('email', e.target.value)}
                                                    placeholder="you@example.com"
                                                />
                                            </Field>

                                            {tiers.length > 1 && (
                                                <Field
                                                    label="Preferred Tier (optional)"
                                                    error={waitlistForm.errors.ticket_tier_id}
                                                >
                                                    <Select
                                                        value={waitlistForm.data.ticket_tier_id}
                                                        invalid={Boolean(waitlistForm.errors.ticket_tier_id)}
                                                        onChange={(e) =>
                                                            waitlistForm.setData('ticket_tier_id', e.target.value)
                                                        }
                                                    >
                                                        <option value="">Any tier</option>
                                                        {tiers.map((tier) => (
                                                            <option key={tier.id} value={String(tier.id)}>
                                                                {tier.name} (
                                                                {formatMoney(tier.price_sen, event.currency, locale)})
                                                            </option>
                                                        ))}
                                                    </Select>
                                                </Field>
                                            )}
                                        </div>

                                        <Button
                                            type="submit"
                                            size="lg"
                                            fullWidth
                                            disabled={waitlistForm.processing}
                                            className="mt-5"
                                        >
                                            <Bell className="h-4 w-4" />
                                            <span>{waitlistForm.processing ? 'Joining...' : 'Join Waitlist'}</span>
                                        </Button>
                                    </>
                                ) : (
                                    <Banner tone="warning" className="mt-5">
                                        Waitlist signups open once this draft event is published.
                                    </Banner>
                                )}
                            </form>
                        ) : (
                            <form onSubmit={handleSubmit}>
                                <div className="flex items-center gap-2 text-ink">
                                    <Ticket aria-hidden="true" className="h-5 w-5 text-brand-text" />
                                    <h2 className="text-lg font-semibold">
                                        {totalSen === 0 ? 'Claim Free Pass' : 'Reserve Tickets'}
                                    </h2>
                                </div>
                                <p className="mt-1 text-xs text-ink-muted">
                                    {totalSen === 0
                                        ? 'No account needed — get your HMAC-signed QR pass immediately.'
                                        : 'Seats lock atomically with a 10-minute Durable Workflow hold.'}
                                </p>

                                <div className="mt-5 space-y-4">
                                    <Field
                                        id="checkout-buyer-name"
                                        label="Full Name (printed on QR pass)"
                                        error={errors.buyer_name}
                                    >
                                        <Input
                                            name="buyer_name"
                                            type="text"
                                            autoComplete="name"
                                            enterKeyHint="next"
                                            required
                                            value={data.buyer_name}
                                            invalid={Boolean(errors.buyer_name)}
                                            onChange={(e) => setData('buyer_name', e.target.value)}
                                            placeholder="e.g. Aiman Hakim"
                                        />
                                    </Field>

                                    <Field id="checkout-buyer-email" label="Email Address" error={errors.buyer_email}>
                                        <Input
                                            name="buyer_email"
                                            type="email"
                                            inputMode="email"
                                            autoComplete="email"
                                            spellCheck={false}
                                            enterKeyHint="next"
                                            required
                                            value={data.buyer_email}
                                            invalid={Boolean(errors.buyer_email)}
                                            onChange={(e) => setData('buyer_email', e.target.value)}
                                            placeholder="you@example.com"
                                        />
                                    </Field>

                                    <Field
                                        id="checkout-quantity"
                                        label="Quantity"
                                        error={errors.quantity ?? errors.ticket_tier_id}
                                    >
                                        <Input
                                            name="quantity"
                                            type="number"
                                            inputMode="numeric"
                                            mono
                                            min={1}
                                            max={Math.max(1, maxQty)}
                                            required
                                            value={data.quantity}
                                            invalid={Boolean(errors.quantity || errors.ticket_tier_id)}
                                            onChange={(e) =>
                                                handleQuantityChange(Number.parseInt(e.target.value, 10) || 1)
                                            }
                                        />
                                    </Field>

                                    {subtotalSen > 0 && (
                                        <Field
                                            id="checkout-promo-code"
                                            label="Promo Code (Optional)"
                                            error={formErrors.promo_code}
                                        >
                                            <div className="flex items-center gap-2">
                                                <Input
                                                    name="promo_code"
                                                    type="text"
                                                    autoComplete="off"
                                                    spellCheck={false}
                                                    autoCapitalize="characters"
                                                    enterKeyHint="done"
                                                    mono
                                                    maxLength={40}
                                                    value={promoInput}
                                                    invalid={Boolean(
                                                        formErrors.promo_code || (promoPreview && !promoPreview.valid),
                                                    )}
                                                    onChange={(e) => {
                                                        const value = e.target.value.toUpperCase();
                                                        setPromoInput(value);
                                                        if (!value.trim()) {
                                                            setPromoPreview(null);
                                                            setPromoContext(null);
                                                            setData('promo_code', '');
                                                        } else if (promoPreview && promoPreview.code !== value.trim()) {
                                                            setPromoPreview(null);
                                                            setPromoContext(null);
                                                            setData('promo_code', '');
                                                        }
                                                    }}
                                                    placeholder="e.g. EARLY20"
                                                />
                                                {promoPreview?.valid ? (
                                                    <Button
                                                        type="button"
                                                        variant="subtle"
                                                        size="sm"
                                                        onClick={clearPromo}
                                                    >
                                                        <X className="h-3.5 w-3.5" />
                                                        <span>Remove</span>
                                                    </Button>
                                                ) : (
                                                    <Button
                                                        type="button"
                                                        variant="secondary"
                                                        size="sm"
                                                        disabled={promoLoading || !promoInput.trim() || !selectedTier}
                                                        onClick={() => {
                                                            if (selectedTier) {
                                                                void previewPromo(
                                                                    promoInput,
                                                                    selectedTier.id,
                                                                    data.quantity,
                                                                );
                                                            }
                                                        }}
                                                    >
                                                        <Tag className="h-3.5 w-3.5" />
                                                        <span>{promoLoading ? 'Checking...' : 'Apply'}</span>
                                                    </Button>
                                                )}
                                            </div>
                                            {promoPreview && (
                                                <p
                                                    className={cn(
                                                        'mt-1.5 text-xs',
                                                        promoPreview.valid ? 'text-brand-text' : 'text-danger-soft',
                                                    )}
                                                >
                                                    {promoPreview.message}
                                                </p>
                                            )}
                                        </Field>
                                    )}

                                    <RegistrationQuestionsFields
                                        questions={questions}
                                        answers={data.answers}
                                        errors={formErrors}
                                        onChange={handleAnswerChange}
                                    />
                                </div>

                                <Card variant="inset" padding="sm" className="mt-6">
                                    <div className="flex items-center justify-between text-xs text-ink-muted">
                                        <span>
                                            {selectedTier?.name ?? 'Ticket'} × {data.quantity}
                                        </span>
                                        <span className="font-mono tabular-nums">
                                            {formatMoney(subtotalSen, event.currency, locale)}
                                        </span>
                                    </div>
                                    {appliedPromoCode && appliedDiscountSen > 0 && (
                                        <div className="mt-2 flex items-center justify-between text-xs text-brand-text">
                                            <span className="font-mono">Promo ({appliedPromoCode})</span>
                                            <span className="font-mono tabular-nums">
                                                −{formatMoney(appliedDiscountSen, event.currency, locale)}
                                            </span>
                                        </div>
                                    )}
                                    <div className="mt-2 flex items-center justify-between text-xs text-ink-subtle">
                                        <span>Platform Fee</span>
                                        <span className="font-mono text-brand-text tabular-nums">0%</span>
                                    </div>
                                    <div className="mt-3 flex items-center justify-between border-t border-line pt-3">
                                        <span className="text-sm font-medium text-ink">Total</span>
                                        <span className="font-mono text-xl font-semibold text-ink tabular-nums">
                                            {formatMoney(totalSen, event.currency, locale)}
                                        </span>
                                    </div>
                                </Card>

                                <Button
                                    type="submit"
                                    size="lg"
                                    fullWidth
                                    disabled={processing || !selectedTier || selectedTier.remaining <= 0}
                                    className="mt-5"
                                >
                                    {!selectedTier || selectedTier.remaining <= 0
                                        ? 'Sold Out'
                                        : processing
                                          ? 'Locking seats...'
                                          : totalSen === 0
                                            ? 'Claim Free QR Tickets'
                                            : 'Hold Tickets for 10 Minutes'}
                                </Button>
                            </form>
                        )}
                    </Card>
                </div>
            </div>
        </AppLayout>
    );
}

function InfoItem({
    icon: Icon,
    label,
    value,
}: {
    icon: ComponentType<{ className?: string }>;
    label: string;
    value: string;
}) {
    return (
        <Card variant="inset" padding="none" className="p-3">
            <div className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-wider text-ink-subtle">
                <Icon aria-hidden="true" className="h-3.5 w-3.5 text-brand-text" />
                <span>{label}</span>
            </div>
            <div className="mt-1 text-xs font-medium text-ink-secondary">{value}</div>
        </Card>
    );
}
