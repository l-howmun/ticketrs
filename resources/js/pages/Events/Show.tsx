import { Head, Link, useForm, usePage } from '@inertiajs/react';
import {
    ArrowLeft,
    Bell,
    Calendar,
    CalendarClock,
    CheckCircle2,
    KeyRound,
    Lock,
    MapPin,
    Pencil,
    QrCode,
    Repeat,
    ShieldCheck,
    SlidersHorizontal,
    Tag,
    Ticket,
    X,
} from 'lucide-react';
import {
    useCallback,
    useEffect,
    useMemo,
    useRef,
    useState,
    type ComponentType,
    type FormEvent,
    type ReactNode,
} from 'react';

import RegistrationQuestionsFields from '../../components/RegistrationQuestionsFields';
import { Badge, Banner, Button, ButtonLink, Card, cn, Field, Input, SectionLabel, Select } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { useI18n } from '../../lib/i18n';
import {
    computeTaxSen,
    formatEventDate,
    formatEventSchedule,
    formatMoney,
    formatTaxPct,
    type EventAddonRecord,
    type EventQuestion,
    type EventRecord,
    type PromoCodePreview,
    type PublicSeriesEvent,
    type SharedPageProps,
    type TicketTier,
    type TierSalesStatus,
} from '../../types/ticketing';

function getXsrfToken(): string | null {
    const match = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : null;
}

function getTierStatus(tier: TicketTier): TierSalesStatus {
    if (tier.sales_status) {
        return tier.sales_status;
    }
    if (tier.remaining <= 0) {
        return 'sold_out';
    }
    return 'on_sale';
}

interface CapacityInfo {
    maxCapacity: number | null;
    sharedRemaining: number | null;
    totalAllocated: number;
    hasHiddenTiers: boolean;
}

interface TierUnlockResponse {
    unlocked: boolean;
    code: string;
    promo_code: string | null;
    tiers: TicketTier[];
    message: string;
}

interface Props {
    event: EventRecord;
    tiers: TicketTier[];
    capacityInfo?: CapacityInfo;
    questions: EventQuestion[];
    addons?: EventAddonRecord[];
    coverImageUrl: string | null;
    organizerProfile?: { handle: string; name: string } | null;
    brandColor?: string | null;
    seriesEvents?: PublicSeriesEvent[];
    canManage: boolean;
    attendance: {
        issued: number;
        checkedIn: number;
    };
}

const DEFAULT_CAPACITY_INFO: CapacityInfo = {
    maxCapacity: null,
    sharedRemaining: null,
    totalAllocated: 0,
    hasHiddenTiers: false,
};

export default function Show({
    event,
    tiers,
    capacityInfo = DEFAULT_CAPACITY_INFO,
    questions,
    addons = [],
    coverImageUrl,
    organizerProfile = null,
    brandColor = null,
    seriesEvents = [],
    canManage,
    attendance,
}: Props) {
    const { props } = usePage<SharedPageProps>();
    const { t, intlLocale: locale } = useI18n();

    const [unlockedTiers, setUnlockedTiers] = useState<TicketTier[]>([]);
    const [unlockedCodeByTierId, setUnlockedCodeByTierId] = useState<Record<number, string>>({});
    const [accessInput, setAccessInput] = useState('');
    const [unlockLoading, setUnlockLoading] = useState(false);
    const [unlockFeedback, setUnlockFeedback] = useState<{ unlocked: boolean; message: string } | null>(null);
    const autoUnlockedRef = useRef(false);

    const allVisibleTiers = useMemo(() => {
        const merged = new Map<number, TicketTier>();
        for (const tier of tiers) {
            merged.set(tier.id, tier);
        }
        for (const tier of unlockedTiers) {
            merged.set(tier.id, tier);
        }
        return Array.from(merged.values()).sort((a, b) => a.sort_order - b.sort_order || a.id - b.id);
    }, [tiers, unlockedTiers]);

    const firstSelectable =
        allVisibleTiers.find((t) => getTierStatus(t) === 'on_sale') ?? allVisibleTiers[0] ?? undefined;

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
        access_code: string;
        answers: Record<string, string>;
        addons: Record<string, number>;
    }>({
        ticket_tier_id: firstSelectable ? firstSelectable.id : 0,
        buyer_name: '',
        buyer_email: '',
        quantity: 1,
        promo_code: '',
        access_code: '',
        answers: initialAnswers,
        addons: {},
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

    function setAddonQuantity(addonId: number, nextQty: number) {
        const key = String(addonId);
        const updated = { ...data.addons };
        if (nextQty <= 0) {
            delete updated[key];
        } else {
            updated[key] = nextQty;
        }
        setData('addons', updated);
    }

    const selectedTier = allVisibleTiers.find((t) => t.id === data.ticket_tier_id) ?? firstSelectable;
    const selectedTierStatus = selectedTier ? getTierStatus(selectedTier) : null;
    const hasAnyOnSaleTier = allVisibleTiers.some((t) => getTierStatus(t) === 'on_sale');
    const showSalesOpenSoon = !hasAnyOnSaleTier && allVisibleTiers.some((t) => getTierStatus(t) === 'scheduled');
    const allEnded =
        !showSalesOpenSoon && allVisibleTiers.length > 0 && allVisibleTiers.every((t) => getTierStatus(t) === 'ended');
    const isCompletelySoldOut =
        !hasAnyOnSaleTier &&
        !showSalesOpenSoon &&
        !allEnded &&
        (allVisibleTiers.length > 0 || capacityInfo.sharedRemaining === 0);
    const isInviteOnlyWaiting = allVisibleTiers.length === 0 && capacityInfo.hasHiddenTiers && !isCompletelySoldOut;

    const earliestStartAt = useMemo(() => {
        const timestamps = allVisibleTiers
            .filter((t) => getTierStatus(t) === 'scheduled' && t.sales_start_at)
            .map((t) => t.sales_start_at as string)
            .sort((a, b) => new Date(a).getTime() - new Date(b).getTime());
        return timestamps[0] ?? null;
    }, [allVisibleTiers]);

    const maxQty = selectedTier ? Math.max(1, Math.min(selectedTier.max_per_order, selectedTier.remaining)) : 1;
    const subtotalSen = selectedTier ? selectedTier.price_sen * data.quantity : 0;
    const addonsTotalSen = useMemo(() => {
        let sum = 0;
        for (const addon of addons) {
            const qty = data.addons[String(addon.id)] ?? 0;
            if (qty > 0) {
                sum += addon.price_sen * qty;
            }
        }
        return sum;
    }, [addons, data.addons]);
    const previewMatchesSelection = Boolean(
        promoPreview?.valid &&
        selectedTier &&
        promoContext?.tierId === selectedTier.id &&
        promoContext?.quantity === data.quantity &&
        promoPreview.subtotal_sen === subtotalSen,
    );
    const appliedDiscountSen = previewMatchesSelection && promoPreview ? promoPreview.discount_sen : 0;
    const appliedPromoCode = previewMatchesSelection && promoPreview ? promoPreview.code : null;
    const preTaxTotalSen = Math.max(0, subtotalSen - appliedDiscountSen) + addonsTotalSen;
    const { taxSen, totalSen } = event.is_free
        ? { taxSen: 0, totalSen: 0 }
        : computeTaxSen(preTaxTotalSen, event.tax_rate_bps ?? 0, Boolean(event.tax_inclusive));

    const previewPromo = useCallback(
        async (rawCode: string, tierId: number, qty: number, accessCodeOverride?: string) => {
            const trimmed = rawCode.trim().toUpperCase();
            if (!trimmed) {
                setPromoInput('');
                setPromoPreview(null);
                setPromoContext(null);
                setData('promo_code', '');
                return;
            }

            setPromoLoading(true);
            try {
                const xsrf = getXsrfToken();
                const accessCodeToSend = accessCodeOverride ?? unlockedCodeByTierId[tierId] ?? data.access_code;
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
                        ...(accessCodeToSend ? { access_code: accessCodeToSend } : {}),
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
        },
        [data.access_code, event.slug, setData, subtotalSen, unlockedCodeByTierId],
    );

    const unlockAccessCode = useCallback(
        async (rawCode: string) => {
            const trimmed = rawCode.trim().toUpperCase();
            if (!trimmed) {
                return;
            }

            setUnlockLoading(true);
            setUnlockFeedback(null);
            try {
                const xsrf = getXsrfToken();
                const response = await fetch(`/events/${event.slug}/tier-unlocks`, {
                    method: 'POST',
                    credentials: 'same-origin',
                    headers: {
                        'Content-Type': 'application/json',
                        Accept: 'application/json',
                        ...(xsrf ? { 'X-XSRF-TOKEN': xsrf } : {}),
                    },
                    body: JSON.stringify({ code: trimmed }),
                });

                if (!response.ok) {
                    setUnlockFeedback({
                        unlocked: false,
                        message:
                            response.status === 429
                                ? 'Too many attempts. Please wait a minute and try again.'
                                : 'Could not verify access code right now.',
                    });
                    return;
                }

                const result = (await response.json()) as TierUnlockResponse;
                setUnlockFeedback({ unlocked: result.unlocked, message: result.message });

                if (!result.unlocked || result.tiers.length === 0) {
                    return;
                }

                setAccessInput(result.code);
                setUnlockedTiers((prev) => {
                    const map = new Map<number, TicketTier>(prev.map((t) => [t.id, t]));
                    for (const tier of result.tiers) {
                        map.set(tier.id, tier);
                    }
                    return Array.from(map.values());
                });

                const codeUpdates: Record<number, string> = {};
                for (const tier of result.tiers) {
                    codeUpdates[tier.id] = result.code;
                }
                setUnlockedCodeByTierId((prev) => ({ ...prev, ...codeUpdates }));

                const targetTier = result.tiers.find((t) => getTierStatus(t) === 'on_sale') ?? result.tiers[0];
                if (targetTier) {
                    const nextQty = targetTier.remaining > 0 ? 1 : data.quantity;
                    setData((current) => ({
                        ...current,
                        ticket_tier_id: targetTier.id,
                        quantity: nextQty,
                        access_code: result.code,
                        ...(result.promo_code ? { promo_code: result.promo_code } : {}),
                    }));

                    if (result.promo_code && targetTier.price_sen > 0) {
                        void previewPromo(result.promo_code, targetTier.id, nextQty, result.code);
                    }
                }
            } catch {
                setUnlockFeedback({
                    unlocked: false,
                    message: 'Network error while verifying access code.',
                });
            } finally {
                setUnlockLoading(false);
            }
        },
        [data.quantity, event.slug, previewPromo, setData],
    );

    useEffect(() => {
        if (autoUnlockedRef.current || !capacityInfo.hasHiddenTiers || typeof window === 'undefined') {
            return;
        }
        const queryCode = new URLSearchParams(window.location.search).get('code')?.trim();
        if (!queryCode) {
            return;
        }
        autoUnlockedRef.current = true;
        setAccessInput(queryCode.toUpperCase());
        void unlockAccessCode(queryCode);
    }, [capacityInfo.hasHiddenTiers, unlockAccessCode]);

    function clearPromo() {
        setPromoInput('');
        setPromoPreview(null);
        setPromoContext(null);
        setData('promo_code', '');
    }

    function handleTierSelect(tier: TicketTier) {
        const tierAccessCode = unlockedCodeByTierId[tier.id] ?? '';
        const nextQty = data.quantity > Math.min(tier.max_per_order, Math.max(1, tier.remaining)) ? 1 : data.quantity;
        setData((current) => ({
            ...current,
            ticket_tier_id: tier.id,
            quantity: nextQty,
            access_code: tierAccessCode,
        }));
        if (promoPreview?.valid && data.promo_code) {
            void previewPromo(data.promo_code, tier.id, nextQty, tierAccessCode);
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

    function handleUnlockSubmit(e: FormEvent) {
        e.preventDefault();
        void unlockAccessCode(accessInput);
    }

    const publicWaitlistTiers = tiers.filter((t) => !t.is_hidden);

    return (
        <AppLayout brandColor={brandColor}>
            <Head title={`${event.title} — ${props.site?.name ?? 'TicketRS'}`} />

            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <Link
                    href="/"
                    className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                >
                    <ArrowLeft aria-hidden="true" className="h-4 w-4" />
                    <span>{t('All events')}</span>
                </Link>

                {canManage && (
                    <div className="flex flex-wrap items-center gap-2">
                        <ButtonLink href={`/dashboard/events/${event.slug}/edit`} variant="subtle" size="sm">
                            <Pencil className="h-3.5 w-3.5" />
                            <span>{t('Edit Event')}</span>
                        </ButtonLink>
                        <ButtonLink href={`/dashboard/events/${event.slug}`} variant="secondary" size="sm">
                            <SlidersHorizontal className="h-3.5 w-3.5" />
                            <span>{t('Manage Event')}</span>
                        </ButtonLink>
                        <ButtonLink href={`/events/${event.slug}/scanner`} variant="brand-outline" size="sm">
                            <QrCode className="h-3.5 w-3.5" />
                            <span className="tabular-nums">
                                {t('Door Scanner (:checkedIn/:issued)', {
                                    checkedIn: attendance.checkedIn,
                                    issued: attendance.issued,
                                })}
                            </span>
                        </ButtonLink>
                    </div>
                )}
            </div>

            {!event.published && (
                <Banner tone="warning" className="mb-6">
                    {t(
                        'This event is currently a Draft (Unpublished). Guests cannot view this page or reserve tickets until you publish it.',
                    )}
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
                                        {t('Draft')}
                                    </Badge>
                                )}
                                <Badge tone="brand" size="md">
                                    {event.city}
                                </Badge>
                                <Badge tone="neutral" size="md" mono>
                                    {event.is_free
                                        ? t('Free RSVP')
                                        : t('Payment: :provider', { provider: event.payment_provider })}
                                </Badge>
                                {capacityInfo.maxCapacity !== null && (
                                    <Badge
                                        tone={capacityInfo.sharedRemaining === 0 ? 'danger' : 'neutral'}
                                        size="md"
                                        mono
                                    >
                                        {capacityInfo.sharedRemaining === 0
                                            ? t('Venue Cap Reached')
                                            : t(':remaining of :max venue seats left', {
                                                  remaining: capacityInfo.sharedRemaining ?? 0,
                                                  max: capacityInfo.maxCapacity,
                                              })}
                                    </Badge>
                                )}
                            </div>

                            <h1 className="mt-4 text-3xl font-semibold tracking-tight text-ink">{event.title}</h1>

                            <p className="mt-4 text-sm leading-relaxed text-ink-secondary">{event.description}</p>

                            <div className="mt-6 grid gap-3 border-t border-line pt-6 sm:grid-cols-3">
                                <InfoItem
                                    icon={Calendar}
                                    label={t('When (:timezone)', { timezone: event.timezone })}
                                    value={formatEventSchedule(event.starts_at, event.ends_at, event.timezone, locale)}
                                />
                                <InfoItem icon={MapPin} label={t('Venue')} value={event.venue} />
                                <InfoItem
                                    icon={ShieldCheck}
                                    label={t('Organizer')}
                                    value={
                                        organizerProfile ? (
                                            <Link
                                                href={`/o/${organizerProfile.handle}`}
                                                className="text-brand-text hover:underline"
                                            >
                                                {event.organizer_name}
                                            </Link>
                                        ) : (
                                            event.organizer_name
                                        )
                                    }
                                />
                            </div>
                        </div>
                    </Card>

                    {capacityInfo.hasHiddenTiers && event.published && (
                        <Card variant="inset" padding="sm">
                            <form onSubmit={handleUnlockSubmit} className="space-y-2">
                                <div className="flex items-center gap-1.5 text-xs font-medium text-ink-secondary">
                                    <KeyRound aria-hidden="true" className="h-3.5 w-3.5 text-brand-text" />
                                    <span>{t('Have an access code?')}</span>
                                </div>
                                <div className="flex items-center gap-2">
                                    <Input
                                        name="access_code_unlock"
                                        type="text"
                                        controlSize="sm"
                                        mono
                                        autoComplete="off"
                                        spellCheck={false}
                                        autoCapitalize="characters"
                                        maxLength={40}
                                        value={accessInput}
                                        onChange={(e) => setAccessInput(e.target.value.toUpperCase())}
                                        placeholder={t('Enter invite-only access code')}
                                    />
                                    <Button
                                        type="submit"
                                        variant="secondary"
                                        size="sm"
                                        disabled={unlockLoading || !accessInput.trim()}
                                    >
                                        {unlockLoading ? t('Checking...') : t('Unlock')}
                                    </Button>
                                </div>
                                {unlockFeedback && (
                                    <p
                                        className={cn(
                                            'text-xs',
                                            unlockFeedback.unlocked ? 'text-brand-text' : 'text-danger-soft',
                                        )}
                                    >
                                        {unlockFeedback.message}
                                    </p>
                                )}
                            </form>
                        </Card>
                    )}

                    <div className="space-y-3" role="group" aria-labelledby="ticket-tier-heading">
                        <SectionLabel id="ticket-tier-heading">{t('Select Ticket Tier')}</SectionLabel>

                        {capacityInfo.maxCapacity !== null &&
                            capacityInfo.sharedRemaining !== null &&
                            capacityInfo.sharedRemaining > 0 && (
                                <Banner tone="neutral" className="text-xs">
                                    {t(
                                        'Shared venue capacity: tickets across all tiers draw from a combined limit of :max seats (:remaining remaining).',
                                        {
                                            max: capacityInfo.maxCapacity,
                                            remaining: capacityInfo.sharedRemaining,
                                        },
                                    )}
                                </Banner>
                            )}

                        {allVisibleTiers.length === 0 ? (
                            <Card variant="inset" padding="md" className="text-center">
                                <Lock aria-hidden="true" className="mx-auto h-5 w-5 text-ink-subtle" />
                                <p className="mt-2 text-sm font-medium text-ink">
                                    {capacityInfo.hasHiddenTiers
                                        ? t('Invite-only ticket tiers')
                                        : t('No ticket tiers are currently listed.')}
                                </p>
                                <p className="mt-1 text-xs text-ink-muted">
                                    {capacityInfo.hasHiddenTiers
                                        ? t('Enter your access code above to reveal available passes.')
                                        : t('Check back soon for ticket availability.')}
                                </p>
                            </Card>
                        ) : (
                            allVisibleTiers.map((tier) => {
                                const selected = selectedTier?.id === tier.id;
                                const status = getTierStatus(tier);
                                const unavailable = status !== 'on_sale';

                                return (
                                    <button
                                        key={tier.id}
                                        type="button"
                                        aria-pressed={selected}
                                        disabled={unavailable}
                                        onClick={() => handleTierSelect(tier)}
                                        className={cn(
                                            'w-full cursor-pointer rounded-2xl border p-4 text-left transition-all',
                                            'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas',
                                            unavailable
                                                ? 'cursor-not-allowed border-line/60 bg-surface/40 opacity-60'
                                                : selected
                                                  ? 'border-brand bg-brand/10 ring-1 ring-brand/40'
                                                  : 'border-line bg-surface hover:border-line-strong',
                                        )}
                                    >
                                        <div className="flex items-start justify-between gap-4">
                                            <div className="min-w-0">
                                                <div className="flex flex-wrap items-center gap-2">
                                                    <span className="font-semibold text-ink">{tier.name}</span>
                                                    {tier.is_hidden && (
                                                        <Badge tone="warning">
                                                            <Lock className="mr-1 h-2.5 w-2.5" />
                                                            {t('Invite-Only')}
                                                        </Badge>
                                                    )}
                                                    {status === 'scheduled' && (
                                                        <Badge tone="info">{t('Starts Soon')}</Badge>
                                                    )}
                                                    {status === 'ended' && (
                                                        <Badge tone="neutral">{t('Sales Ended')}</Badge>
                                                    )}
                                                    {status === 'sold_out' && (
                                                        <Badge tone="danger">{t('Sold Out')}</Badge>
                                                    )}
                                                    {selected && !unavailable && (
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
                                                    {status === 'sold_out'
                                                        ? t('SOLD OUT')
                                                        : status === 'scheduled' && tier.sales_start_at
                                                          ? t('Opens :date', {
                                                                date: formatEventDate(
                                                                    tier.sales_start_at,
                                                                    locale,
                                                                    event.timezone,
                                                                ),
                                                            })
                                                          : status === 'ended' && tier.sales_end_at
                                                            ? t('Ended :date', {
                                                                  date: formatEventDate(
                                                                      tier.sales_end_at,
                                                                      locale,
                                                                      event.timezone,
                                                                  ),
                                                              })
                                                            : t(':remaining of :capacity left · max :max/order', {
                                                                  remaining: tier.remaining,
                                                                  capacity: tier.capacity,
                                                                  max: tier.max_per_order,
                                                              })}
                                                </p>
                                                {status === 'on_sale' && tier.sales_end_at && (
                                                    <p className="mt-1 flex items-center gap-1 text-[11px] text-ink-muted">
                                                        <CalendarClock aria-hidden="true" className="h-3 w-3" />
                                                        <span>
                                                            {t('Ends :date', {
                                                                date: formatEventDate(
                                                                    tier.sales_end_at,
                                                                    locale,
                                                                    event.timezone,
                                                                ),
                                                            })}
                                                        </span>
                                                    </p>
                                                )}
                                            </div>

                                            <div className="text-right font-mono text-lg font-semibold text-brand-text tabular-nums">
                                                {formatMoney(tier.price_sen, event.currency, locale, t('FREE'))}
                                            </div>
                                        </div>
                                    </button>
                                );
                            })
                        )}
                    </div>

                    {seriesEvents.length > 0 && (
                        <Card padding="md" className="p-5">
                            <div className="flex items-center gap-2">
                                <Repeat aria-hidden="true" className="h-4 w-4 text-brand-text" />
                                <SectionLabel>{t('More Dates in This Series')}</SectionLabel>
                            </div>
                            <div className="mt-3 divide-y divide-line/80">
                                {seriesEvents.map((item) => (
                                    <Link
                                        key={item.id}
                                        href={`/events/${item.slug}`}
                                        className="flex flex-wrap items-center justify-between gap-2 py-2.5 text-xs transition-colors hover:text-brand-text"
                                    >
                                        <div className="min-w-0">
                                            <div className="font-medium text-ink">
                                                {formatEventSchedule(
                                                    item.starts_at,
                                                    item.ends_at,
                                                    item.timezone,
                                                    locale,
                                                )}
                                            </div>
                                            <div className="mt-0.5 text-ink-muted">
                                                {item.venue} · {item.city}
                                            </div>
                                        </div>
                                        <span className="shrink-0 font-mono text-[11px] text-brand-text">
                                            {t('View Date →')}
                                        </span>
                                    </Link>
                                ))}
                            </div>
                        </Card>
                    )}
                </div>

                <div className="lg:col-span-2">
                    <Card variant="elevated" padding="md" className="sticky top-24">
                        {isInviteOnlyWaiting ? (
                            <div className="space-y-3">
                                <div className="flex items-center gap-2 text-ink">
                                    <KeyRound aria-hidden="true" className="h-5 w-5 text-brand-text" />
                                    <h2 className="text-lg font-semibold">{t('Invite-Only Access')}</h2>
                                </div>
                                <p className="text-xs leading-relaxed text-ink-muted">
                                    {t(
                                        'Ticket registration for this event requires an access code. Enter your code on the left to unlock available tiers and complete checkout.',
                                    )}
                                </p>
                            </div>
                        ) : showSalesOpenSoon ? (
                            <div className="space-y-3">
                                <div className="flex items-center justify-between gap-2">
                                    <div className="flex items-center gap-2 text-ink">
                                        <CalendarClock aria-hidden="true" className="h-5 w-5 text-brand-text" />
                                        <h2 className="text-lg font-semibold">{t('Sales Open Soon')}</h2>
                                    </div>
                                    <Badge tone="info">{t('Starts Soon')}</Badge>
                                </div>
                                <p className="text-xs leading-relaxed text-ink-muted">
                                    {earliestStartAt
                                        ? t('Ticket sales open on :date (:timezone).', {
                                              date: formatEventDate(earliestStartAt, locale, event.timezone),
                                              timezone: event.timezone,
                                          })
                                        : t('Ticket sales have not opened yet. Check back soon.')}
                                </p>
                            </div>
                        ) : allEnded ? (
                            <div className="space-y-3">
                                <div className="flex items-center justify-between gap-2">
                                    <div className="flex items-center gap-2 text-ink">
                                        <CalendarClock aria-hidden="true" className="h-5 w-5 text-ink-subtle" />
                                        <h2 className="text-lg font-semibold">{t('Ticket Sales Closed')}</h2>
                                    </div>
                                    <Badge tone="neutral">{t('Ended')}</Badge>
                                </div>
                                <p className="text-xs leading-relaxed text-ink-muted">
                                    {t('The sales window for all listed ticket tiers has ended.')}
                                </p>
                            </div>
                        ) : isCompletelySoldOut ? (
                            <form onSubmit={handleWaitlistSubmit}>
                                <div className="flex items-center justify-between gap-2">
                                    <div className="flex items-center gap-2 text-ink">
                                        <Bell aria-hidden="true" className="h-5 w-5 text-brand-text" />
                                        <h2 className="text-lg font-semibold">{t('Join Waitlist')}</h2>
                                    </div>
                                    <Badge tone="danger" mono>
                                        {t('Sold Out')}
                                    </Badge>
                                </div>
                                <p className="mt-1 text-xs text-ink-muted">
                                    {t(
                                        "All tickets are currently claimed. Leave your details and we'll email you the moment seats reopen.",
                                    )}
                                </p>

                                {event.published ? (
                                    <>
                                        <div className="mt-5 space-y-4">
                                            <Field
                                                id="waitlist-name"
                                                label={t('Full Name')}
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
                                                label={t('Email Address')}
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

                                            {publicWaitlistTiers.length > 1 && (
                                                <Field
                                                    label={t('Preferred Tier (optional)')}
                                                    error={waitlistForm.errors.ticket_tier_id}
                                                >
                                                    <Select
                                                        value={waitlistForm.data.ticket_tier_id}
                                                        invalid={Boolean(waitlistForm.errors.ticket_tier_id)}
                                                        onChange={(e) =>
                                                            waitlistForm.setData('ticket_tier_id', e.target.value)
                                                        }
                                                    >
                                                        <option value="">{t('Any tier')}</option>
                                                        {publicWaitlistTiers.map((tier) => (
                                                            <option key={tier.id} value={String(tier.id)}>
                                                                {tier.name} (
                                                                {formatMoney(
                                                                    tier.price_sen,
                                                                    event.currency,
                                                                    locale,
                                                                    t('FREE'),
                                                                )}
                                                                )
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
                                            <span>
                                                {waitlistForm.processing ? t('Joining...') : t('Join Waitlist')}
                                            </span>
                                        </Button>
                                    </>
                                ) : (
                                    <Banner tone="warning" className="mt-5">
                                        {t('Waitlist signups open once this draft event is published.')}
                                    </Banner>
                                )}
                            </form>
                        ) : (
                            <form onSubmit={handleSubmit}>
                                <div className="flex items-center gap-2 text-ink">
                                    <Ticket aria-hidden="true" className="h-5 w-5 text-brand-text" />
                                    <h2 className="text-lg font-semibold">
                                        {totalSen === 0 ? t('Claim Free Pass') : t('Reserve Tickets')}
                                    </h2>
                                </div>
                                <p className="mt-1 text-xs text-ink-muted">
                                    {totalSen === 0
                                        ? t('No account needed — get your HMAC-signed QR pass immediately.')
                                        : t('Seats lock atomically with a 10-minute Durable Workflow hold.')}
                                </p>

                                {formErrors.access_code && (
                                    <Banner tone="danger" role="alert" className="mt-4">
                                        {formErrors.access_code}
                                    </Banner>
                                )}

                                <div className="mt-5 space-y-4">
                                    <Field
                                        id="checkout-buyer-name"
                                        label={t('Full Name (printed on QR pass)')}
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

                                    <Field
                                        id="checkout-buyer-email"
                                        label={t('Email Address')}
                                        error={errors.buyer_email}
                                    >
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
                                        label={t('Quantity')}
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
                                            label={t('Promo Code (Optional)')}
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
                                                        <span>{t('Remove')}</span>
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
                                                        <span>{promoLoading ? t('Checking...') : t('Apply')}</span>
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

                                    {addons.length > 0 && (
                                        <div className="space-y-2.5 border-t border-line pt-4">
                                            <div className="text-xs font-medium text-ink-secondary">
                                                {t('Optional Add-Ons')}
                                            </div>
                                            <div className="space-y-2">
                                                {addons.map((addon) => {
                                                    const currentQty = data.addons[String(addon.id)] ?? 0;
                                                    const maxAddonQty =
                                                        addon.capacity === null
                                                            ? addon.max_per_order
                                                            : Math.max(
                                                                  0,
                                                                  Math.min(addon.max_per_order, addon.remaining ?? 0),
                                                              );
                                                    const soldOut = addon.capacity !== null && maxAddonQty <= 0;
                                                    const errMsg = formErrors[`addons.${addon.id}`];

                                                    return (
                                                        <div
                                                            key={addon.id}
                                                            className="rounded-xl border border-line bg-surface-inset p-3"
                                                        >
                                                            <div className="flex items-start justify-between gap-3">
                                                                <div className="min-w-0 flex-1">
                                                                    <div className="flex flex-wrap items-center gap-2">
                                                                        <span className="text-xs font-medium text-ink">
                                                                            {addon.name}
                                                                        </span>
                                                                        <span className="font-mono text-xs font-semibold text-brand-text tabular-nums">
                                                                            {addon.price_sen === 0
                                                                                ? t('Free')
                                                                                : formatMoney(
                                                                                      addon.price_sen,
                                                                                      event.currency,
                                                                                      locale,
                                                                                      t('FREE'),
                                                                                  )}
                                                                        </span>
                                                                        {soldOut && (
                                                                            <Badge tone="danger" size="sm">
                                                                                {t('Sold Out')}
                                                                            </Badge>
                                                                        )}
                                                                    </div>
                                                                    {addon.description && (
                                                                        <p className="mt-0.5 text-[11px] text-ink-muted">
                                                                            {addon.description}
                                                                        </p>
                                                                    )}
                                                                    {addon.capacity !== null && !soldOut && (
                                                                        <p className="mt-0.5 font-mono text-[11px] text-ink-subtle tabular-nums">
                                                                            {t(':remaining left', {
                                                                                remaining: addon.remaining ?? 0,
                                                                            })}
                                                                        </p>
                                                                    )}
                                                                </div>
                                                                <div className="flex shrink-0 items-center gap-1.5">
                                                                    <Button
                                                                        type="button"
                                                                        variant="subtle"
                                                                        size="xs"
                                                                        disabled={currentQty <= 0}
                                                                        aria-label={t('Remove one :name', {
                                                                            name: addon.name,
                                                                        })}
                                                                        onClick={() =>
                                                                            setAddonQuantity(addon.id, currentQty - 1)
                                                                        }
                                                                    >
                                                                        −
                                                                    </Button>
                                                                    <span className="w-6 text-center font-mono text-xs font-semibold text-ink tabular-nums">
                                                                        {currentQty}
                                                                    </span>
                                                                    <Button
                                                                        type="button"
                                                                        variant="secondary"
                                                                        size="xs"
                                                                        disabled={soldOut || currentQty >= maxAddonQty}
                                                                        aria-label={t('Add one :name', {
                                                                            name: addon.name,
                                                                        })}
                                                                        onClick={() =>
                                                                            setAddonQuantity(addon.id, currentQty + 1)
                                                                        }
                                                                    >
                                                                        +
                                                                    </Button>
                                                                </div>
                                                            </div>
                                                            {errMsg && (
                                                                <p className="mt-1.5 text-xs text-danger-soft">
                                                                    {errMsg}
                                                                </p>
                                                            )}
                                                        </div>
                                                    );
                                                })}
                                            </div>
                                            {formErrors.addons && (
                                                <p className="text-xs text-danger-soft">{formErrors.addons}</p>
                                            )}
                                        </div>
                                    )}
                                </div>

                                <Card variant="inset" padding="sm" className="mt-6">
                                    <div className="flex items-center justify-between text-xs text-ink-muted">
                                        <span>
                                            {selectedTier?.name ?? t('Ticket')} × {data.quantity}
                                        </span>
                                        <span className="font-mono tabular-nums">
                                            {formatMoney(subtotalSen, event.currency, locale, t('FREE'))}
                                        </span>
                                    </div>
                                    {appliedPromoCode && appliedDiscountSen > 0 && (
                                        <div className="mt-2 flex items-center justify-between text-xs text-brand-text">
                                            <span className="font-mono">
                                                {t('Promo (:code)', { code: appliedPromoCode })}
                                            </span>
                                            <span className="font-mono tabular-nums">
                                                −{formatMoney(appliedDiscountSen, event.currency, locale, t('FREE'))}
                                            </span>
                                        </div>
                                    )}
                                    {addonsTotalSen > 0 && (
                                        <div className="mt-2 flex items-center justify-between text-xs text-ink-muted">
                                            <span>{t('Add-Ons')}</span>
                                            <span className="font-mono tabular-nums">
                                                {formatMoney(addonsTotalSen, event.currency, locale, t('FREE'))}
                                            </span>
                                        </div>
                                    )}
                                    {taxSen > 0 && (
                                        <div className="mt-2 flex items-center justify-between text-xs text-ink-muted">
                                            <span>
                                                {event.tax_inclusive
                                                    ? t(':label (:rate%, included)', {
                                                          label: event.tax_label || 'Tax',
                                                          rate: formatTaxPct(event.tax_rate_bps ?? 0),
                                                      })
                                                    : t(':label (:rate%)', {
                                                          label: event.tax_label || 'Tax',
                                                          rate: formatTaxPct(event.tax_rate_bps ?? 0),
                                                      })}
                                            </span>
                                            <span className="font-mono tabular-nums">
                                                {formatMoney(taxSen, event.currency, locale, t('FREE'))}
                                            </span>
                                        </div>
                                    )}
                                    <div className="mt-2 flex items-center justify-between text-xs text-ink-subtle">
                                        <span>{t('Platform Fee')}</span>
                                        <span className="font-mono text-brand-text tabular-nums">0%</span>
                                    </div>
                                    <div className="mt-3 flex items-center justify-between border-t border-line pt-3">
                                        <span className="text-sm font-medium text-ink">{t('Total')}</span>
                                        <span className="font-mono text-xl font-semibold text-ink tabular-nums">
                                            {formatMoney(totalSen, event.currency, locale, t('FREE'))}
                                        </span>
                                    </div>
                                </Card>

                                <Button
                                    type="submit"
                                    size="lg"
                                    fullWidth
                                    disabled={processing || !selectedTier || selectedTierStatus !== 'on_sale'}
                                    className="mt-5"
                                >
                                    {!selectedTier || selectedTierStatus === 'sold_out'
                                        ? t('Sold Out')
                                        : selectedTierStatus === 'scheduled'
                                          ? t('Sales Open Soon')
                                          : selectedTierStatus === 'ended'
                                            ? t('Sales Ended')
                                            : processing
                                              ? t('Locking seats...')
                                              : totalSen === 0
                                                ? t('Claim Free QR Tickets')
                                                : t('Hold Tickets for 10 Minutes')}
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
    value: ReactNode;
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
