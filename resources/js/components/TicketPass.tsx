import { ArrowRightLeft, Pencil, Wallet } from 'lucide-react';

import { useI18n } from '../lib/i18n';
import { formatEventDate, type EventRecord, type TicketRecord, type TicketTier } from '../types/ticketing';
import QrCode from './QrCode';
import { Badge, Button, ButtonAnchor, CopyButton } from './ui';

interface TicketPassProps {
    ticket: TicketRecord;
    index: number;
    event: EventRecord;
    tier: TicketTier;
    locale: string;
    appleWalletUrl?: string | null;
    googleWalletUrl?: string | null;
    onEdit?: () => void;
    onTransfer?: () => void;
}

export default function TicketPass({
    ticket,
    index,
    event,
    tier,
    locale,
    appleWalletUrl,
    googleWalletUrl,
    onEdit,
    onTransfer,
}: TicketPassProps) {
    const { t } = useI18n();
    const isMaskedTransferred = Boolean(ticket.is_transferred_away && !ticket.qr_payload);
    const hasTransfers = (ticket.transfer_count ?? 0) > 0;
    const effectiveAppleWalletUrl = appleWalletUrl ?? ticket.apple_wallet_url ?? null;
    const effectiveGoogleWalletUrl = googleWalletUrl ?? ticket.google_wallet_url ?? null;

    if (isMaskedTransferred) {
        return (
            <article className="ticket-pass relative flex flex-col overflow-hidden rounded-2xl border border-dashed border-line-strong bg-surface-inset">
                <div className="flex items-center justify-between gap-2 px-5 pt-4 pb-3 text-xs">
                    <span className="font-mono text-ink-muted tabular-nums">
                        {t('PASS #:number · :code', { number: index + 1, code: ticket.code })}
                    </span>
                    <Badge tone="info">{t('Transferred')}</Badge>
                </div>

                <div className="flex flex-1 flex-col items-center justify-center px-6 py-10 text-center">
                    <div className="flex h-12 w-12 items-center justify-center rounded-2xl border border-line bg-surface text-ink-muted">
                        <ArrowRightLeft className="h-5 w-5" />
                    </div>
                    <h3 className="mt-4 text-base font-semibold text-ink">{t('Pass transferred')}</h3>
                    <p className="mt-1.5 text-sm text-ink-secondary">{ticket.attendee_name}</p>
                    <p className="font-mono text-xs text-ink-muted">{ticket.attendee_email}</p>
                    {ticket.transferred_at && (
                        <p className="mt-2 font-mono text-[11px] text-ink-subtle tabular-nums">
                            {formatEventDate(ticket.transferred_at, locale, event.timezone)}
                        </p>
                    )}
                    <p className="mt-4 max-w-xs text-xs leading-relaxed text-ink-subtle">
                        {t(
                            'A fresh QR code and private pass link were emailed to the new holder. The previous QR pass has been revoked.',
                        )}
                    </p>
                </div>

                <div className="relative flex items-center" aria-hidden="true">
                    <span className="-ml-2.5 h-5 w-5 shrink-0 rounded-full border border-line bg-surface" />
                    <div className="w-full border-t border-dashed border-line-strong" />
                    <span className="-mr-2.5 h-5 w-5 shrink-0 rounded-full border border-line bg-surface" />
                </div>

                <div className="px-5 py-4 text-center text-xs text-ink-muted">
                    {tier.name} · {event.venue}
                </div>
            </article>
        );
    }

    return (
        <article className="ticket-pass relative flex flex-col overflow-hidden rounded-2xl border border-line bg-surface-inset">
            <div className="flex items-center justify-between gap-2 px-5 pt-4 pb-3 text-xs">
                <span className="font-mono text-ink-muted tabular-nums">
                    {t('PASS #:number · :code', { number: index + 1, code: ticket.code })}
                </span>
                <div className="flex items-center gap-1.5">
                    {hasTransfers && <Badge tone="info">{t('Transferred')}</Badge>}
                    {ticket.checked_in_at ? (
                        <Badge tone="warning">{t('Checked In')}</Badge>
                    ) : (
                        <Badge tone="success">{t('Valid Entry')}</Badge>
                    )}
                </div>
            </div>

            <div className="flex flex-col items-center px-5 pb-5 text-center">
                <QrCode value={ticket.qr_payload} size={184} />
            </div>

            {/* Perforated ticket-stub divider */}
            <div className="relative flex items-center" aria-hidden="true">
                <span className="-ml-2.5 h-5 w-5 shrink-0 rounded-full border border-line bg-surface" />
                <div className="w-full border-t border-dashed border-line-strong" />
                <span className="-mr-2.5 h-5 w-5 shrink-0 rounded-full border border-line bg-surface" />
            </div>

            <div className="flex flex-1 flex-col items-center justify-between px-5 pt-4 pb-5 text-center">
                <div>
                    <div className="text-base font-semibold text-ink">{ticket.attendee_name}</div>
                    <div className="mt-0.5 font-mono text-[11px] text-ink-subtle">{ticket.attendee_email}</div>
                    <div className="mt-1 text-xs text-ink-muted">
                        {tier.name} · {event.venue}
                    </div>
                    <div className="mt-0.5 text-xs text-ink-subtle">
                        {formatEventDate(event.starts_at, locale, event.timezone)}
                    </div>
                </div>

                <div className="print-hide mt-4 w-full space-y-2">
                    <CopyButton
                        value={ticket.qr_payload}
                        label={t('Copy Signed QR Token')}
                        copiedLabel={t('Copied signed TK1 token!')}
                        ariaLabel={t('Copy signed QR token for pass :code', { code: ticket.code })}
                        variant="subtle"
                        size="sm"
                        fullWidth
                        className="font-mono text-[11px]"
                    />

                    {(effectiveAppleWalletUrl || effectiveGoogleWalletUrl) && (
                        <div className="flex flex-wrap items-center justify-center gap-2">
                            {effectiveAppleWalletUrl && (
                                <ButtonAnchor
                                    href={effectiveAppleWalletUrl}
                                    download
                                    variant="secondary"
                                    size="xs"
                                    className="flex-1"
                                >
                                    <Wallet className="h-3 w-3" />
                                    <span>{t('Add to Apple Wallet')}</span>
                                </ButtonAnchor>
                            )}
                            {effectiveGoogleWalletUrl && (
                                <ButtonAnchor
                                    href={effectiveGoogleWalletUrl}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    variant="secondary"
                                    size="xs"
                                    className="flex-1"
                                >
                                    <Wallet className="h-3 w-3" />
                                    <span>{t('Add to Google Wallet')}</span>
                                </ButtonAnchor>
                            )}
                        </div>
                    )}

                    {(onEdit || onTransfer) && (
                        <div className="flex flex-wrap items-center justify-center gap-2">
                            {onEdit && (
                                <Button type="button" variant="ghost" size="xs" onClick={onEdit} className="flex-1">
                                    <Pencil className="h-3 w-3" />
                                    <span>{t('Edit Attendee')}</span>
                                </Button>
                            )}
                            {onTransfer && (
                                <Button type="button" variant="ghost" size="xs" onClick={onTransfer} className="flex-1">
                                    <ArrowRightLeft className="h-3 w-3" />
                                    <span>{t('Transfer Pass')}</span>
                                </Button>
                            )}
                        </div>
                    )}
                </div>
            </div>
        </article>
    );
}
