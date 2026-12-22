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
import {
    formatMoney,
    type EventRecord,
    type OrderRecord,
    type SharedPageProps,
    type TicketRecord,
    type TicketTier,
} from '../../types/ticketing';

interface Props {
    order: OrderRecord;
    event: EventRecord;
    tier: TicketTier;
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
}

export default function Show({
    order,
    event,
    tier,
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
}: Props) {
    const { props } = usePage<SharedPageProps>();
    const site = props.site;
    const locale = site?.defaultLocale ?? 'en-MY';
    const isLoggedIn = Boolean(props.auth?.user);

    const [secondsLeft, setSecondsLeft] = useState(remainingHoldSeconds);
    const [paying, setPaying] = useState(false);
    const [confirmCancelOpen, setConfirmCancelOpen] = useState(false);
    const [cancelling, setCancelling] = useState(false);
    const deadlineRef = useRef<number>(Date.now() + remainingHoldSeconds * 1000);
    const receiptInputRef = useRef<HTMLInputElement | null>(null);
    const receiptForm = useForm<{ receipt_note: string; receipt_image: File | null }>({
        receipt_note: order.receipt_note ?? '',
        receipt_image: null,
    });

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
        <AppLayout>
            <Head title={`Order ${order.reference} — ${site?.name ?? 'TicketRS'}`} />

            <div className="mx-auto max-w-4xl">
                <div className="print-hide mb-6 flex flex-wrap items-center justify-between gap-3">
                    <Link
                        href={`/events/${event.slug}`}
                        className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                    >
                        <ArrowLeft className="h-4 w-4" />
                        <span>Back to {event.title}</span>
                    </Link>

                    <div className="flex flex-wrap items-center gap-2">
                        {order.status === 'paid' && calendarUrl && (
                            <ButtonAnchor href={calendarUrl} download variant="secondary" size="sm">
                                <CalendarPlus className="h-3.5 w-3.5" />
                                <span>Add to Calendar (.ics)</span>
                            </ButtonAnchor>
                        )}
                        {order.status === 'paid' && (
                            <Button variant="secondary" size="sm" onClick={() => window.print()}>
                                <Printer className="h-3.5 w-3.5" />
                                <span>Print Passes</span>
                            </Button>
                        )}
                        {isLoggedIn && (
                            <ButtonLink href={`/dashboard/events/${event.slug}`} variant="brand-outline" size="sm">
                                <QrIcon className="h-3.5 w-3.5" />
                                <span>Organizer Console &amp; Scanner</span>
                            </ButtonLink>
                        )}
                    </div>
                </div>

                <Card variant="default" padding="lg" className="rounded-3xl">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div>
                            <div className="font-mono text-xs text-ink-muted tabular-nums">ORDER {order.reference}</div>
                            <h1 className="mt-1 text-2xl font-semibold tracking-tight text-ink">{event.title}</h1>
                            <p className="mt-1 text-sm text-ink-muted tabular-nums">
                                {tier.name} × {order.quantity} · {formatMoney(order.total_sen, event.currency, locale)}{' '}
                                · {order.buyer_name}
                            </p>
                        </div>

                        <OrderStatusBadge status={order.status} />
                    </div>

                    {order.discount_sen > 0 && (
                        <Card variant="inset" padding="sm" className="mt-5 space-y-1.5 text-xs">
                            <div className="flex items-center justify-between text-ink-muted">
                                <span>
                                    Subtotal ({tier.name} × {order.quantity})
                                </span>
                                <span className="font-mono tabular-nums">
                                    {formatMoney(order.unit_price_sen * order.quantity, event.currency, locale)}
                                </span>
                            </div>
                            <div className="flex items-center justify-between text-brand-text">
                                <span className="font-mono">
                                    Promo Discount{order.promo_code ? ` (${order.promo_code})` : ''}
                                </span>
                                <span className="font-mono tabular-nums">
                                    −{formatMoney(order.discount_sen, event.currency, locale)}
                                </span>
                            </div>
                            <div className="flex items-center justify-between border-t border-line pt-2 text-sm font-semibold text-ink">
                                <span>Total</span>
                                <span className="font-mono tabular-nums">
                                    {formatMoney(order.total_sen, event.currency, locale)}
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
                                        <div className="text-sm font-semibold">Seats reserved for you</div>
                                        <div className="text-xs text-warning-text/80">
                                            Complete payment before the timer hits zero so your tickets stay held.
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
                                                        alt="Manual bank payment QR code"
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
                                                    <span>Save QR Image</span>
                                                </ButtonAnchor>
                                            </div>
                                        )}

                                        <div className="min-w-0 flex-1 space-y-3">
                                            <div className="font-semibold uppercase tracking-wider text-warning-soft">
                                                Payment Instructions ({event.payment_provider})
                                            </div>

                                            <p className="whitespace-pre-line leading-relaxed text-ink-secondary">
                                                {event.payment_instructions ||
                                                    'Scan or save the payment QR code in your banking or e-wallet app, then include your order reference below so the organizer can approve your tickets.'}
                                            </p>

                                            {event.payment_reference && (
                                                <div className="font-mono text-[11px] text-ink-muted">
                                                    Account / Ref ID:{' '}
                                                    <span className="text-ink-secondary">
                                                        {event.payment_reference}
                                                    </span>
                                                </div>
                                            )}

                                            <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-line bg-surface px-3 py-2.5">
                                                <div>
                                                    <div className="text-[11px] uppercase tracking-wider text-ink-subtle">
                                                        Transfer Reference (Required)
                                                    </div>
                                                    <div className="mt-0.5 font-mono text-sm font-semibold text-brand-text tabular-nums">
                                                        {order.reference}
                                                    </div>
                                                </div>
                                                <CopyButton
                                                    value={order.reference}
                                                    label="Copy Ref"
                                                    copiedLabel="Copied"
                                                    ariaLabel={`Copy transfer reference ${order.reference}`}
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
                                        Submit Transfer Reference or Receipt
                                    </div>
                                    <p className="mt-1 text-ink-muted">
                                        Share your bank reference number or upload a transfer screenshot so the
                                        organizer can verify your payment faster.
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
                                                        alt="Submitted payment receipt"
                                                        width={56}
                                                        height={56}
                                                        className="h-14 w-14 object-cover"
                                                    />
                                                </a>
                                            )}
                                            <div className="min-w-0 flex-1 space-y-0.5">
                                                <div className="text-[11px] uppercase tracking-wider text-ink-subtle">
                                                    Submitted Proof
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
                                                        View uploaded receipt
                                                    </a>
                                                )}
                                            </div>
                                        </div>
                                    )}

                                    <form onSubmit={submitReceipt} className="mt-3.5 space-y-3">
                                        <Field
                                            label="Bank / DuitNow Reference Note"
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
                                            label="Receipt Screenshot (PNG, JPEG, WebP · max 5 MB)"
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
                                                {receiptForm.processing ? 'Sending...' : 'Send Payment Reference'}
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
                                        Online Stripe Checkout is not configured for this event yet. Please contact the
                                        organizer or check back once Stripe credentials are saved.
                                    </Card>
                                )}

                                {(event.payment_provider === 'toyyibpay' || event.payment_provider === 'billplz') && (
                                    <Card
                                        variant="inset"
                                        padding="sm"
                                        className="mb-3.5 border-warning/20 text-xs text-ink-secondary"
                                    >
                                        Complete payment using the organizer&apos;s instructions above and quote your
                                        order reference <span className="font-mono text-ink">{order.reference}</span>.
                                        Your QR passes unlock automatically once payment is confirmed.
                                    </Card>
                                )}

                                {site?.sandboxEnabled && event.payment_provider === 'sandbox' && (
                                    <div className="mb-3 text-xs font-medium uppercase tracking-wider text-warning-text/80">
                                        Demo Sandbox Payment (fires real idempotent webhook)
                                    </div>
                                )}
                                <div className="flex flex-wrap items-center gap-2.5">
                                    {event.payment_provider === 'stripe' && stripeConfigured && stripeCheckoutUrl && (
                                        <Button variant="primary" disabled={paying} onClick={startStripeCheckout}>
                                            <CreditCard className="h-4 w-4" />
                                            <span>{paying ? 'Redirecting to Stripe...' : 'Pay with Stripe'}</span>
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
                                                <span>Pay via DuitNow QR (Sandbox)</span>
                                            </Button>

                                            <Button
                                                variant="secondary"
                                                disabled={paying}
                                                onClick={() => simulatePay('fpx_sandbox')}
                                            >
                                                <CreditCard className="h-4 w-4" />
                                                <span>Pay via FPX / Gateway (Sandbox)</span>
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
                                        Cancel &amp; Release Seats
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
                                    This order has been <strong>voided</strong> by the organizer. Its QR passes are no
                                    longer valid for entry.
                                </div>
                                {order.void_reason && (
                                    <div className="text-xs text-danger-text/90">Reason: {order.void_reason}</div>
                                )}
                            </div>
                        </Banner>
                    )}

                    {(order.status === 'expired' || order.status === 'cancelled') && (
                        <Banner tone="danger" className="mt-6 flex items-center gap-3 p-5">
                            <XCircle className="h-5 w-5 shrink-0 text-danger" />
                            <div>
                                This order was <strong>{order.status}</strong> and its {order.quantity} ticket(s) have
                                been atomically returned to the tier pool.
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
                                        HMAC-SHA256 signed QR passes · Provider:{' '}
                                        <strong className="font-mono">{order.payment_provider ?? 'free'}</strong>
                                    </span>
                                </div>
                                {order.payment_ref && (
                                    <span className="font-mono text-brand-soft/80">Ref: {order.payment_ref}</span>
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
                title="Cancel order and release seats?"
                description={`This will cancel order ${order.reference} and immediately return ${order.quantity} ticket(s) back to the ${tier.name} pool.`}
                confirmLabel="Cancel & Release Seats"
                cancelLabel="Keep Seats"
                confirmVariant="danger"
                processing={cancelling}
            />
        </AppLayout>
    );
}
