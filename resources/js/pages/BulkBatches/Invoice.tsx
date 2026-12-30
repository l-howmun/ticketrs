import { Head, usePage } from '@inertiajs/react';
import { Download, Printer } from 'lucide-react';

import { Badge, Button, ButtonAnchor, Card } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import {
    formatEventDate,
    formatEventSchedule,
    formatMoney,
    formatTaxPct,
    type BulkBatchStatus,
    type EventRecord,
    type SharedPageProps,
    type TicketTier,
} from '../../types/ticketing';

interface Props {
    batch: {
        code: string;
        status: BulkBatchStatus;
        company_name: string;
        contact_name: string;
        contact_email: string;
        billing_tax_id: string | null;
        billing_address: string | null;
        purchase_order_ref: string | null;
        notes: string | null;
        quantity: number;
        claimed_count: number;
        unit_price_sen: number;
        tax_sen?: number;
        total_sen: number;
        due_at: string | null;
        paid_at: string | null;
        created_at: string;
    };
    event: EventRecord;
    tier: TicketTier;
    orderReference: string;
    paymentRef: string | null;
    paymentInstructions: string | null;
    paymentQrUrl: string | null;
    invoicePdfUrl: string;
    issuer: {
        name: string;
        email: string | null;
        taxId?: string | null;
        address?: string | null;
    };
    brandColor?: string | null;
}

function statusTone(status: BulkBatchStatus): 'warning' | 'success' | 'danger' | 'neutral' {
    switch (status) {
        case 'invoiced':
            return 'warning';
        case 'paid':
            return 'success';
        case 'voided':
            return 'danger';
        case 'cancelled':
            return 'neutral';
    }
}

export default function Invoice({
    batch,
    event,
    tier,
    orderReference,
    paymentRef,
    paymentInstructions,
    paymentQrUrl,
    invoicePdfUrl,
    issuer,
    brandColor = null,
}: Props) {
    const { props } = usePage<SharedPageProps>();
    const locale = props.site?.defaultLocale ?? 'en-MY';
    const siteName = props.site?.name ?? 'TicketRS';

    return (
        <AppLayout brandColor={brandColor}>
            <Head title={`Invoice ${batch.code} — ${siteName}`} />

            <div className="mx-auto max-w-3xl">
                <div className="print-hide mb-4 flex items-center justify-end gap-2">
                    <ButtonAnchor href={invoicePdfUrl} variant="secondary" size="sm">
                        <Download aria-hidden="true" className="h-3.5 w-3.5" />
                        <span>Download PDF</span>
                    </ButtonAnchor>
                    <Button type="button" variant="subtle" size="sm" onClick={() => window.print()}>
                        <Printer aria-hidden="true" className="h-3.5 w-3.5" />
                        <span>Print</span>
                    </Button>
                </div>

                <Card variant="default" padding="lg" className="space-y-6 rounded-3xl">
                    <div className="flex flex-wrap items-start justify-between gap-4 border-b border-line pb-5">
                        <div>
                            <div className="font-mono text-xs font-semibold uppercase tracking-wider text-ink-subtle">
                                Company Invoice
                            </div>
                            <h1 className="mt-1 font-mono text-2xl font-bold text-ink tabular-nums">{batch.code}</h1>
                            <div className="mt-1 font-mono text-xs text-ink-muted tabular-nums">
                                Order Ref: {orderReference}
                            </div>
                        </div>

                        <div className="flex flex-col items-end gap-2">
                            <Badge tone={statusTone(batch.status)} className="uppercase">
                                {batch.status}
                            </Badge>
                            <div className="text-xs text-ink-muted">
                                Issued {formatEventDate(batch.created_at, locale, event.timezone)}
                            </div>
                            {batch.due_at && (
                                <div className="text-xs text-ink-secondary">
                                    Due {formatEventDate(batch.due_at, locale, event.timezone)}
                                </div>
                            )}
                            {batch.paid_at && (
                                <div className="text-xs text-brand-text">
                                    Paid {formatEventDate(batch.paid_at, locale, event.timezone)}
                                </div>
                            )}
                        </div>
                    </div>

                    <div className="grid gap-6 sm:grid-cols-2">
                        <div>
                            <div className="text-[11px] font-semibold uppercase tracking-wider text-ink-subtle">
                                Issued By
                            </div>
                            <div className="mt-1.5 text-sm font-semibold text-ink">{issuer.name}</div>
                            {issuer.email && <div className="text-xs text-ink-muted">{issuer.email}</div>}
                            {issuer.taxId && (
                                <div className="mt-1 font-mono text-xs text-ink-muted">
                                    Tax / Reg ID: {issuer.taxId}
                                </div>
                            )}
                            {issuer.address && (
                                <div className="mt-1 whitespace-pre-line text-xs text-ink-muted">{issuer.address}</div>
                            )}
                        </div>

                        <div>
                            <div className="text-[11px] font-semibold uppercase tracking-wider text-ink-subtle">
                                Bill To
                            </div>
                            <div className="mt-1.5 text-sm font-semibold text-ink">{batch.company_name}</div>
                            <div className="text-xs text-ink-secondary">
                                Attn: {batch.contact_name} ({batch.contact_email})
                            </div>
                            {batch.billing_tax_id && (
                                <div className="mt-1 font-mono text-xs text-ink-muted">
                                    Tax / Reg ID: {batch.billing_tax_id}
                                </div>
                            )}
                            {batch.billing_address && (
                                <div className="mt-1 whitespace-pre-line text-xs text-ink-muted">
                                    {batch.billing_address}
                                </div>
                            )}
                            {batch.purchase_order_ref && (
                                <div className="mt-1 font-mono text-xs text-ink-secondary">
                                    PO Ref: {batch.purchase_order_ref}
                                </div>
                            )}
                        </div>
                    </div>

                    <div className="overflow-x-auto rounded-xl border border-line">
                        <table className="w-full text-left text-sm">
                            <thead className="border-b border-line bg-surface-inset text-[11px] uppercase tracking-wider text-ink-subtle">
                                <tr>
                                    <th className="px-4 py-2.5 font-semibold">Description</th>
                                    <th className="px-4 py-2.5 text-right font-semibold">Qty</th>
                                    <th className="px-4 py-2.5 text-right font-semibold">Unit Price</th>
                                    <th className="px-4 py-2.5 text-right font-semibold">Amount</th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr className="border-b border-line/60">
                                    <td className="px-4 py-3">
                                        <div className="font-medium text-ink">
                                            {event.title} — {tier.name}
                                        </div>
                                        <div className="mt-0.5 text-xs text-ink-muted">
                                            {formatEventSchedule(
                                                event.starts_at,
                                                event.ends_at,
                                                event.timezone,
                                                locale,
                                            )}{' '}
                                            · {event.venue}, {event.city}
                                        </div>
                                    </td>
                                    <td className="px-4 py-3 text-right font-mono tabular-nums">{batch.quantity}</td>
                                    <td className="px-4 py-3 text-right font-mono tabular-nums">
                                        {formatMoney(batch.unit_price_sen, event.currency, locale, 'FREE')}
                                    </td>
                                    <td className="px-4 py-3 text-right font-mono font-semibold text-ink tabular-nums">
                                        {formatMoney(
                                            batch.unit_price_sen * batch.quantity,
                                            event.currency,
                                            locale,
                                            'FREE',
                                        )}
                                    </td>
                                </tr>
                            </tbody>
                            <tfoot className="bg-surface-inset">
                                {(batch.tax_sen ?? 0) > 0 && (
                                    <tr className="border-b border-line/60 text-xs text-ink-muted">
                                        <td colSpan={3} className="px-4 py-2 text-right">
                                            {event.tax_inclusive
                                                ? `${event.tax_label || 'Tax'} (${formatTaxPct(event.tax_rate_bps ?? 0)}%, included)`
                                                : `${event.tax_label || 'Tax'} (${formatTaxPct(event.tax_rate_bps ?? 0)}%)`}
                                        </td>
                                        <td className="px-4 py-2 text-right font-mono tabular-nums text-ink">
                                            {formatMoney(batch.tax_sen ?? 0, event.currency, locale, 'FREE')}
                                        </td>
                                    </tr>
                                )}
                                <tr>
                                    <td colSpan={3} className="px-4 py-3 text-right text-sm font-semibold text-ink">
                                        {batch.status === 'paid' ? 'Total Paid' : 'Total Due'}
                                    </td>
                                    <td className="px-4 py-3 text-right font-mono text-base font-bold text-brand-text tabular-nums">
                                        {formatMoney(batch.total_sen, event.currency, locale, 'FREE')}
                                    </td>
                                </tr>
                            </tfoot>
                        </table>
                    </div>

                    <div className="grid gap-4 sm:grid-cols-2">
                        <Card variant="inset" padding="sm" className="space-y-1.5 text-xs text-ink-secondary">
                            <div className="font-semibold text-ink">Payment Information</div>
                            {batch.status === 'paid' ? (
                                <div className="font-mono text-brand-text tabular-nums">
                                    Paid · Ref: {paymentRef ?? batch.code}
                                </div>
                            ) : paymentInstructions ? (
                                <div className="whitespace-pre-line">{paymentInstructions}</div>
                            ) : (
                                <div>Please contact the organizer to arrange bank transfer settlement.</div>
                            )}
                            {batch.notes && <div className="pt-1 text-ink-muted">Notes: {batch.notes}</div>}
                        </Card>

                        <Card variant="inset" padding="sm" className="flex items-center justify-between gap-3 text-xs">
                            <div>
                                <div className="font-semibold text-ink">Seat Allocation</div>
                                <div className="mt-1 font-mono text-ink-secondary tabular-nums">
                                    {batch.claimed_count} / {batch.quantity} claimed
                                </div>
                            </div>
                            {batch.status !== 'paid' && paymentQrUrl && (
                                <div className="rounded-lg bg-white p-1.5">
                                    <img
                                        src={paymentQrUrl}
                                        alt="Payment QR code"
                                        className="h-16 w-16 object-contain"
                                    />
                                </div>
                            )}
                        </Card>
                    </div>
                </Card>
            </div>
        </AppLayout>
    );
}
