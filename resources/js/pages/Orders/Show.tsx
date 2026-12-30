import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import {
    ArrowLeft,
    CalendarPlus,
    Clock,
    CreditCard,
    Download,
    Printer,
    QrCode as QrIcon,
    ShieldCheck,
    Upload,
    XCircle,
} from 'lucide-react';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import OrderStatusBadge from '../../components/OrderStatusBadge';
import TicketPass from '../../components/TicketPass';
import {
    Banner,
    Button,
    ButtonAnchor,
    ButtonLink,
    Card,
    ConfirmDialog,
    CopyButton,
    Field,
    FileInput,
    Input,
} from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { useI18n } from '../../lib/i18n';
import {
    formatMoney,
    formatTaxPct,
    type EventRecord,
    type OrderAddonRecord,
    type OrderRecord,
    type SharedPageProps,
    type TicketRecord,
    type TicketTier,
} from '../../types/ticketing';

interface Props {
    order: OrderRecord;
    event: EventRecord;
    tier: TicketTier;
    orderAddons?: OrderAddonRecord[];
    tickets: TicketRecord[];
    remainingHoldSeconds: number;
    paymentUrl: string;
    cancelUrl: string;
    calendarUrl: string | null;
    paymentQrUrl: string | null;
    receiptUploadUrl: string | null;
    receiptImageUrl: string | null;
    stripeCheckoutUrl: string | null;
    stripeConfigured: boolean;
    toyyibpayCheckoutUrl?: string | null;
    toyyibpayConfigured?: boolean;
    billplzCheckoutUrl?: string | null;
    billplzConfigured?: boolean;
    hitpayCheckoutUrl?: string | null;
    hitpayConfigured?: boolean;
    invoiceUrl?: string | null;
    maxTransfers: number;
    brandColor?: string | null;
}

export default function Show({
    order,
    event,
    tier,
    orderAddons = [],
    tickets,
    remainingHoldSeconds,
    paymentUrl,
    cancelUrl,
    calendarUrl,
    paymentQrUrl,
    receiptUploadUrl,
    receiptImageUrl,
    stripeCheckoutUrl,
    stripeConfigured,
    toyyibpayCheckoutUrl = null,
    toyyibpayConfigured = false,
    billplzCheckoutUrl = null,
    billplzConfigured = false,
    hitpayCheckoutUrl = null,
    hitpayConfigured = false,
    invoiceUrl = null,
    maxTransfers,
    brandColor = null,
}: Props) {
    const { props } = usePage<SharedPageProps>();
    const { t, intlLocale: locale } = useI18n();
    const site = props.site;
    const isLoggedIn = Boolean(props.auth?.user);

    const [secondsLeft, setSecondsLeft] = useState(remainingHoldSeconds);
    const [paying, setPaying] = useState(false);
    const [confirmCancelOpen, setConfirmCancelOpen] = useState(false);
    const [cancelling, setCancelling] = useState(false);
    const [editTarget, setEditTarget] = useState<TicketRecord | null>(null);
    const [transferTarget, setTransferTarget] = useState<TicketRecord | null>(null);
    const deadlineRef = useRef<number>(Date.now() + remainingHoldSeconds * 1000);
    const receiptInputRef = useRef<HTMLInputElement | null>(null);
    const receiptForm = useForm<{ receipt_note: string; receipt_image: File | null }>({
        receipt_note: order.receipt_note ?? '',
        receipt_image: null,
    });
    const editForm = useForm({
        attendee_name: '',
        attendee_email: '',
    });
    const transferForm = useForm({
        to_name: '',
        to_email: '',
    });

    function openEditTicket(ticket: TicketRecord) {
        editForm.setData({
            attendee_name: ticket.attendee_name,
            attendee_email: ticket.attendee_email,
        });
        editForm.clearErrors();
        setEditTarget(ticket);
    }

    function openTransferTicket(ticket: TicketRecord) {
        transferForm.reset();
        transferForm.clearErrors();
        setTransferTarget(ticket);
    }

    function submitEditTicket() {
        if (!editTarget?.update_url) {
            return;
        }
        editForm.put(editTarget.update_url, {
            preserveScroll: true,
            onSuccess: () => setEditTarget(null),
        });
    }

    function submitTransferTicket() {
        if (!transferTarget?.transfer_url) {
            return;
        }
        transferForm.post(transferTarget.transfer_url, {
            preserveScroll: true,
            onSuccess: () => setTransferTarget(null),
        });
    }

    useEffect(() => {
        deadlineRef.current = Date.now() + remainingHoldSeconds * 1000;
        setSecondsLeft(remainingHoldSeconds);
    }, [remainingHoldSeconds]);

    useEffect(() => {
        if (order.status !== 'pending' || remainingHoldSeconds <= 0) {
            return;
        }

        let reloaded = false;
        const syncRemaining = () => {
            const next = Math.max(0, Math.ceil((deadlineRef.current - Date.now()) / 1000));
            setSecondsLeft(next);
            if (next <= 0 && !reloaded) {
                reloaded = true;
                router.reload();
            }
        };

        const timer = window.setInterval(syncRemaining, 1000);
        const handleVisibilityChange = () => {
            if (document.visibilityState === 'visible') {
                syncRemaining();
            }
        };
        document.addEventListener('visibilitychange', handleVisibilityChange);

        return () => {
            window.clearInterval(timer);
            document.removeEventListener('visibilitychange', handleVisibilityChange);
        };
    }, [order.status, remainingHoldSeconds]);

    function simulatePay(method: string) {
        setPaying(true);
        router.post(
            paymentUrl,
            { method },
            {
                onFinish: () => setPaying(false),
            },
        );
    }

    function startStripeCheckout() {
        if (!stripeCheckoutUrl) {
            return;
        }
        setPaying(true);
        router.post(
            stripeCheckoutUrl,
            {},
            {
                onFinish: () => setPaying(false),
            },
        );
    }

    function startToyyibpayCheckout() {
        if (!toyyibpayCheckoutUrl) {
            return;
        }
        setPaying(true);
        router.post(
            toyyibpayCheckoutUrl,
            {},
            {
                onFinish: () => setPaying(false),
            },
        );
    }

    function startBillplzCheckout() {
        if (!billplzCheckoutUrl) {
            return;
        }
        setPaying(true);
        router.post(
            billplzCheckoutUrl,
            {},
            {
                onFinish: () => setPaying(false),
            },
        );
    }

    function startHitpayCheckout() {
        if (!hitpayCheckoutUrl) {
            return;
        }
        setPaying(true);
        router.post(
            hitpayCheckoutUrl,
            {},
            {
                onFinish: () => setPaying(false),
            },
        );
    }

    function cancelHold() {
        setCancelling(true);
        router.post(
            cancelUrl,
            {},
            {
                onFinish: () => {
                    setCancelling(false);
                    setConfirmCancelOpen(false);
                },
            },
        );
    }

    function submitReceipt(e: FormEvent) {
        e.preventDefault();
        if (!receiptUploadUrl) {
            return;
        }
        receiptForm.post(receiptUploadUrl, {
            forceFormData: true,
            preserveScroll: true,
            onSuccess: () => {
                receiptForm.setData('receipt_image', null);
                if (receiptInputRef.current) {
                    receiptInputRef.current.value = '';
                }
            },
        });
    }

    const minutes = Math.floor(secondsLeft / 60);
    const secs = secondsLeft % 60;
    const showManualQr = event.payment_provider === 'manual_qr' && Boolean(paymentQrUrl);
    const showPaymentPanel = Boolean(event.payment_instructions) || showManualQr;

    return (
        <AppLayout brandColor={brandColor}>
            <Head
                title={t('Order :reference — :site', { reference: order.reference, site: site?.name ?? 'TicketRS' })}
            />

            <div className="mx-auto max-w-4xl">
                <div className="print-hide mb-6 flex flex-wrap items-center justify-between gap-3">
                    <Link
                        href={`/events/${event.slug}`}
                        className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                    >
                        <ArrowLeft className="h-4 w-4" />
                        <span>{t('Back to :title', { title: event.title })}</span>
                    </Link>

                    <div className="flex flex-wrap items-center gap-2">
                        {order.status === 'paid' && invoiceUrl && (
                            <ButtonAnchor href={invoiceUrl} download variant="secondary" size="sm">
                                <Download className="h-3.5 w-3.5" />
                                <span>{t('Download Receipt (PDF)')}</span>
                            </ButtonAnchor>
                        )}
                        {order.status === 'paid' && calendarUrl && (
                            <ButtonAnchor href={calendarUrl} download variant="secondary" size="sm">
                                <CalendarPlus className="h-3.5 w-3.5" />
                                <span>{t('Add to Calendar (.ics)')}</span>
                            </ButtonAnchor>
                        )}
                        {order.status === 'paid' && (
                            <Button variant="secondary" size="sm" onClick={() => window.print()}>
                                <Printer className="h-3.5 w-3.5" />
                                <span>{t('Print Passes')}</span>
                            </Button>
                        )}
                        {isLoggedIn && (
                            <ButtonLink href={`/dashboard/events/${event.slug}`} variant="brand-outline" size="sm">
                                <QrIcon className="h-3.5 w-3.5" />
                                <span>{t('Organizer Console & Scanner')}</span>
                            </ButtonLink>
                        )}
                    </div>
                </div>

                <Card variant="default" padding="lg" className="rounded-3xl">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div>
                            <div className="font-mono text-xs text-ink-muted tabular-nums">
                                {t('ORDER :reference', { reference: order.reference })}
                            </div>
                            <h1 className="mt-1 text-2xl font-semibold tracking-tight text-ink">{event.title}</h1>
                            <p className="mt-1 text-sm text-ink-muted tabular-nums">
                                {tier.name} × {order.quantity} ·{' '}
                                {formatMoney(order.total_sen, event.currency, locale, t('FREE'))} · {order.buyer_name}
                            </p>
                        </div>

                        <OrderStatusBadge status={order.status} />
                    </div>

                    {(order.discount_sen > 0 || orderAddons.length > 0 || (order.tax_sen ?? 0) > 0) && (
                        <Card variant="inset" padding="sm" className="mt-5 space-y-1.5 text-xs">
                            <div className="flex items-center justify-between text-ink-muted">
                                <span>{t('Tickets (:name × :qty)', { name: tier.name, qty: order.quantity })}</span>
                                <span className="font-mono tabular-nums">
                                    {formatMoney(
                                        order.unit_price_sen * order.quantity,
                                        event.currency,
                                        locale,
                                        t('FREE'),
                                    )}
                                </span>
                            </div>
                            {order.discount_sen > 0 && (
                                <div className="flex items-center justify-between text-brand-text">
                                    <span className="font-mono">
                                        {order.promo_code
                                            ? t('Promo Discount (:code)', { code: order.promo_code })
                                            : t('Promo Discount')}
                                    </span>
                                    <span className="font-mono tabular-nums">
                                        −{formatMoney(order.discount_sen, event.currency, locale, t('FREE'))}
                                    </span>
                                </div>
                            )}
                            {orderAddons.map((addon) => (
                                <div key={addon.id} className="flex items-center justify-between text-ink-muted">
                                    <span>
                                        {addon.addon_name} × {addon.quantity}
                                    </span>
                                    <span className="font-mono tabular-nums">
                                        {addon.total_sen === 0
                                            ? t('Free')
                                            : formatMoney(addon.total_sen, event.currency, locale, t('FREE'))}
                                    </span>
                                </div>
                            ))}
                            {(order.tax_sen ?? 0) > 0 && (
                                <div className="flex items-center justify-between text-ink-muted">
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
                                        {formatMoney(order.tax_sen ?? 0, event.currency, locale, t('FREE'))}
                                    </span>
                                </div>
                            )}
                            <div className="flex items-center justify-between border-t border-line pt-2 text-sm font-semibold text-ink">
                                <span>{t('Total')}</span>
                                <span className="font-mono tabular-nums">
                                    {formatMoney(order.total_sen, event.currency, locale, t('FREE'))}
                                </span>
                            </div>
                        </Card>
                    )}

                    {order.status === 'pending' && (
                        <Banner tone="warning" className="mt-6 space-y-5 p-5">
                            <div className="flex flex-wrap items-center justify-between gap-3">
                                <div className="flex items-center gap-2.5 text-warning-text">
                                    <Clock className="h-5 w-5 shrink-0 text-warning" />
                                    <div>
                                        <div className="text-sm font-semibold">{t('Seats reserved for you')}</div>
                                        <div className="text-xs text-warning-text/80">
                                            {t(
                                                'Complete payment before the timer hits zero so your tickets stay held.',
                                            )}
                                        </div>
                                    </div>
                                </div>

                                <div className="rounded-xl border border-warning/20 bg-surface-inset px-4 py-2 font-mono text-xl font-bold text-warning-soft tabular-nums">
                                    {String(minutes).padStart(2, '0')}:{String(secs).padStart(2, '0')}
                                </div>
                            </div>

                            {showPaymentPanel && (
                                <Card variant="inset" padding="sm" className="border-warning/20 text-xs">
                                    <div
                                        className={
                                            showManualQr
                                                ? 'flex flex-col gap-5 sm:flex-row sm:items-start'
                                                : 'space-y-3'
                                        }
                                    >
                                        {showManualQr && paymentQrUrl && (
                                            <div className="flex shrink-0 flex-col items-center gap-2.5">
                                                <div className="rounded-xl bg-white p-3 shadow-sm">
                                                    <img
                                                        src={paymentQrUrl}
                                                        alt={t('Manual bank payment QR code')}
                                                        width={192}
                                                        height={192}
                                                        className="h-48 w-48 object-contain"
                                                    />
                                                </div>
                                                <ButtonAnchor
                                                    href={paymentQrUrl}
                                                    download={`payment-qr-${order.reference}`}
                                                    variant="secondary"
                                                    size="sm"
                                                    fullWidth
                                                >
                                                    <Download className="h-3.5 w-3.5" />
                                                    <span>{t('Save QR Image')}</span>
                                                </ButtonAnchor>
                                            </div>
                                        )}

                                        <div className="min-w-0 flex-1 space-y-3">
                                            <div className="font-semibold uppercase tracking-wider text-warning-soft">
                                                {t('Payment Instructions (:provider)', {
                                                    provider: event.payment_provider,
                                                })}
                                            </div>

                                            <p className="whitespace-pre-line leading-relaxed text-ink-secondary">
                                                {event.payment_instructions ||
                                                    t(
                                                        'Scan or save the payment QR code in your banking or e-wallet app, then include your order reference below so the organizer can approve your tickets.',
                                                    )}
                                            </p>

                                            {event.payment_reference && (
                                                <div className="font-mono text-[11px] text-ink-muted">
                                                    {t('Account / Ref ID:')}{' '}
                                                    <span className="text-ink-secondary">
                                                        {event.payment_reference}
                                                    </span>
                                                </div>
                                            )}

                                            <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-line bg-surface px-3 py-2.5">
                                                <div>
                                                    <div className="text-[11px] uppercase tracking-wider text-ink-subtle">
                                                        {t('Transfer Reference (Required)')}
                                                    </div>
                                                    <div className="mt-0.5 font-mono text-sm font-semibold text-brand-text tabular-nums">
                                                        {order.reference}
                                                    </div>
                                                </div>
                                                <CopyButton
                                                    value={order.reference}
                                                    label={t('Copy Ref')}
                                                    copiedLabel={t('Copied')}
                                                    ariaLabel={t('Copy transfer reference :reference', {
                                                        reference: order.reference,
                                                    })}
                                                    variant="subtle"
                                                    size="xs"
                                                />
                                            </div>
                                        </div>
                                    </div>
                                </Card>
                            )}

                            {receiptUploadUrl && (
                                <Card variant="inset" padding="sm" className="border-warning/20 text-xs">
                                    <div className="font-semibold uppercase tracking-wider text-warning-soft">
                                        {t('Submit Transfer Reference or Receipt')}
                                    </div>
                                    <p className="mt-1 text-ink-muted">
                                        {t(
                                            'Share your bank reference number or upload a transfer screenshot so the organizer can verify your payment faster.',
                                        )}
                                    </p>

                                    {(order.receipt_note || receiptImageUrl) && (
                                        <div className="mt-3 flex flex-wrap items-center gap-3 rounded-xl border border-line bg-surface p-3">
                                            {receiptImageUrl && (
                                                <a
                                                    href={receiptImageUrl}
                                                    target="_blank"
                                                    rel="noreferrer"
                                                    className="shrink-0 overflow-hidden rounded-lg border border-line"
                                                >
                                                    <img
                                                        src={receiptImageUrl}
                                                        alt={t('Submitted payment receipt')}
                                                        width={56}
                                                        height={56}
                                                        className="h-14 w-14 object-cover"
                                                    />
                                                </a>
                                            )}
                                            <div className="min-w-0 flex-1 space-y-0.5">
                                                <div className="text-[11px] uppercase tracking-wider text-ink-subtle">
                                                    {t('Submitted Proof')}
                                                </div>
                                                {order.receipt_note && (
                                                    <div className="font-mono text-xs text-ink">
                                                        {order.receipt_note}
                                                    </div>
                                                )}
                                                {receiptImageUrl && (
                                                    <a
                                                        href={receiptImageUrl}
                                                        target="_blank"
                                                        rel="noreferrer"
                                                        className="inline-block text-xs font-medium text-brand-text hover:text-brand-soft"
                                                    >
                                                        {t('View uploaded receipt')}
                                                    </a>
                                                )}
                                            </div>
                                        </div>
                                    )}

                                    <form onSubmit={submitReceipt} className="mt-3.5 space-y-3">
                                        <Field
                                            label={t('Bank / DuitNow Reference Note')}
                                            error={receiptForm.errors.receipt_note}
                                        >
                                            <Input
                                                controlSize="sm"
                                                type="text"
                                                maxLength={255}
                                                mono
                                                value={receiptForm.data.receipt_note}
                                                invalid={Boolean(receiptForm.errors.receipt_note)}
                                                onChange={(e) => receiptForm.setData('receipt_note', e.target.value)}
                                                placeholder="e.g. MBB 20261219123456"
                                            />
                                        </Field>

                                        <Field
                                            id="receipt-image"
                                            label={t('Receipt Screenshot (PNG, JPEG, WebP · max 5 MB)')}
                                            error={receiptForm.errors.receipt_image}
                                        >
                                            <FileInput
                                                ref={receiptInputRef}
                                                accept="image/png,image/jpeg,image/webp"
                                                onChange={(e) =>
                                                    receiptForm.setData('receipt_image', e.target.files?.[0] ?? null)
                                                }
                                                className="bg-surface"
                                            />
                                        </Field>

                                        <Button
                                            type="submit"
                                            variant="secondary"
                                            size="sm"
                                            disabled={
                                                receiptForm.processing ||
                                                (!receiptForm.data.receipt_note.trim() &&
                                                    !receiptForm.data.receipt_image)
                                            }
                                        >
                                            <Upload className="h-3.5 w-3.5" />
                                            <span>
                                                {receiptForm.processing ? t('Sending...') : t('Send Payment Reference')}
                                            </span>
                                        </Button>
                                    </form>
                                </Card>
                            )}

                            <div className="border-t border-warning/20 pt-4">
                                {event.payment_provider === 'stripe' && !stripeConfigured && (
                                    <Card
                                        variant="inset"
                                        padding="sm"
                                        className="mb-3.5 border-warning/20 text-xs text-ink-secondary"
                                    >
                                        {t(
                                            'Online Stripe Checkout is not configured for this event yet. Please contact the organizer or check back once Stripe credentials are saved.',
                                        )}
                                    </Card>
                                )}

                                {event.payment_provider === 'toyyibpay' && !toyyibpayConfigured && (
                                    <Card
                                        variant="inset"
                                        padding="sm"
                                        className="mb-3.5 border-warning/20 text-xs text-ink-secondary"
                                    >
                                        {event.currency.toUpperCase() !== 'MYR'
                                            ? t('ToyyibPay Checkout only supports MYR events.')
                                            : t(
                                                  'Online ToyyibPay Checkout is not configured for this event yet. Please contact the organizer or check back once credentials are saved.',
                                              )}
                                    </Card>
                                )}

                                {event.payment_provider === 'billplz' && !billplzConfigured && (
                                    <Card
                                        variant="inset"
                                        padding="sm"
                                        className="mb-3.5 border-warning/20 text-xs text-ink-secondary"
                                    >
                                        {event.currency.toUpperCase() !== 'MYR'
                                            ? t('Billplz Checkout only supports MYR events.')
                                            : t(
                                                  'Online Billplz Checkout is not configured for this event yet. Please contact the organizer or check back once credentials are saved.',
                                              )}
                                    </Card>
                                )}

                                {event.payment_provider === 'hitpay' && !hitpayConfigured && (
                                    <Card
                                        variant="inset"
                                        padding="sm"
                                        className="mb-3.5 border-warning/20 text-xs text-ink-secondary"
                                    >
                                        {t(
                                            'Online HitPay Checkout is not configured for this event yet. Please contact the organizer or check back once credentials are saved.',
                                        )}
                                    </Card>
                                )}

                                {site?.sandboxEnabled && event.payment_provider === 'sandbox' && (
                                    <div className="mb-3 text-xs font-medium uppercase tracking-wider text-warning-text/80">
                                        {t('Demo Sandbox Payment (fires real idempotent webhook)')}
                                    </div>
                                )}
                                <div className="flex flex-wrap items-center gap-2.5">
                                    {event.payment_provider === 'stripe' && stripeConfigured && stripeCheckoutUrl && (
                                        <Button variant="primary" disabled={paying} onClick={startStripeCheckout}>
                                            <CreditCard className="h-4 w-4" />
                                            <span>{paying ? t('Redirecting to Stripe...') : t('Pay with Stripe')}</span>
                                        </Button>
                                    )}

                                    {event.payment_provider === 'toyyibpay' &&
                                        toyyibpayConfigured &&
                                        toyyibpayCheckoutUrl && (
                                            <Button
                                                variant="primary"
                                                disabled={paying}
                                                onClick={startToyyibpayCheckout}
                                            >
                                                <CreditCard className="h-4 w-4" />
                                                <span>
                                                    {paying
                                                        ? t('Redirecting to ToyyibPay...')
                                                        : t('Pay with ToyyibPay (FPX)')}
                                                </span>
                                            </Button>
                                        )}

                                    {event.payment_provider === 'billplz' &&
                                        billplzConfigured &&
                                        billplzCheckoutUrl && (
                                            <Button variant="primary" disabled={paying} onClick={startBillplzCheckout}>
                                                <CreditCard className="h-4 w-4" />
                                                <span>
                                                    {paying ? t('Redirecting to Billplz...') : t('Pay with Billplz')}
                                                </span>
                                            </Button>
                                        )}

                                    {event.payment_provider === 'hitpay' && hitpayConfigured && hitpayCheckoutUrl && (
                                        <Button variant="primary" disabled={paying} onClick={startHitpayCheckout}>
                                            <CreditCard className="h-4 w-4" />
                                            <span>{paying ? t('Redirecting to HitPay...') : t('Pay with HitPay')}</span>
                                        </Button>
                                    )}

                                    {site?.sandboxEnabled && event.payment_provider === 'sandbox' && (
                                        <>
                                            <Button
                                                variant="primary"
                                                disabled={paying}
                                                onClick={() => simulatePay('duitnow_qr')}
                                            >
                                                <QrIcon className="h-4 w-4" />
                                                <span>{t('Pay via DuitNow QR (Sandbox)')}</span>
                                            </Button>

                                            <Button
                                                variant="secondary"
                                                disabled={paying}
                                                onClick={() => simulatePay('fpx_sandbox')}
                                            >
                                                <CreditCard className="h-4 w-4" />
                                                <span>{t('Pay via FPX / Gateway (Sandbox)')}</span>
                                            </Button>
                                        </>
                                    )}

                                    <Button
                                        variant="danger-ghost"
                                        size="sm"
                                        disabled={paying || cancelling}
                                        onClick={() => setConfirmCancelOpen(true)}
                                        className="ml-auto"
                                    >
                                        {t('Cancel & Release Seats')}
                                    </Button>
                                </div>
                            </div>
                        </Banner>
                    )}

                    {order.status === 'voided' && (
                        <Banner tone="danger" className="mt-6 flex items-start gap-3 p-5">
                            <XCircle className="mt-0.5 h-5 w-5 shrink-0 text-danger" />
                            <div className="space-y-1">
                                <div>
                                    {t(
                                        'This order has been voided by the organizer. Its QR passes are no longer valid for entry.',
                                    )}
                                </div>
                                {order.void_reason && (
                                    <div className="text-xs text-danger-text/90">
                                        {t('Reason: :reason', { reason: order.void_reason })}
                                    </div>
                                )}
                            </div>
                        </Banner>
                    )}

                    {(order.status === 'expired' || order.status === 'cancelled') && (
                        <Banner tone="danger" className="mt-6 flex items-center gap-3 p-5">
                            <XCircle className="h-5 w-5 shrink-0 text-danger" />
                            <div>
                                {t(
                                    'This order was :status and its :count ticket(s) have been atomically returned to the tier pool.',
                                    { status: t(order.status), count: order.quantity },
                                )}
                            </div>
                        </Banner>
                    )}

                    {order.status === 'paid' && (
                        <div className="mt-6 space-y-6">
                            <Banner
                                tone="success"
                                className="print-hide flex flex-wrap items-center justify-between gap-3 text-xs"
                            >
                                <div className="flex items-center gap-2">
                                    <ShieldCheck className="h-4 w-4 shrink-0 text-brand-text" />
                                    <span>
                                        {t('HMAC-SHA256 signed QR passes · Provider:')}{' '}
                                        <strong className="font-mono">{order.payment_provider ?? 'free'}</strong>
                                    </span>
                                </div>
                                {order.payment_ref && (
                                    <span className="font-mono text-brand-soft/80">
                                        {t('Ref: :ref', { ref: order.payment_ref })}
                                    </span>
                                )}
                            </Banner>

                            <div className="grid gap-5 md:grid-cols-2">
                                {tickets.map((ticket, index) => (
                                    <TicketPass
                                        key={ticket.id}
                                        ticket={ticket}
                                        index={index}
                                        event={event}
                                        tier={tier}
                                        locale={locale}
                                        onEdit={ticket.update_url ? () => openEditTicket(ticket) : undefined}
                                        onTransfer={ticket.transfer_url ? () => openTransferTicket(ticket) : undefined}
                                    />
                                ))}
                            </div>
                        </div>
                    )}
                </Card>
            </div>

            <ConfirmDialog
                open={confirmCancelOpen}
                onClose={() => setConfirmCancelOpen(false)}
                onConfirm={cancelHold}
                title={t('Cancel order and release seats?')}
                description={t(
                    'This will cancel order :reference and immediately return :count ticket(s) back to the :tier pool.',
                    { reference: order.reference, count: order.quantity, tier: tier.name },
                )}
                confirmLabel={t('Cancel & Release Seats')}
                cancelLabel={t('Keep Seats')}
                confirmVariant="danger"
                processing={cancelling}
            />

            <ConfirmDialog
                open={editTarget !== null}
                onClose={() => {
                    if (!editForm.processing) {
                        setEditTarget(null);
                    }
                }}
                onConfirm={submitEditTicket}
                title={t('Edit attendee details')}
                description={
                    editTarget
                        ? t('Update the name or email printed on pass :code. The QR code stays the same.', {
                              code: editTarget.code,
                          })
                        : ''
                }
                confirmLabel={t('Save Changes')}
                confirmVariant="primary"
                processing={editForm.processing}
            >
                <div className="space-y-3">
                    <Field label={t('Attendee Name')} error={editForm.errors.attendee_name}>
                        <Input
                            name="attendee_name"
                            type="text"
                            maxLength={120}
                            value={editForm.data.attendee_name}
                            invalid={Boolean(editForm.errors.attendee_name)}
                            onChange={(e) => editForm.setData('attendee_name', e.target.value)}
                        />
                    </Field>
                    <Field label={t('Attendee Email')} error={editForm.errors.attendee_email}>
                        <Input
                            name="attendee_email"
                            type="email"
                            maxLength={160}
                            value={editForm.data.attendee_email}
                            invalid={Boolean(editForm.errors.attendee_email)}
                            onChange={(e) => editForm.setData('attendee_email', e.target.value)}
                        />
                    </Field>
                </div>
            </ConfirmDialog>

            <ConfirmDialog
                open={transferTarget !== null}
                onClose={() => {
                    if (!transferForm.processing) {
                        setTransferTarget(null);
                    }
                }}
                onConfirm={submitTransferTicket}
                title={t('Transfer this pass?')}
                description={
                    transferTarget
                        ? t(
                              'This immediately invalidates pass :code and emails a fresh QR code and private pass link to the new attendee. (:used/:max self-service transfers used.)',
                              {
                                  code: transferTarget.code,
                                  used: transferTarget.transfer_count ?? 0,
                                  max: maxTransfers,
                              },
                          )
                        : ''
                }
                confirmLabel={t('Transfer & Rotate QR')}
                confirmVariant="danger"
                processing={transferForm.processing}
            >
                <div className="space-y-3">
                    <Field label={t('Recipient Name')} error={transferForm.errors.to_name}>
                        <Input
                            name="to_name"
                            type="text"
                            maxLength={120}
                            value={transferForm.data.to_name}
                            invalid={Boolean(transferForm.errors.to_name)}
                            onChange={(e) => transferForm.setData('to_name', e.target.value)}
                            placeholder={t('Full name')}
                        />
                    </Field>
                    <Field
                        label={t('Recipient Email')}
                        hint={t(
                            'They will receive a fresh QR code and calendar invite. Your previous pass will be masked.',
                        )}
                        error={transferForm.errors.to_email}
                    >
                        <Input
                            name="to_email"
                            type="email"
                            maxLength={160}
                            value={transferForm.data.to_email}
                            invalid={Boolean(transferForm.errors.to_email)}
                            onChange={(e) => transferForm.setData('to_email', e.target.value)}
                            placeholder="friend@example.com"
                        />
                    </Field>
                </div>
            </ConfirmDialog>
        </AppLayout>
    );
}
