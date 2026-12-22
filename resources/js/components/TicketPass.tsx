import { formatEventDate, type EventRecord, type TicketRecord, type TicketTier } from '../types/ticketing';
import QrCode from './QrCode';
import { Badge, CopyButton } from './ui';

interface TicketPassProps {
    ticket: TicketRecord;
    index: number;
    event: EventRecord;
    tier: TicketTier;
    locale: string;
}

export default function TicketPass({ ticket, index, event, tier, locale }: TicketPassProps) {
    return (
        <article className="ticket-pass relative flex flex-col overflow-hidden rounded-2xl border border-line bg-surface-inset">
            <div className="flex items-center justify-between gap-2 px-5 pt-4 pb-3 text-xs">
                <span className="font-mono text-ink-muted tabular-nums">
                    PASS #{index + 1} · {ticket.code}
                </span>
                {ticket.checked_in_at ? (
                    <Badge tone="warning">Checked In</Badge>
                ) : (
                    <Badge tone="success">Valid Entry</Badge>
                )}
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
                    <div className="mt-0.5 text-xs text-ink-muted">
                        {tier.name} · {event.venue}
                    </div>
                    <div className="mt-0.5 text-xs text-ink-subtle">{formatEventDate(event.starts_at, locale)}</div>
                </div>

                <CopyButton
                    value={ticket.qr_payload}
                    label="Copy Signed QR Token"
                    copiedLabel="Copied signed TK1 token!"
                    ariaLabel={`Copy signed QR token for pass ${ticket.code}`}
                    variant="subtle"
                    size="sm"
                    fullWidth
                    className="print-hide mt-4 font-mono text-[11px]"
                />
            </div>
        </article>
    );
}
