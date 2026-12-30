import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import {
    Copy,
    CreditCard,
    Download,
    ExternalLink,
    KeyRound,
    Pencil,
    Plus,
    QrCode,
    Settings,
    ShieldCheck,
    SlidersHorizontal,
    Trash2,
    Upload,
    UserCog,
} from 'lucide-react';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import {
    Badge,
    Banner,
    Button,
    ButtonAnchor,
    ButtonLink,
    Card,
    EmptyState,
    Field,
    FileInput,
    Input,
    SectionLabel,
    Select,
    StatCard,
    Textarea,
} from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { formatEventSchedule, formatMoney, type SharedPageProps } from '../../types/ticketing';

interface OrganizerEventRow {
    id: number;
    title: string;
    slug: string;
    city: string;
    venue: string;
    starts_at: string;
    ends_at: string | null;
    timezone: string;
    currency: string;
    is_free: boolean;
    payment_provider: string;
    published: boolean;
    total_capacity: number;
    total_remaining: number;
    tickets_issued: number;
    tickets_checked_in: number;
    pending_orders: number;
    needs_refund_orders: number;
    revenue_sen: number;
    member_role?: 'owner' | 'manager' | 'finance' | 'checkin';
}

interface CurrencyRevenue {
    currency: string;
    amount_sen: number;
}

interface HubOrganizerRow {
    id: number;
    name: string;
    email: string;
    organizer_handle: string | null;
    is_approved_organizer: boolean;
    events_count: number;
    created_at: string;
}

interface Props {
    events: OrganizerEventRow[];
    portfolioCsvUrl?: string;
    summary: {
        revenueSen: number;
        revenueByCurrency: CurrencyRevenue[];
        ticketsIssued: number;
        ticketsCheckedIn: number;
    };
    hubModeration?: {
        required: boolean;
        canPublishEvents: boolean;
        isApprovedOrganizer: boolean;
        organizerHandle: string | null;
        organizers: HubOrganizerRow[];
    };
    paymentSettings: {
        defaultProvider: string;
        paymentInstructions: string | null;
        paymentQrUrl: string | null;
        hasGatewaySecret: boolean;
        hasStripeSecretKey: boolean;
        hasStripeWebhookSecret: boolean;
        hasGlobalStripeConfig: boolean;
        hasToyyibpaySecretKey?: boolean;
        toyyibpayCategoryCode?: string | null;
        toyyibpaySandbox?: boolean;
        hasGlobalToyyibpayConfig?: boolean;
        hasBillplzApiKey?: boolean;
        billplzCollectionId?: string | null;
        hasBillplzXSignatureKey?: boolean;
        billplzSandbox?: boolean;
        hasGlobalBillplzConfig?: boolean;
        hasHitpayApiKey?: boolean;
        hasHitpayWebhookSalt?: boolean;
        hitpaySandbox?: boolean;
        hasGlobalHitpayConfig?: boolean;
        webhookBaseUrl: string;
        stripeWebhookUrl: string;
        toyyibpayWebhookUrl?: string;
        billplzWebhookUrl?: string;
        hitpayWebhookUrl?: string;
    };
}

export default function Index({
    events,
    portfolioCsvUrl = '/dashboard/reports/events.csv',
    summary,
    hubModeration,
    paymentSettings,
}: Props) {
    const { props } = usePage<SharedPageProps>();
    const site = props.site;
    const defaultCurrency = site?.defaultCurrency ?? 'MYR';
    const defaultLocale = site?.defaultLocale ?? 'en-MY';
    const isAdmin = Boolean(props.auth?.user?.is_admin);
    const [busyOrganizerId, setBusyOrganizerId] = useState<number | null>(null);

    const { data, setData, put, processing, errors } = useForm({
        default_payment_provider: paymentSettings.defaultProvider || 'manual_qr',
        payment_instructions: paymentSettings.paymentInstructions ?? '',
        payment_gateway_secret: '',
        clear_gateway_secret: false,
        stripe_secret_key: '',
        clear_stripe_secret_key: false,
        stripe_webhook_secret: '',
        clear_stripe_webhook_secret: false,
        toyyibpay_secret_key: '',
        clear_toyyibpay_secret_key: false,
        toyyibpay_category_code: paymentSettings.toyyibpayCategoryCode ?? '',
        toyyibpay_sandbox: Boolean(paymentSettings.toyyibpaySandbox),
        billplz_api_key: '',
        clear_billplz_api_key: false,
        billplz_collection_id: paymentSettings.billplzCollectionId ?? '',
        billplz_x_signature_key: '',
        clear_billplz_x_signature_key: false,
        billplz_sandbox: Boolean(paymentSettings.billplzSandbox),
        hitpay_api_key: '',
        clear_hitpay_api_key: false,
        hitpay_webhook_salt: '',
        clear_hitpay_webhook_salt: false,
        hitpay_sandbox: Boolean(paymentSettings.hitpaySandbox),
    });

    const [showStripeSettings, setShowStripeSettings] = useState(
        paymentSettings.defaultProvider === 'stripe' ||
            paymentSettings.hasStripeSecretKey ||
            paymentSettings.hasStripeWebhookSecret,
    );
    const isStripeSelected = data.default_payment_provider === 'stripe';
    const stripePanelVisible = isStripeSelected || showStripeSettings;

    const [showToyyibpaySettings, setShowToyyibpaySettings] = useState(
        paymentSettings.defaultProvider === 'toyyibpay' ||
            Boolean(paymentSettings.hasToyyibpaySecretKey) ||
            Boolean(paymentSettings.toyyibpayCategoryCode),
    );
    const isToyyibpaySelected = data.default_payment_provider === 'toyyibpay';
    const toyyibpayPanelVisible = isToyyibpaySelected || showToyyibpaySettings;

    const [showBillplzSettings, setShowBillplzSettings] = useState(
        paymentSettings.defaultProvider === 'billplz' ||
            Boolean(paymentSettings.hasBillplzApiKey) ||
            Boolean(paymentSettings.billplzCollectionId) ||
            Boolean(paymentSettings.hasBillplzXSignatureKey),
    );
    const isBillplzSelected = data.default_payment_provider === 'billplz';
    const billplzPanelVisible = isBillplzSelected || showBillplzSettings;

    const [showHitpaySettings, setShowHitpaySettings] = useState(
        paymentSettings.defaultProvider === 'hitpay' ||
            Boolean(paymentSettings.hasHitpayApiKey) ||
            Boolean(paymentSettings.hasHitpayWebhookSalt),
    );
    const isHitpaySelected = data.default_payment_provider === 'hitpay';
    const hitpayPanelVisible = isHitpaySelected || showHitpaySettings;

    const qrInputRef = useRef<HTMLInputElement | null>(null);
    const qrForm = useForm<{ payment_qr: File | null }>({
        payment_qr: null,
    });
    const removeQrForm = useForm({});
    const [qrPreviewUrl, setQrPreviewUrl] = useState<string | null>(null);

    useEffect(() => {
        if (!qrForm.data.payment_qr) {
            setQrPreviewUrl(null);
            return;
        }
        const objectUrl = URL.createObjectURL(qrForm.data.payment_qr);
        setQrPreviewUrl(objectUrl);
        return () => URL.revokeObjectURL(objectUrl);
    }, [qrForm.data.payment_qr]);

    function savePaymentSettings(e: FormEvent) {
        e.preventDefault();
        put('/dashboard/payment-settings', {
            preserveScroll: true,
            onSuccess: () =>
                setData((current) => ({
                    ...current,
                    payment_gateway_secret: '',
                    clear_gateway_secret: false,
                    stripe_secret_key: '',
                    clear_stripe_secret_key: false,
                    stripe_webhook_secret: '',
                    clear_stripe_webhook_secret: false,
                    toyyibpay_secret_key: '',
                    clear_toyyibpay_secret_key: false,
                    billplz_api_key: '',
                    clear_billplz_api_key: false,
                    billplz_x_signature_key: '',
                    clear_billplz_x_signature_key: false,
                    hitpay_api_key: '',
                    clear_hitpay_api_key: false,
                    hitpay_webhook_salt: '',
                    clear_hitpay_webhook_salt: false,
                })),
        });
    }

    function uploadDefaultQr(e: FormEvent) {
        e.preventDefault();
        if (!qrForm.data.payment_qr) {
            return;
        }
        qrForm.post('/dashboard/payment-settings/qr', {
            preserveScroll: true,
            onSuccess: () => {
                qrForm.reset();
                if (qrInputRef.current) {
                    qrInputRef.current.value = '';
                }
            },
        });
    }

    function removeDefaultQr() {
        removeQrForm.delete('/dashboard/payment-settings/qr', {
            preserveScroll: true,
        });
    }

    function duplicateEvent(slug: string) {
        router.post(`/dashboard/events/${slug}/duplicate`);
    }

    function updateOrganizerApproval(organizerId: number, approved: boolean) {
        setBusyOrganizerId(organizerId);
        router.post(
            `/dashboard/admin/organizers/${organizerId}/approval`,
            { approved },
            {
                preserveScroll: true,
                onFinish: () => setBusyOrganizerId(null),
            },
        );
    }

    const showModerationCard =
        isAdmin &&
        hubModeration &&
        (hubModeration.required || hubModeration.organizers.some((item) => !item.is_approved_organizer));

    return (
        <AppLayout>
            <Head title={`Organizer Dashboard — ${site?.name ?? 'TicketRS'}`} />

            <div className="flex flex-wrap items-end justify-between gap-4">
                <div>
                    <h1 className="text-2xl font-semibold tracking-tight text-ink">Organizer Dashboard</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        Manage your events, approve manual QR transfers, export attendees, and share volunteer
                        door-scanner links.
                    </p>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                    <ButtonAnchor href={portfolioCsvUrl} variant="secondary" size="sm">
                        <Download className="h-4 w-4" />
                        <span>Export Events Report</span>
                    </ButtonAnchor>
                    {hubModeration?.organizerHandle && hubModeration.canPublishEvents && (
                        <ButtonLink href={`/o/${hubModeration.organizerHandle}`} variant="secondary" size="md">
                            <ExternalLink className="h-4 w-4" />
                            <span>Public Profile</span>
                        </ButtonLink>
                    )}
                    <ButtonLink href="/dashboard/account" variant="secondary" size="md">
                        <UserCog className="h-4 w-4" />
                        <span>Account</span>
                    </ButtonLink>
                    <ButtonLink href="/events/create" variant="primary" size="md">
                        <Plus className="h-4 w-4" />
                        <span>New Event</span>
                    </ButtonLink>
                </div>
            </div>

            {hubModeration && !hubModeration.canPublishEvents && (
                <Banner tone="warning" className="mt-5 p-4">
                    Your organizer account is pending admin approval. You can prepare and preview draft events now —
                    public listings and your <code>/o/handle</code> page unlock once approved.
                </Banner>
            )}

            <div className="mt-6 grid grid-cols-1 gap-3 sm:grid-cols-3">
                <StatCard
                    label="Collected Revenue"
                    value={
                        summary.revenueByCurrency.length === 0
                            ? formatMoney(0, defaultCurrency, defaultLocale)
                            : summary.revenueByCurrency
                                  .map((entry) => formatMoney(entry.amount_sen, entry.currency, defaultLocale))
                                  .join(' + ')
                    }
                    accent
                />
                <StatCard label="QR Tickets Issued" value={String(summary.ticketsIssued)} />
                <StatCard label="Checked In at Door" value={String(summary.ticketsCheckedIn)} />
            </div>

            {showModerationCard && hubModeration && (
                <Card padding="md" className="mt-6 p-5">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                            <ShieldCheck aria-hidden="true" className="h-4 w-4 text-brand-text" />
                            <SectionLabel>Hub Organizer Approvals ({hubModeration.organizers.length})</SectionLabel>
                        </div>
                        <Badge tone={hubModeration.required ? 'warning' : 'neutral'}>
                            {hubModeration.required ? 'Approval Required' : 'Open Publishing'}
                        </Badge>
                    </div>
                    {hubModeration.organizers.length === 0 ? (
                        <p className="mt-3 text-xs text-ink-muted">No non-admin organizer accounts registered yet.</p>
                    ) : (
                        <div className="mt-4 divide-y divide-line/80 rounded-2xl border border-line bg-surface-inset px-3">
                            {hubModeration.organizers.map((account) => {
                                const busy = busyOrganizerId === account.id;
                                return (
                                    <div
                                        key={account.id}
                                        className="flex flex-wrap items-center justify-between gap-3 py-3 text-xs"
                                    >
                                        <div className="min-w-0 flex-1">
                                            <div className="flex flex-wrap items-center gap-2">
                                                <span className="font-semibold text-ink">{account.name}</span>
                                                {account.organizer_handle && (
                                                    <Badge tone="neutral" mono>
                                                        @{account.organizer_handle}
                                                    </Badge>
                                                )}
                                                <Badge tone={account.is_approved_organizer ? 'success' : 'warning'}>
                                                    {account.is_approved_organizer ? 'Approved' : 'Pending'}
                                                </Badge>
                                            </div>
                                            <div className="mt-0.5 font-mono text-[11px] text-ink-muted">
                                                {account.email} · {account.events_count} event(s)
                                            </div>
                                        </div>
                                        <Button
                                            type="button"
                                            variant={account.is_approved_organizer ? 'danger-ghost' : 'secondary'}
                                            size="xs"
                                            disabled={busy}
                                            onClick={() =>
                                                updateOrganizerApproval(account.id, !account.is_approved_organizer)
                                            }
                                        >
                                            {account.is_approved_organizer ? 'Revoke' : 'Approve'}
                                        </Button>
                                    </div>
                                );
                            })}
                        </div>
                    )}
                </Card>
            )}

            <div className="mt-8 grid gap-8 lg:grid-cols-3">
                <section className="space-y-4 lg:col-span-2">
                    <SectionLabel>Your Events ({events.length})</SectionLabel>

                    {events.length === 0 ? (
                        <EmptyState
                            title="No events created yet"
                            description="Publish your first free RSVP or paid ticketed event to start issuing signed QR passes."
                            action={
                                <ButtonLink href="/events/create" variant="primary" size="sm">
                                    Create Your First Event
                                </ButtonLink>
                            }
                        />
                    ) : (
                        <div className="space-y-3">
                            {events.map((event) => {
                                const memberRole = event.member_role ?? 'owner';
                                const isCheckinOnly = memberRole === 'checkin';
                                const canManageEvent = memberRole === 'owner' || memberRole === 'manager';
                                const roleLabel =
                                    memberRole === 'manager'
                                        ? 'Manager'
                                        : memberRole === 'finance'
                                          ? 'Finance'
                                          : 'Check-in Staff';
                                return (
                                    <Card key={event.id} interactive padding="md" className="p-5">
                                        <div className="flex flex-wrap items-start justify-between gap-3">
                                            <div>
                                                <div className="flex flex-wrap items-center gap-2">
                                                    <Link
                                                        href={
                                                            isCheckinOnly
                                                                ? `/events/${event.slug}/scanner`
                                                                : `/dashboard/events/${event.slug}`
                                                        }
                                                        className="text-base font-semibold text-ink transition-colors hover:text-brand-text"
                                                    >
                                                        {event.title}
                                                    </Link>
                                                    {memberRole !== 'owner' && (
                                                        <Badge tone={memberRole === 'manager' ? 'brand' : 'info'}>
                                                            {roleLabel}
                                                        </Badge>
                                                    )}
                                                    {!event.published && <Badge tone="warning">Draft</Badge>}
                                                    <Badge tone={event.is_free ? 'info' : 'brand'}>
                                                        {event.is_free ? 'Free RSVP' : event.payment_provider}
                                                    </Badge>
                                                    {event.pending_orders > 0 && (
                                                        <Badge tone="warning" mono>
                                                            {event.pending_orders} pending
                                                        </Badge>
                                                    )}
                                                    {event.needs_refund_orders > 0 && (
                                                        <Badge tone="danger" mono>
                                                            {event.needs_refund_orders} refund needed
                                                        </Badge>
                                                    )}
                                                </div>
                                                <p className="mt-1 text-xs text-ink-muted">
                                                    {formatEventSchedule(
                                                        event.starts_at,
                                                        event.ends_at,
                                                        event.timezone,
                                                        defaultLocale,
                                                    )}{' '}
                                                    · {event.venue}, {event.city}
                                                </p>
                                            </div>

                                            {!isCheckinOnly && (
                                                <div className="text-right font-mono text-sm font-semibold text-ink tabular-nums">
                                                    {event.is_free
                                                        ? `${event.tickets_issued} RSVPs`
                                                        : formatMoney(event.revenue_sen, event.currency, defaultLocale)}
                                                </div>
                                            )}
                                        </div>

                                        <div className="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-line/80 pt-3.5 text-xs">
                                            <span className="font-mono text-ink-muted tabular-nums">
                                                Issued:{' '}
                                                <strong className="text-ink-secondary">{event.tickets_issued}</strong> ·
                                                Checked in:{' '}
                                                <strong className="text-brand-text">{event.tickets_checked_in}</strong>{' '}
                                                · Left: {event.total_remaining}/{event.total_capacity}
                                            </span>

                                            <div className="flex flex-wrap items-center gap-2">
                                                {!isCheckinOnly && (
                                                    <ButtonLink
                                                        href={`/dashboard/events/${event.slug}`}
                                                        variant="secondary"
                                                        size="sm"
                                                        className="font-semibold"
                                                    >
                                                        <SlidersHorizontal className="h-3.5 w-3.5" />
                                                        <span>Manage</span>
                                                    </ButtonLink>
                                                )}
                                                {canManageEvent && (
                                                    <ButtonLink
                                                        href={`/dashboard/events/${event.slug}/edit`}
                                                        variant="subtle"
                                                        size="sm"
                                                    >
                                                        <Pencil className="h-3.5 w-3.5" />
                                                        <span>Edit Event</span>
                                                    </ButtonLink>
                                                )}
                                                <ButtonLink
                                                    href={`/events/${event.slug}/scanner`}
                                                    variant={isCheckinOnly ? 'secondary' : 'brand-outline'}
                                                    size="sm"
                                                >
                                                    <QrCode className="h-3.5 w-3.5" />
                                                    <span>{isCheckinOnly ? 'Open Door Scanner' : 'Scanner'}</span>
                                                </ButtonLink>
                                                {canManageEvent && (
                                                    <Button
                                                        variant="subtle"
                                                        size="sm"
                                                        onClick={() => duplicateEvent(event.slug)}
                                                    >
                                                        <Copy className="h-3.5 w-3.5" />
                                                        <span>Duplicate</span>
                                                    </Button>
                                                )}
                                                <ButtonLink
                                                    href={`/events/${event.slug}`}
                                                    aria-label={`View public page for ${event.title}`}
                                                    variant="subtle"
                                                    size="icon"
                                                >
                                                    <ExternalLink aria-hidden="true" className="h-3.5 w-3.5" />
                                                </ButtonLink>
                                            </div>
                                        </div>
                                    </Card>
                                );
                            })}
                        </div>
                    )}
                </section>

                <aside className="space-y-4">
                    <Card padding="md" className="p-5">
                        <div className="flex items-center gap-2 text-ink">
                            <Settings className="h-4 w-4 text-brand-text" />
                            <h2 className="text-sm font-semibold">Default Payment Settings</h2>
                        </div>
                        <p className="mt-1 text-xs text-ink-muted">
                            Pre-fills new paid events. Gateway secrets are encrypted at rest with AES-256 via{' '}
                            <code className="font-mono text-brand-text">laravel::crypt</code>.
                        </p>

                        <form onSubmit={savePaymentSettings} className="mt-4 space-y-3.5">
                            <Field label="Default Payment Mode" error={errors.default_payment_provider}>
                                <Select
                                    controlSize="sm"
                                    value={data.default_payment_provider}
                                    invalid={Boolean(errors.default_payment_provider)}
                                    onChange={(e) => setData('default_payment_provider', e.target.value)}
                                >
                                    <option value="free">Free / RSVP Events</option>
                                    <option value="manual_qr">Manual QR / Bank Transfer (DuitNow, PayNow)</option>
                                    <option value="stripe">Stripe Checkout (Cards, FPX, GrabPay)</option>
                                    <option value="toyyibpay">ToyyibPay (FPX Online Banking)</option>
                                    <option value="billplz">Billplz (FPX, Cards &amp; E-Wallets)</option>
                                    <option value="hitpay">HitPay (PayNow, DuitNow, FPX &amp; GrabPay)</option>
                                    <option value="sandbox">Sandbox Demo</option>
                                </Select>
                            </Field>

                            <Field label="Buyer Transfer / QR Instructions">
                                <Textarea
                                    controlSize="sm"
                                    rows={3}
                                    value={data.payment_instructions}
                                    onChange={(e) => setData('payment_instructions', e.target.value)}
                                    placeholder="e.g. Scan DuitNow QR or transfer to Maybank 5140-xxxx-xxxx and include order code TK-XXXXXX."
                                />
                            </Field>

                            {!isStripeSelected && (
                                <Field
                                    label={
                                        <span className="inline-flex items-center gap-1">
                                            <KeyRound className="h-3.5 w-3.5 text-ink-muted" />
                                            <span>BYO Gateway API / Webhook Secret</span>
                                        </span>
                                    }
                                    hint="At least 32 random characters, e.g. from `openssl rand -hex 32`."
                                    error={errors.payment_gateway_secret}
                                    labelMeta={
                                        paymentSettings.hasGatewaySecret ? (
                                            <span className="inline-flex items-center gap-1 text-[11px] text-brand-text">
                                                <ShieldCheck className="h-3 w-3" /> Saved
                                            </span>
                                        ) : null
                                    }
                                >
                                    <Input
                                        controlSize="sm"
                                        type="password"
                                        autoComplete="off"
                                        spellCheck={false}
                                        autoCapitalize="none"
                                        invalid={Boolean(errors.payment_gateway_secret)}
                                        value={data.payment_gateway_secret}
                                        disabled={data.clear_gateway_secret}
                                        onChange={(e) => setData('payment_gateway_secret', e.target.value)}
                                        placeholder={
                                            paymentSettings.hasGatewaySecret
                                                ? '•••••••• (leave blank to keep)'
                                                : 'Optional API key / secret'
                                        }
                                    />
                                    {paymentSettings.hasGatewaySecret && (
                                        <label className="mt-1.5 inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-muted">
                                            <input
                                                type="checkbox"
                                                checked={data.clear_gateway_secret}
                                                onChange={(e) => setData('clear_gateway_secret', e.target.checked)}
                                                className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                                            />
                                            <span>Clear saved gateway secret</span>
                                        </label>
                                    )}
                                </Field>
                            )}

                            <div className="space-y-3 border-t border-line pt-3.5">
                                <div className="flex items-center justify-between gap-2">
                                    <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-ink">
                                        <CreditCard className="h-3.5 w-3.5 text-brand-text" />
                                        <span>Stripe Checkout Credentials</span>
                                    </span>
                                    {!isStripeSelected && (
                                        <Button
                                            variant="ghost"
                                            size="xs"
                                            onClick={() => setShowStripeSettings((open) => !open)}
                                        >
                                            {stripePanelVisible ? 'Hide' : 'Configure'}
                                        </Button>
                                    )}
                                </div>

                                {stripePanelVisible && (
                                    <div className="space-y-3">
                                        {!paymentSettings.hasStripeSecretKey &&
                                            paymentSettings.hasGlobalStripeConfig && (
                                                <p className="text-[11px] text-ink-muted">
                                                    Instance-wide{' '}
                                                    <code className="font-mono text-brand-text">STRIPE_SECRET_KEY</code>{' '}
                                                    fallback is active. Save your own keys below to route funds to your
                                                    Stripe account.
                                                </p>
                                            )}

                                        <Field
                                            label="Stripe Secret Key"
                                            hint="Starts with `sk_test_`, `sk_live_`, or `rk_`. Encrypted at rest."
                                            error={errors.stripe_secret_key}
                                            labelMeta={
                                                paymentSettings.hasStripeSecretKey ? (
                                                    <span className="inline-flex items-center gap-1 text-[11px] text-brand-text">
                                                        <ShieldCheck className="h-3 w-3" /> Saved
                                                    </span>
                                                ) : null
                                            }
                                        >
                                            <Input
                                                controlSize="sm"
                                                type="password"
                                                autoComplete="off"
                                                spellCheck={false}
                                                autoCapitalize="none"
                                                invalid={Boolean(errors.stripe_secret_key)}
                                                value={data.stripe_secret_key}
                                                disabled={data.clear_stripe_secret_key}
                                                onChange={(e) => setData('stripe_secret_key', e.target.value)}
                                                placeholder={
                                                    paymentSettings.hasStripeSecretKey
                                                        ? '•••••••• (leave blank to keep)'
                                                        : 'sk_test_... / sk_live_... / rk_...'
                                                }
                                            />
                                            {paymentSettings.hasStripeSecretKey && (
                                                <label className="mt-1.5 inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-muted">
                                                    <input
                                                        type="checkbox"
                                                        checked={data.clear_stripe_secret_key}
                                                        onChange={(e) =>
                                                            setData('clear_stripe_secret_key', e.target.checked)
                                                        }
                                                        className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                                                    />
                                                    <span>Clear saved Stripe secret key</span>
                                                </label>
                                            )}
                                        </Field>

                                        <Field
                                            label="Stripe Webhook Signing Secret"
                                            hint="Starts with `whsec_`. Verified via Stripe-Signature HMAC-SHA256."
                                            error={errors.stripe_webhook_secret}
                                            labelMeta={
                                                paymentSettings.hasStripeWebhookSecret ? (
                                                    <span className="inline-flex items-center gap-1 text-[11px] text-brand-text">
                                                        <ShieldCheck className="h-3 w-3" /> Saved
                                                    </span>
                                                ) : null
                                            }
                                        >
                                            <Input
                                                controlSize="sm"
                                                type="password"
                                                autoComplete="off"
                                                spellCheck={false}
                                                autoCapitalize="none"
                                                invalid={Boolean(errors.stripe_webhook_secret)}
                                                value={data.stripe_webhook_secret}
                                                disabled={data.clear_stripe_webhook_secret}
                                                onChange={(e) => setData('stripe_webhook_secret', e.target.value)}
                                                placeholder={
                                                    paymentSettings.hasStripeWebhookSecret
                                                        ? '•••••••• (leave blank to keep)'
                                                        : 'whsec_...'
                                                }
                                            />
                                            {paymentSettings.hasStripeWebhookSecret && (
                                                <label className="mt-1.5 inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-muted">
                                                    <input
                                                        type="checkbox"
                                                        checked={data.clear_stripe_webhook_secret}
                                                        onChange={(e) =>
                                                            setData('clear_stripe_webhook_secret', e.target.checked)
                                                        }
                                                        className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                                                    />
                                                    <span>Clear saved Stripe webhook secret</span>
                                                </label>
                                            )}
                                        </Field>
                                    </div>
                                )}
                            </div>

                            <div className="space-y-3 border-t border-line pt-3.5">
                                <div className="flex items-center justify-between gap-2">
                                    <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-ink">
                                        <CreditCard className="h-3.5 w-3.5 text-brand-text" />
                                        <span>ToyyibPay Credentials (MYR / FPX)</span>
                                    </span>
                                    {!isToyyibpaySelected && (
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="xs"
                                            onClick={() => setShowToyyibpaySettings((open) => !open)}
                                        >
                                            {toyyibpayPanelVisible ? 'Hide' : 'Configure'}
                                        </Button>
                                    )}
                                </div>

                                {toyyibpayPanelVisible && (
                                    <div className="space-y-3">
                                        {!paymentSettings.hasToyyibpaySecretKey &&
                                            paymentSettings.hasGlobalToyyibpayConfig && (
                                                <p className="text-[11px] text-ink-muted">
                                                    Instance-wide{' '}
                                                    <code className="font-mono text-brand-text">
                                                        TOYYIBPAY_SECRET_KEY
                                                    </code>{' '}
                                                    fallback is active. Save your own credentials below to route FPX
                                                    payouts to your account.
                                                </p>
                                            )}

                                        <Field
                                            label="ToyyibPay User Secret Key"
                                            hint="Encrypted at rest. Leave blank to keep existing key."
                                            error={errors.toyyibpay_secret_key}
                                            labelMeta={
                                                paymentSettings.hasToyyibpaySecretKey ? (
                                                    <span className="inline-flex items-center gap-1 text-[11px] text-brand-text">
                                                        <ShieldCheck className="h-3 w-3" /> Saved
                                                    </span>
                                                ) : null
                                            }
                                        >
                                            <Input
                                                controlSize="sm"
                                                type="password"
                                                autoComplete="off"
                                                spellCheck={false}
                                                autoCapitalize="none"
                                                value={data.toyyibpay_secret_key}
                                                disabled={data.clear_toyyibpay_secret_key}
                                                onChange={(e) => setData('toyyibpay_secret_key', e.target.value)}
                                                placeholder={
                                                    paymentSettings.hasToyyibpaySecretKey
                                                        ? '•••••••• (leave blank to keep)'
                                                        : 'ToyyibPay userSecretKey'
                                                }
                                            />
                                            {paymentSettings.hasToyyibpaySecretKey && (
                                                <label className="mt-1.5 inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-muted">
                                                    <input
                                                        type="checkbox"
                                                        checked={data.clear_toyyibpay_secret_key}
                                                        onChange={(e) =>
                                                            setData('clear_toyyibpay_secret_key', e.target.checked)
                                                        }
                                                        className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand"
                                                    />
                                                    <span>Clear saved ToyyibPay secret key</span>
                                                </label>
                                            )}
                                        </Field>

                                        <Field label="Category Code" error={errors.toyyibpay_category_code}>
                                            <Input
                                                controlSize="sm"
                                                type="text"
                                                mono
                                                autoComplete="off"
                                                value={data.toyyibpay_category_code}
                                                onChange={(e) => setData('toyyibpay_category_code', e.target.value)}
                                                placeholder="e.g. j01abcde"
                                            />
                                        </Field>

                                        <label className="inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-secondary">
                                            <input
                                                type="checkbox"
                                                checked={data.toyyibpay_sandbox}
                                                onChange={(e) => setData('toyyibpay_sandbox', e.target.checked)}
                                                className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand"
                                            />
                                            <span>Use ToyyibPay sandbox (dev.toyyibpay.com)</span>
                                        </label>
                                    </div>
                                )}
                            </div>

                            <div className="space-y-3 border-t border-line pt-3.5">
                                <div className="flex items-center justify-between gap-2">
                                    <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-ink">
                                        <CreditCard className="h-3.5 w-3.5 text-brand-text" />
                                        <span>Billplz Credentials (MYR)</span>
                                    </span>
                                    {!isBillplzSelected && (
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="xs"
                                            onClick={() => setShowBillplzSettings((open) => !open)}
                                        >
                                            {billplzPanelVisible ? 'Hide' : 'Configure'}
                                        </Button>
                                    )}
                                </div>

                                {billplzPanelVisible && (
                                    <div className="space-y-3">
                                        {!paymentSettings.hasBillplzApiKey &&
                                            paymentSettings.hasGlobalBillplzConfig && (
                                                <p className="text-[11px] text-ink-muted">
                                                    Instance-wide{' '}
                                                    <code className="font-mono text-brand-text">BILLPLZ_API_KEY</code>{' '}
                                                    fallback is active. Save your own credentials below to route funds
                                                    to your Billplz account.
                                                </p>
                                            )}

                                        <Field
                                            label="Billplz API Secret Key"
                                            hint="Encrypted at rest."
                                            error={errors.billplz_api_key}
                                            labelMeta={
                                                paymentSettings.hasBillplzApiKey ? (
                                                    <span className="inline-flex items-center gap-1 text-[11px] text-brand-text">
                                                        <ShieldCheck className="h-3 w-3" /> Saved
                                                    </span>
                                                ) : null
                                            }
                                        >
                                            <Input
                                                controlSize="sm"
                                                type="password"
                                                autoComplete="off"
                                                spellCheck={false}
                                                autoCapitalize="none"
                                                value={data.billplz_api_key}
                                                disabled={data.clear_billplz_api_key}
                                                onChange={(e) => setData('billplz_api_key', e.target.value)}
                                                placeholder={
                                                    paymentSettings.hasBillplzApiKey
                                                        ? '•••••••• (leave blank to keep)'
                                                        : 'Billplz API key'
                                                }
                                            />
                                            {paymentSettings.hasBillplzApiKey && (
                                                <label className="mt-1.5 inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-muted">
                                                    <input
                                                        type="checkbox"
                                                        checked={data.clear_billplz_api_key}
                                                        onChange={(e) =>
                                                            setData('clear_billplz_api_key', e.target.checked)
                                                        }
                                                        className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand"
                                                    />
                                                    <span>Clear saved Billplz API key</span>
                                                </label>
                                            )}
                                        </Field>

                                        <Field label="Collection ID" error={errors.billplz_collection_id}>
                                            <Input
                                                controlSize="sm"
                                                type="text"
                                                mono
                                                autoComplete="off"
                                                value={data.billplz_collection_id}
                                                onChange={(e) => setData('billplz_collection_id', e.target.value)}
                                                placeholder="e.g. abcd1234"
                                            />
                                        </Field>

                                        <Field
                                            label="Billplz X-Signature Key"
                                            hint="Used to verify HMAC-SHA256 callback signatures."
                                            error={errors.billplz_x_signature_key}
                                            labelMeta={
                                                paymentSettings.hasBillplzXSignatureKey ? (
                                                    <span className="inline-flex items-center gap-1 text-[11px] text-brand-text">
                                                        <ShieldCheck className="h-3 w-3" /> Saved
                                                    </span>
                                                ) : null
                                            }
                                        >
                                            <Input
                                                controlSize="sm"
                                                type="password"
                                                autoComplete="off"
                                                spellCheck={false}
                                                autoCapitalize="none"
                                                value={data.billplz_x_signature_key}
                                                disabled={data.clear_billplz_x_signature_key}
                                                onChange={(e) => setData('billplz_x_signature_key', e.target.value)}
                                                placeholder={
                                                    paymentSettings.hasBillplzXSignatureKey
                                                        ? '•••••••• (leave blank to keep)'
                                                        : 'X-Signature payment key'
                                                }
                                            />
                                            {paymentSettings.hasBillplzXSignatureKey && (
                                                <label className="mt-1.5 inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-muted">
                                                    <input
                                                        type="checkbox"
                                                        checked={data.clear_billplz_x_signature_key}
                                                        onChange={(e) =>
                                                            setData('clear_billplz_x_signature_key', e.target.checked)
                                                        }
                                                        className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand"
                                                    />
                                                    <span>Clear saved Billplz X-Signature key</span>
                                                </label>
                                            )}
                                        </Field>

                                        <label className="inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-secondary">
                                            <input
                                                type="checkbox"
                                                checked={data.billplz_sandbox}
                                                onChange={(e) => setData('billplz_sandbox', e.target.checked)}
                                                className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand"
                                            />
                                            <span>Use Billplz sandbox (billplz-sandbox.com)</span>
                                        </label>
                                    </div>
                                )}
                            </div>

                            <div className="space-y-3 border-t border-line pt-3.5">
                                <div className="flex items-center justify-between gap-2">
                                    <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-ink">
                                        <CreditCard className="h-3.5 w-3.5 text-brand-text" />
                                        <span>HitPay Credentials (Multi-Currency)</span>
                                    </span>
                                    {!isHitpaySelected && (
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="xs"
                                            onClick={() => setShowHitpaySettings((open) => !open)}
                                        >
                                            {hitpayPanelVisible ? 'Hide' : 'Configure'}
                                        </Button>
                                    )}
                                </div>

                                {hitpayPanelVisible && (
                                    <div className="space-y-3">
                                        {!paymentSettings.hasHitpayApiKey && paymentSettings.hasGlobalHitpayConfig && (
                                            <p className="text-[11px] text-ink-muted">
                                                Instance-wide{' '}
                                                <code className="font-mono text-brand-text">HITPAY_API_KEY</code>{' '}
                                                fallback is active. Save your own credentials below to route funds to
                                                your HitPay account.
                                            </p>
                                        )}

                                        <Field
                                            label="HitPay Business API Key"
                                            hint="Encrypted at rest."
                                            error={errors.hitpay_api_key}
                                            labelMeta={
                                                paymentSettings.hasHitpayApiKey ? (
                                                    <span className="inline-flex items-center gap-1 text-[11px] text-brand-text">
                                                        <ShieldCheck className="h-3 w-3" /> Saved
                                                    </span>
                                                ) : null
                                            }
                                        >
                                            <Input
                                                controlSize="sm"
                                                type="password"
                                                autoComplete="off"
                                                spellCheck={false}
                                                autoCapitalize="none"
                                                value={data.hitpay_api_key}
                                                disabled={data.clear_hitpay_api_key}
                                                onChange={(e) => setData('hitpay_api_key', e.target.value)}
                                                placeholder={
                                                    paymentSettings.hasHitpayApiKey
                                                        ? '•••••••• (leave blank to keep)'
                                                        : 'HitPay API key'
                                                }
                                            />
                                            {paymentSettings.hasHitpayApiKey && (
                                                <label className="mt-1.5 inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-muted">
                                                    <input
                                                        type="checkbox"
                                                        checked={data.clear_hitpay_api_key}
                                                        onChange={(e) =>
                                                            setData('clear_hitpay_api_key', e.target.checked)
                                                        }
                                                        className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand"
                                                    />
                                                    <span>Clear saved HitPay API key</span>
                                                </label>
                                            )}
                                        </Field>

                                        <Field
                                            label="HitPay Webhook Salt"
                                            hint="Used to verify HMAC-SHA256 Hitpay-Signature headers."
                                            error={errors.hitpay_webhook_salt}
                                            labelMeta={
                                                paymentSettings.hasHitpayWebhookSalt ? (
                                                    <span className="inline-flex items-center gap-1 text-[11px] text-brand-text">
                                                        <ShieldCheck className="h-3 w-3" /> Saved
                                                    </span>
                                                ) : null
                                            }
                                        >
                                            <Input
                                                controlSize="sm"
                                                type="password"
                                                autoComplete="off"
                                                spellCheck={false}
                                                autoCapitalize="none"
                                                value={data.hitpay_webhook_salt}
                                                disabled={data.clear_hitpay_webhook_salt}
                                                onChange={(e) => setData('hitpay_webhook_salt', e.target.value)}
                                                placeholder={
                                                    paymentSettings.hasHitpayWebhookSalt
                                                        ? '•••••••• (leave blank to keep)'
                                                        : 'Webhook endpoint salt'
                                                }
                                            />
                                            {paymentSettings.hasHitpayWebhookSalt && (
                                                <label className="mt-1.5 inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-muted">
                                                    <input
                                                        type="checkbox"
                                                        checked={data.clear_hitpay_webhook_salt}
                                                        onChange={(e) =>
                                                            setData('clear_hitpay_webhook_salt', e.target.checked)
                                                        }
                                                        className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand"
                                                    />
                                                    <span>Clear saved HitPay webhook salt</span>
                                                </label>
                                            )}
                                        </Field>

                                        <label className="inline-flex cursor-pointer items-center gap-2 text-[11px] text-ink-secondary">
                                            <input
                                                type="checkbox"
                                                checked={data.hitpay_sandbox}
                                                onChange={(e) => setData('hitpay_sandbox', e.target.checked)}
                                                className="h-3.5 w-3.5 rounded border-line-strong bg-surface-inset accent-brand"
                                            />
                                            <span>Use HitPay sandbox (api.sandbox.hit-pay.com)</span>
                                        </label>
                                    </div>
                                )}
                            </div>

                            <Card variant="inset" padding="none" className="p-2.5 font-mono text-[11px] text-ink-muted">
                                <div className="text-ink-subtle">
                                    {isStripeSelected
                                        ? 'Stripe Webhook Endpoint:'
                                        : isToyyibpaySelected
                                          ? 'ToyyibPay Callback Endpoint:'
                                          : isBillplzSelected
                                            ? 'Billplz Callback Endpoint:'
                                            : isHitpaySelected
                                              ? 'HitPay Webhook Endpoint:'
                                              : 'Webhook Endpoint:'}
                                </div>
                                <div className="mt-0.5 break-all text-brand-text">
                                    {isStripeSelected
                                        ? paymentSettings.stripeWebhookUrl
                                        : isToyyibpaySelected
                                          ? (paymentSettings.toyyibpayWebhookUrl ??
                                            `${paymentSettings.webhookBaseUrl}/toyyibpay/checkout`)
                                          : isBillplzSelected
                                            ? (paymentSettings.billplzWebhookUrl ??
                                              `${paymentSettings.webhookBaseUrl}/billplz/checkout`)
                                            : isHitpaySelected
                                              ? (paymentSettings.hitpayWebhookUrl ??
                                                `${paymentSettings.webhookBaseUrl}/hitpay/checkout`)
                                              : `${paymentSettings.webhookBaseUrl}/${data.default_payment_provider}`}
                                </div>
                                {isStripeSelected && (
                                    <div className="mt-1 font-sans text-[11px] text-ink-subtle">
                                        Subscribe to{' '}
                                        <code className="font-mono text-ink-muted">checkout.session.completed</code> and{' '}
                                        <code className="font-mono text-ink-muted">checkout.session.expired</code>.
                                    </div>
                                )}
                                {isHitpaySelected && (
                                    <div className="mt-1 font-sans text-[11px] text-ink-subtle">
                                        Subscribe to{' '}
                                        <code className="font-mono text-ink-muted">payment_request.completed</code> in
                                        HitPay Developers &gt; Webhook Endpoints.
                                    </div>
                                )}
                            </Card>

                            <Button type="submit" variant="secondary" size="sm" fullWidth disabled={processing}>
                                {processing ? 'Saving...' : 'Save Payment Settings'}
                            </Button>
                        </form>

                        <form onSubmit={uploadDefaultQr} className="mt-5 space-y-3 border-t border-line pt-4">
                            <div>
                                <div className="flex items-center justify-between gap-2">
                                    <span className="text-xs font-semibold text-ink">Default Manual Bank QR</span>
                                    {paymentSettings.paymentQrUrl && <Badge tone="success">Active</Badge>}
                                </div>
                                <p className="mt-0.5 text-[11px] text-ink-muted">
                                    DuitNow QR, PayNow, PromptPay, Pix, or UPI. Shown on pending Manual QR orders unless
                                    an event uploads its own QR.
                                </p>
                            </div>

                            {qrPreviewUrl || paymentSettings.paymentQrUrl ? (
                                <div className="flex justify-center rounded-xl border border-line bg-surface-inset p-3">
                                    <div className="rounded-xl bg-white p-2.5 shadow-sm">
                                        <img
                                            src={qrPreviewUrl ?? paymentSettings.paymentQrUrl ?? ''}
                                            alt="Default payment QR preview"
                                            className="h-36 w-36 object-contain"
                                        />
                                    </div>
                                </div>
                            ) : (
                                <div className="rounded-xl border border-dashed border-line bg-surface-inset px-3 py-5 text-center text-[11px] text-ink-subtle">
                                    No default QR uploaded yet.
                                </div>
                            )}

                            <Field
                                id="default-payment-qr"
                                label="QR Image (PNG, JPEG, WebP · max 2 MB)"
                                error={qrForm.errors.payment_qr}
                            >
                                <FileInput
                                    ref={qrInputRef}
                                    accept="image/png,image/jpeg,image/webp"
                                    onChange={(e) => qrForm.setData('payment_qr', e.target.files?.[0] ?? null)}
                                />
                            </Field>

                            <div className="flex items-center gap-2">
                                <Button
                                    type="submit"
                                    variant="secondary"
                                    size="sm"
                                    fullWidth
                                    disabled={qrForm.processing || !qrForm.data.payment_qr}
                                >
                                    <Upload className="h-3.5 w-3.5" />
                                    <span>
                                        {qrForm.processing
                                            ? 'Uploading...'
                                            : paymentSettings.paymentQrUrl
                                              ? 'Replace QR'
                                              : 'Upload QR'}
                                    </span>
                                </Button>

                                {paymentSettings.paymentQrUrl && (
                                    <Button
                                        variant="danger-ghost"
                                        size="sm"
                                        disabled={removeQrForm.processing}
                                        onClick={removeDefaultQr}
                                    >
                                        <Trash2 className="h-3.5 w-3.5" />
                                        <span>Remove</span>
                                    </Button>
                                )}
                            </div>
                        </form>
                    </Card>
                </aside>
            </div>
        </AppLayout>
    );
}
