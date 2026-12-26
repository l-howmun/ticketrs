import { Head, Link, useForm } from '@inertiajs/react';
import { ArrowLeft, CalendarPlus, Printer, ShieldCheck, XCircle } from 'lucide-react';
import { useState } from 'react';

import OrderStatusBadge from '../../components/OrderStatusBadge';
import TicketPass from '../../components/TicketPass';
import { Banner, Button, ButtonAnchor, Card, ConfirmDialog, Field, Input } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { useI18n } from '../../lib/i18n';
import type { EventRecord, OrderStatus, TicketRecord, TicketTier } from '../../types/ticketing';

interface Props {
    event: EventRecord;
    tier: TicketTier;
    ticket: TicketRecord;
    orderStatus: OrderStatus;
    orderVoidReason: string | null;
    calendarUrl: string | null;
    appleWalletUrl?: string | null;
    googleWalletUrl?: string | null;
    updateUrl: string | null;
    transferUrl: string | null;
    maxTransfers: number;
    brandColor?: string | null;
}

export default function Show({
    event,
    tier,
    ticket,
    orderStatus,
    orderVoidReason,
    calendarUrl,
    appleWalletUrl = null,
    googleWalletUrl = null,
    updateUrl,
    transferUrl,
    maxTransfers,
    brandColor = null,
}: Props) {
    const { t, intlLocale } = useI18n();

    const [editOpen, setEditOpen] = useState(false);
    const [transferOpen, setTransferOpen] = useState(false);

    const editForm = useForm({
        attendee_name: ticket.attendee_name,
        attendee_email: ticket.attendee_email,
    });
    const transferForm = useForm({
        to_name: '',
        to_email: '',
    });

    function openEdit() {
        editForm.setData({
            attendee_name: ticket.attendee_name,
            attendee_email: ticket.attendee_email,
        });
        editForm.clearErrors();
        setEditOpen(true);
    }

    function openTransfer() {
        transferForm.reset();
        transferForm.clearErrors();
        setTransferOpen(true);
    }

    function submitEdit() {
        if (!updateUrl) {
            return;
        }
        editForm.put(updateUrl, {
            preserveScroll: true,
            onSuccess: () => setEditOpen(false),
        });
    }

    function submitTransfer() {
        if (!transferUrl) {
            return;
        }
        transferForm.post(transferUrl, {
            preserveScroll: true,
            onSuccess: () => setTransferOpen(false),
        });
    }

    const transferCount = ticket.transfer_count ?? 0;

    return (
        <AppLayout brandColor={brandColor}>
            <Head title={t('Pass :code — :title', { code: ticket.code, title: event.title })} />

            <div className="mx-auto max-w-2xl">
                <div className="print-hide mb-6 flex flex-wrap items-center justify-between gap-3">
                    <Link
                        href={`/events/${event.slug}`}
                        className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                    >
                        <ArrowLeft className="h-4 w-4" />
                        <span>{t('Back to :title', { title: event.title })}</span>
                    </Link>

                    {orderStatus === 'paid' && (
                        <div className="flex flex-wrap items-center gap-2">
                            {calendarUrl && (
                                <ButtonAnchor href={calendarUrl} download variant="secondary" size="sm">
                                    <CalendarPlus className="h-3.5 w-3.5" />
                                    <span>{t('Add to Calendar (.ics)')}</span>
                                </ButtonAnchor>
                            )}
                            <Button variant="secondary" size="sm" onClick={() => window.print()}>
                                <Printer className="h-3.5 w-3.5" />
                                <span>{t('Print Pass')}</span>
                            </Button>
                        </div>
                    )}
                </div>

                <Card variant="default" padding="lg" className="rounded-3xl">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div>
                            <div className="font-mono text-xs text-ink-muted tabular-nums">
                                {t('PASS :code', { code: ticket.code })}
                            </div>
                            <h1 className="mt-1 text-2xl font-semibold tracking-tight text-ink">{event.title}</h1>
                            <p className="mt-1 text-sm text-ink-muted">
                                {tier.name} · {event.venue}, {event.city}
                            </p>
                        </div>
                        <OrderStatusBadge status={orderStatus} />
                    </div>

                    {orderStatus === 'voided' && (
                        <Banner tone="danger" className="mt-6 flex items-start gap-3 p-5">
                            <XCircle className="mt-0.5 h-5 w-5 shrink-0 text-danger" />
                            <div className="space-y-1">
                                <div>
                                    {t(
                                        "This ticket's order has been voided by the organizer. This QR pass is no longer valid for entry.",
                                    )}
                                </div>
                                {orderVoidReason && (
                                    <div className="text-xs text-danger-text/90">
                                        {t('Reason: :reason', { reason: orderVoidReason })}
                                    </div>
                                )}
                            </div>
                        </Banner>
                    )}

                    {orderStatus === 'paid' && (
                        <div className="mt-6 space-y-5">
                            <Banner
                                tone="success"
                                className="print-hide flex flex-wrap items-center justify-between gap-2 text-xs"
                            >
                                <div className="flex items-center gap-2">
                                    <ShieldCheck className="h-4 w-4 shrink-0 text-brand-text" />
                                    <span>{t('HMAC-SHA256 signed individual pass')}</span>
                                </div>
                                <span className="font-mono text-brand-soft/80 tabular-nums">
                                    {t('Transfers: :used/:max', { used: transferCount, max: maxTransfers })}
                                </span>
                            </Banner>

                            <TicketPass
                                ticket={ticket}
                                index={0}
                                event={event}
                                tier={tier}
                                locale={intlLocale}
                                appleWalletUrl={appleWalletUrl}
                                googleWalletUrl={googleWalletUrl}
                                onEdit={updateUrl ? openEdit : undefined}
                                onTransfer={transferUrl ? openTransfer : undefined}
                            />

                            {!ticket.checked_in_at && transferCount >= maxTransfers && (
                                <p className="print-hide text-center text-xs text-ink-subtle">
                                    {t(
                                        'This ticket has reached the :max self-service transfer limit. Contact the organizer if you need further assistance.',
                                        { max: maxTransfers },
                                    )}
                                </p>
                            )}
                        </div>
                    )}
                </Card>
            </div>

            <ConfirmDialog
                open={editOpen}
                onClose={() => {
                    if (!editForm.processing) {
                        setEditOpen(false);
                    }
                }}
                onConfirm={submitEdit}
                title={t('Edit attendee details')}
                description={t('Update the name or email printed on pass :code. The QR code stays the same.', {
                    code: ticket.code,
                })}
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
                open={transferOpen}
                onClose={() => {
                    if (!transferForm.processing) {
                        setTransferOpen(false);
                    }
                }}
                onConfirm={submitTransfer}
                title={t('Transfer this pass?')}
                description={t(
                    'This immediately invalidates pass :code and emails a fresh QR code and private pass link to the new attendee.',
                    { code: ticket.code },
                )}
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
                        hint={t('They will receive the fresh QR pass and calendar invite.')}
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
