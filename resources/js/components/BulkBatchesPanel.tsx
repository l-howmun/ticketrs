import { router, useForm } from '@inertiajs/react';
import { Building2, Download, ExternalLink, FileSpreadsheet, Pause, Play, Plus, Ban, CheckCircle2 } from 'lucide-react';
import { useRef, useState, type FormEvent } from 'react';

import {
    Badge,
    Banner,
    Button,
    ButtonAnchor,
    Card,
    ConfirmDialog,
    CopyButton,
    EmptyState,
    Field,
    Input,
    SectionLabel,
    Select,
    Textarea,
} from './ui';
import {
    formatEventDate,
    formatMoney,
    isZeroDecimalCurrency,
    type BulkBatchRecord,
    type BulkBatchStatus,
    type EventRecord,
    type TicketTier,
} from '../types/ticketing';

interface Props {
    event: EventRecord;
    tiers: TicketTier[];
    batches: BulkBatchRecord[];
    locale: string;
}

function batchStatusTone(status: BulkBatchStatus): 'warning' | 'success' | 'danger' | 'neutral' {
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

export default function BulkBatchesPanel({ event, tiers, batches, locale }: Props) {
    const [showCreateForm, setShowCreateForm] = useState(false);
    const [payingCode, setPayingCode] = useState<string | null>(null);
    const [paymentRef, setPaymentRef] = useState('');
    const [paySubmitting, setPaySubmitting] = useState(false);

    const [importingCode, setImportingCode] = useState<string | null>(null);
    const csvInputRef = useRef<HTMLInputElement | null>(null);
    const importForm = useForm<{ csv_file: File | null; csv_text: string }>({
        csv_file: null,
        csv_text: '',
    });

    const [voidTarget, setVoidTarget] = useState<BulkBatchRecord | null>(null);
    const [voidReason, setVoidReason] = useState('');
    const [voidSubmitting, setVoidSubmitting] = useState(false);

    const zeroDecimal = isZeroDecimalCurrency(event.currency);
    const defaultTier = tiers[0];

    const createForm = useForm({
        ticket_tier_id: defaultTier ? String(defaultTier.id) : '',
        company_name: '',
        contact_name: '',
        contact_email: '',
        billing_tax_id: '',
        billing_address: '',
        purchase_order_ref: '',
        notes: '',
        quantity: '10',
        unit_price_major: '',
        due_at: '',
    });

    function submitCreate(e: FormEvent) {
        e.preventDefault();
        const trimmedPrice = createForm.data.unit_price_major.trim();
        let unitPriceSen: number | null = null;
        if (trimmedPrice !== '') {
            const parsed = Number(trimmedPrice);
            if (!Number.isNaN(parsed) && parsed >= 0) {
                unitPriceSen = zeroDecimal ? Math.round(parsed) : Math.round(parsed * 100);
            }
        }

        createForm.transform((values) => ({
            ticket_tier_id: Number(values.ticket_tier_id),
            company_name: values.company_name,
            contact_name: values.contact_name,
            contact_email: values.contact_email,
            billing_tax_id: values.billing_tax_id || null,
            billing_address: values.billing_address || null,
            purchase_order_ref: values.purchase_order_ref || null,
            notes: values.notes || null,
            quantity: Number(values.quantity),
            unit_price_sen: unitPriceSen,
            due_at: values.due_at || null,
        }));

        createForm.post(`/dashboard/events/${event.slug}/bulk-batches`, {
            preserveScroll: true,
            onSuccess: () => {
                createForm.reset(
                    'company_name',
                    'contact_name',
                    'contact_email',
                    'billing_tax_id',
                    'billing_address',
                    'purchase_order_ref',
                    'notes',
                    'unit_price_major',
                    'due_at',
                );
                setShowCreateForm(false);
            },
        });
    }

    function submitMarkPaid(code: string) {
        setPaySubmitting(true);
        router.post(
            `/dashboard/events/${event.slug}/bulk-batches/${code}/mark-paid`,
            { payment_ref: paymentRef.trim() || null },
            {
                preserveScroll: true,
                onFinish: () => {
                    setPaySubmitting(false);
                    setPayingCode(null);
                    setPaymentRef('');
                },
            },
        );
    }

    function toggleClaimsEnabled(batch: BulkBatchRecord) {
        router.put(
            `/dashboard/events/${event.slug}/bulk-batches/${batch.code}`,
            { claims_enabled: !batch.claims_enabled },
            { preserveScroll: true },
        );
    }

    function submitImport(e: FormEvent, code: string) {
        e.preventDefault();
        importForm.post(`/dashboard/events/${event.slug}/bulk-batches/${code}/import`, {
            forceFormData: true,
            preserveScroll: true,
            onSuccess: () => {
                importForm.reset();
                setImportingCode(null);
                if (csvInputRef.current) {
                    csvInputRef.current.value = '';
                }
            },
        });
    }

    function confirmVoid() {
        if (!voidTarget) {
            return;
        }
        setVoidSubmitting(true);
        router.post(
            `/dashboard/events/${event.slug}/bulk-batches/${voidTarget.code}/void`,
            { reason: voidReason.trim() || null },
            {
                preserveScroll: true,
                onFinish: () => {
                    setVoidSubmitting(false);
                    setVoidTarget(null);
                    setVoidReason('');
                },
            },
        );
    }

    const createErrors = createForm.errors as Record<string, string | undefined>;
    const importErrors = importForm.errors as Record<string, string | undefined>;

    return (
        <Card padding="md" className="p-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                    <div className="flex items-center gap-2">
                        <Building2 aria-hidden="true" className="h-4 w-4 text-brand-text" />
                        <SectionLabel>Sponsor &amp; Group Bulk Tickets</SectionLabel>
                        {batches.length > 0 && (
                            <Badge tone="neutral" mono>
                                {batches.length}
                            </Badge>
                        )}
                    </div>
                    <p className="mt-1 text-xs text-ink-muted">
                        Reserve 1–500 seats on a non-expiring company invoice, share a claim link, or import attendee
                        lists via CSV.
                    </p>
                </div>

                <Button type="button" variant="secondary" size="sm" onClick={() => setShowCreateForm((open) => !open)}>
                    <Plus aria-hidden="true" className="h-3.5 w-3.5" />
                    <span>{showCreateForm ? 'Close Form' : 'New Sponsor Invoice'}</span>
                </Button>
            </div>

            {showCreateForm && (
                <form
                    onSubmit={submitCreate}
                    className="mt-4 space-y-4 rounded-xl border border-line bg-surface-inset p-4"
                >
                    <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                        <Field label="Ticket Tier" error={createErrors.ticket_tier_id}>
                            <Select
                                controlSize="sm"
                                value={createForm.data.ticket_tier_id}
                                onChange={(e) => createForm.setData('ticket_tier_id', e.target.value)}
                                required
                            >
                                {tiers.map((tier) => (
                                    <option key={tier.id} value={tier.id}>
                                        {tier.name} ({tier.effective_remaining ?? tier.remaining} left)
                                    </option>
                                ))}
                            </Select>
                        </Field>

                        <Field label="Seats Quantity (1–500)" error={createErrors.quantity}>
                            <Input
                                controlSize="sm"
                                type="number"
                                min={1}
                                max={500}
                                mono
                                required
                                value={createForm.data.quantity}
                                onChange={(e) => createForm.setData('quantity', e.target.value)}
                            />
                        </Field>

                        <Field
                            label={`Unit Price Override (${event.currency})`}
                            hint="Leave blank to use tier price."
                            error={createErrors.unit_price_sen}
                        >
                            <Input
                                controlSize="sm"
                                type="number"
                                min={0}
                                step={zeroDecimal ? '1' : '0.01'}
                                mono
                                value={createForm.data.unit_price_major}
                                onChange={(e) => createForm.setData('unit_price_major', e.target.value)}
                                placeholder="Tier default"
                            />
                        </Field>

                        <Field label="Company / Sponsor Name" error={createErrors.company_name}>
                            <Input
                                controlSize="sm"
                                type="text"
                                required
                                maxLength={160}
                                value={createForm.data.company_name}
                                onChange={(e) => createForm.setData('company_name', e.target.value)}
                                placeholder="Acme Sdn. Bhd."
                            />
                        </Field>

                        <Field label="Billing Contact Name" error={createErrors.contact_name}>
                            <Input
                                controlSize="sm"
                                type="text"
                                required
                                maxLength={120}
                                value={createForm.data.contact_name}
                                onChange={(e) => createForm.setData('contact_name', e.target.value)}
                                placeholder="Siti Aminah"
                            />
                        </Field>

                        <Field label="Billing Contact Email" error={createErrors.contact_email}>
                            <Input
                                controlSize="sm"
                                type="email"
                                required
                                maxLength={160}
                                value={createForm.data.contact_email}
                                onChange={(e) => createForm.setData('contact_email', e.target.value)}
                                placeholder="finance@acme.my"
                            />
                        </Field>

                        <Field label="PO Reference (Optional)" error={createErrors.purchase_order_ref}>
                            <Input
                                controlSize="sm"
                                type="text"
                                mono
                                maxLength={80}
                                value={createForm.data.purchase_order_ref}
                                onChange={(e) => createForm.setData('purchase_order_ref', e.target.value)}
                                placeholder="PO-2026-041"
                            />
                        </Field>

                        <Field label="Tax / Reg ID (Optional)" error={createErrors.billing_tax_id}>
                            <Input
                                controlSize="sm"
                                type="text"
                                mono
                                maxLength={80}
                                value={createForm.data.billing_tax_id}
                                onChange={(e) => createForm.setData('billing_tax_id', e.target.value)}
                                placeholder="UEN / SST"
                            />
                        </Field>

                        <Field label="Invoice Due Date (Optional)" error={createErrors.due_at}>
                            <Input
                                controlSize="sm"
                                type="date"
                                value={createForm.data.due_at}
                                onChange={(e) => createForm.setData('due_at', e.target.value)}
                            />
                        </Field>
                    </div>

                    <div className="grid gap-3 sm:grid-cols-2">
                        <Field label="Company Billing Address (Optional)" error={createErrors.billing_address}>
                            <Textarea
                                rows={2}
                                maxLength={500}
                                value={createForm.data.billing_address}
                                onChange={(e) => createForm.setData('billing_address', e.target.value)}
                                placeholder="Level 10, Menara Example, Kuala Lumpur"
                            />
                        </Field>
                        <Field label="Invoice Notes (Optional)" error={createErrors.notes}>
                            <Textarea
                                rows={2}
                                maxLength={500}
                                value={createForm.data.notes}
                                onChange={(e) => createForm.setData('notes', e.target.value)}
                                placeholder="Net 30 bank transfer terms"
                            />
                        </Field>
                    </div>

                    <div className="flex justify-end gap-2">
                        <Button type="button" variant="ghost" size="sm" onClick={() => setShowCreateForm(false)}>
                            Cancel
                        </Button>
                        <Button type="submit" variant="primary" size="sm" disabled={createForm.processing}>
                            {createForm.processing ? 'Reserving...' : 'Create Invoice & Reserve Seats'}
                        </Button>
                    </div>
                </form>
            )}

            <div className="mt-4">
                {batches.length === 0 ? (
                    <EmptyState
                        title="No sponsor or group bulk batches yet."
                        description="Create a company invoice above to allocate a block of seats with a claim link and CSV attendee importer."
                    />
                ) : (
                    <div className="space-y-3">
                        {batches.map((batch) => (
                            <Card key={batch.id} variant="inset" padding="sm" className="space-y-3 p-3.5">
                                <div className="flex flex-wrap items-start justify-between gap-3">
                                    <div className="min-w-0 space-y-1">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <span className="font-mono text-xs font-semibold text-brand-text tabular-nums">
                                                {batch.code}
                                            </span>
                                            <span className="text-sm font-semibold text-ink">{batch.company_name}</span>
                                            <Badge tone={batchStatusTone(batch.status)}>{batch.status}</Badge>
                                            {batch.status === 'paid' && !batch.claims_enabled && (
                                                <Badge tone="warning">Claims Paused</Badge>
                                            )}
                                        </div>
                                        <div className="text-xs text-ink-muted">
                                            {batch.tier_name} · {batch.contact_name} ({batch.contact_email})
                                            {batch.purchase_order_ref ? ` · PO: ${batch.purchase_order_ref}` : ''}
                                        </div>
                                        <div className="flex flex-wrap items-center gap-3 font-mono text-xs text-ink-secondary tabular-nums">
                                            <span>
                                                Claimed: {batch.claimed_count} / {batch.quantity}
                                            </span>
                                            <span>
                                                Total: {formatMoney(batch.total_sen, event.currency, locale, 'FREE')}
                                            </span>
                                            {batch.due_at && (
                                                <span className="font-sans text-ink-subtle">
                                                    Due {formatEventDate(batch.due_at, locale, event.timezone)}
                                                </span>
                                            )}
                                        </div>
                                    </div>

                                    <div className="flex flex-wrap items-center gap-2">
                                        <ButtonAnchor
                                            href={batch.invoice_url}
                                            target="_blank"
                                            rel="noreferrer"
                                            variant="subtle"
                                            size="xs"
                                        >
                                            <ExternalLink aria-hidden="true" className="h-3 w-3" />
                                            <span>Invoice</span>
                                        </ButtonAnchor>

                                        <ButtonAnchor href={batch.invoice_pdf_url} variant="subtle" size="xs">
                                            <Download aria-hidden="true" className="h-3 w-3" />
                                            <span>PDF</span>
                                        </ButtonAnchor>

                                        {batch.status === 'invoiced' && (
                                            <Button
                                                type="button"
                                                variant="secondary"
                                                size="xs"
                                                onClick={() => {
                                                    setPayingCode(payingCode === batch.code ? null : batch.code);
                                                    setPaymentRef('');
                                                }}
                                            >
                                                <CheckCircle2 aria-hidden="true" className="h-3 w-3" />
                                                <span>Mark Paid</span>
                                            </Button>
                                        )}

                                        {batch.status === 'paid' && (
                                            <>
                                                <CopyButton value={batch.claim_url} label="Copy Claim Link" size="xs" />
                                                <Button
                                                    type="button"
                                                    variant="subtle"
                                                    size="xs"
                                                    onClick={() => toggleClaimsEnabled(batch)}
                                                >
                                                    {batch.claims_enabled ? (
                                                        <Pause aria-hidden="true" className="h-3 w-3" />
                                                    ) : (
                                                        <Play aria-hidden="true" className="h-3 w-3" />
                                                    )}
                                                    <span>
                                                        {batch.claims_enabled ? 'Pause Claims' : 'Resume Claims'}
                                                    </span>
                                                </Button>
                                                <Button
                                                    type="button"
                                                    variant="secondary"
                                                    size="xs"
                                                    onClick={() => {
                                                        setImportingCode(
                                                            importingCode === batch.code ? null : batch.code,
                                                        );
                                                        importForm.reset();
                                                    }}
                                                >
                                                    <FileSpreadsheet aria-hidden="true" className="h-3 w-3" />
                                                    <span>Import CSV</span>
                                                </Button>
                                            </>
                                        )}

                                        {(batch.status === 'invoiced' || batch.status === 'paid') && (
                                            <Button
                                                type="button"
                                                variant="danger-ghost"
                                                size="xs"
                                                onClick={() => {
                                                    setVoidTarget(batch);
                                                    setVoidReason('');
                                                }}
                                            >
                                                <Ban aria-hidden="true" className="h-3 w-3" />
                                                <span>{batch.status === 'invoiced' ? 'Cancel' : 'Void'}</span>
                                            </Button>
                                        )}
                                    </div>
                                </div>

                                {payingCode === batch.code && (
                                    <div className="flex flex-wrap items-center gap-2 rounded-xl border border-line bg-surface p-2.5">
                                        <Input
                                            controlSize="sm"
                                            type="text"
                                            maxLength={120}
                                            value={paymentRef}
                                            onChange={(e) => setPaymentRef(e.target.value)}
                                            placeholder="Optional bank transfer / wire reference"
                                            className="min-w-52 flex-1 text-xs"
                                        />
                                        <Button
                                            type="button"
                                            variant="primary"
                                            size="xs"
                                            disabled={paySubmitting}
                                            onClick={() => submitMarkPaid(batch.code)}
                                        >
                                            {paySubmitting ? 'Confirming...' : 'Confirm Paid'}
                                        </Button>
                                    </div>
                                )}

                                {importingCode === batch.code && (
                                    <form
                                        onSubmit={(e) => submitImport(e, batch.code)}
                                        className="space-y-3 rounded-xl border border-line bg-surface p-3"
                                    >
                                        <Banner tone="neutral" className="text-xs">
                                            Upload a UTF-8 CSV file (max 1 MB) or paste{' '}
                                            <code className="font-mono">name,email</code> rows. Imports are atomic — up
                                            to{' '}
                                            <strong className="font-mono tabular-nums">{batch.remaining_claims}</strong>{' '}
                                            seat(s) remaining.
                                        </Banner>
                                        <Field label="CSV File (Optional)" error={importErrors.csv_file}>
                                            <input
                                                ref={csvInputRef}
                                                type="file"
                                                accept=".csv,text/csv"
                                                onChange={(e) =>
                                                    importForm.setData('csv_file', e.target.files?.[0] ?? null)
                                                }
                                                className="block w-full text-xs text-ink-muted file:mr-3 file:rounded-lg file:border file:border-line-strong file:bg-surface-inset file:px-2.5 file:py-1.5 file:text-xs file:font-medium file:text-ink"
                                            />
                                        </Field>
                                        <Field label="Or Paste CSV Rows" error={importErrors.csv_text}>
                                            <Textarea
                                                rows={4}
                                                className="font-mono text-xs"
                                                value={importForm.data.csv_text}
                                                onChange={(e) => importForm.setData('csv_text', e.target.value)}
                                                placeholder={
                                                    'name,email\nAina Rahman,aina@acme.my\nBen Tan,ben@acme.my'
                                                }
                                            />
                                        </Field>
                                        <div className="flex justify-end gap-2">
                                            <Button
                                                type="button"
                                                variant="ghost"
                                                size="xs"
                                                onClick={() => setImportingCode(null)}
                                            >
                                                Cancel
                                            </Button>
                                            <Button
                                                type="submit"
                                                variant="primary"
                                                size="xs"
                                                disabled={importForm.processing}
                                            >
                                                {importForm.processing ? 'Importing...' : 'Import & Email Passes'}
                                            </Button>
                                        </div>
                                    </form>
                                )}
                            </Card>
                        ))}
                    </div>
                )}
            </div>

            <ConfirmDialog
                open={voidTarget !== null}
                onClose={() => {
                    if (!voidSubmitting) {
                        setVoidTarget(null);
                        setVoidReason('');
                    }
                }}
                onConfirm={confirmVoid}
                title={
                    voidTarget?.status === 'invoiced'
                        ? `Cancel sponsor batch ${voidTarget.code}?`
                        : `Void paid batch ${voidTarget?.code ?? ''}?`
                }
                description={
                    voidTarget?.status === 'invoiced'
                        ? `This cancels the pending company invoice and immediately restores ${voidTarget.quantity} seat(s) to inventory.`
                        : `This revokes all ${voidTarget?.claimed_count ?? 0} claimed/imported QR pass(es) and restores ${voidTarget?.quantity ?? 0} seat(s) to inventory.`
                }
                confirmLabel={voidTarget?.status === 'invoiced' ? 'Cancel Invoice' : 'Void Batch'}
                confirmVariant="danger"
                processing={voidSubmitting}
            >
                <div className="mt-3">
                    <Field label="Reason (Optional)">
                        <Input
                            controlSize="sm"
                            type="text"
                            maxLength={255}
                            value={voidReason}
                            onChange={(e) => setVoidReason(e.target.value)}
                            placeholder="e.g. Sponsor withdrew / invoice replaced"
                        />
                    </Field>
                </div>
            </ConfirmDialog>
        </Card>
    );
}
