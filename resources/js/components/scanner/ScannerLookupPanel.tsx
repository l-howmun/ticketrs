import { CheckCircle2, CloudUpload, RotateCcw, Search, ShieldAlert } from 'lucide-react';

import type { UseI18nResult } from '../../lib/i18n';
import type { EventSessionRecord, OfflineManifest, ScannerAttendee } from '../../types/ticketing';
import { Badge, Button, Card, Input } from '../ui';

export interface ScannerLookupPanelProps {
    searchQuery: string;
    onSearchQueryChange: (value: string) => void;
    attendeesCount: number;
    totalAttendees: number;
    hasMoreAttendees: boolean;
    manifest: OfflineManifest | null;
    isOnline: boolean;
    remoteLoading: boolean;
    remoteCount: number | null;
    remoteTotal: number | null;
    filteredAttendees: ScannerAttendee[];
    activeSession: EventSessionRecord | null;
    submitting: boolean;
    t: UseI18nResult['t'];
    onCheckIn: (code: string) => void;
    onCancelQueued: (code: string, sessionId: number | null) => void;
    onRequestUndo: (target: {
        code: string;
        attendeeName: string;
        sessionId: number | null;
        sessionName: string | null;
    }) => void;
}

export function ScannerLookupPanel({
    searchQuery,
    onSearchQueryChange,
    attendeesCount,
    totalAttendees,
    hasMoreAttendees,
    manifest,
    isOnline,
    remoteLoading,
    remoteCount,
    remoteTotal,
    filteredAttendees,
    activeSession,
    submitting,
    t,
    onCheckIn,
    onCancelQueued,
    onRequestUndo,
}: ScannerLookupPanelProps) {
    return (
        <div role="tabpanel" aria-labelledby="scanner-tab-lookup" className="space-y-3">
            <search>
                <label htmlFor="scanner-attendee-search" className="sr-only">
                    {t('Search attendees')}
                </label>
                <div className="relative">
                    <Search
                        aria-hidden="true"
                        className="pointer-events-none absolute top-3.5 left-3.5 h-4 w-4 text-ink-subtle"
                    />
                    <Input
                        id="scanner-attendee-search"
                        name="q"
                        type="search"
                        enterKeyHint="search"
                        spellCheck={false}
                        value={searchQuery}
                        onChange={(e) => onSearchQueryChange(e.target.value)}
                        placeholder={t('Search attendee name, email, or ticket code...')}
                        className="min-h-11 pl-10"
                    />
                </div>
            </search>

            {!manifest && hasMoreAttendees && !searchQuery.trim() && (
                <p className="text-[11px] text-ink-subtle">
                    {t(
                        'Showing latest :loaded of :total tickets. Type a name, email, or code to search all attendees.',
                        {
                            loaded: attendeesCount,
                            total: totalAttendees,
                        },
                    )}
                </p>
            )}
            {manifest?.truncated && !isOnline && (
                <p className="text-[11px] text-warning-soft">
                    {t(
                        'Offline cache holds the first :cached of :total tickets. Reconnect to search remaining attendees.',
                        {
                            cached: manifest.tickets.length,
                            total: manifest.total_tickets,
                        },
                    )}
                </p>
            )}
            {remoteLoading && <p className="text-[11px] text-ink-muted">{t('Searching all attendees...')}</p>}
            {!remoteLoading && remoteCount !== null && remoteTotal !== null && remoteTotal > remoteCount && (
                <p className="text-[11px] text-ink-subtle">
                    {t('Showing top :shown of :total matches — refine your search.', {
                        shown: remoteCount,
                        total: remoteTotal,
                    })}
                </p>
            )}

            <div className="space-y-2">
                {filteredAttendees.length === 0 ? (
                    <p className="py-12 text-center text-xs text-ink-subtle">{t('No matching attendees found.')}</p>
                ) : (
                    filteredAttendees.map((attendee) => (
                        <Card
                            key={attendee.code}
                            padding="none"
                            className="flex flex-wrap items-center justify-between gap-3 p-3.5"
                        >
                            <div className="min-w-0 flex-1">
                                <div className="truncate text-sm font-semibold text-ink">{attendee.attendee_name}</div>
                                <div className="truncate font-mono text-[11px] text-ink-muted">
                                    {attendee.code} · {attendee.tier_name}
                                </div>
                            </div>

                            <div className="flex shrink-0 items-center gap-2">
                                {attendee.is_voided ? (
                                    <Badge tone="danger" size="md">
                                        <ShieldAlert className="h-3.5 w-3.5" />
                                        {t('Voided')}
                                    </Badge>
                                ) : attendee.ineligible_reason ? (
                                    <Badge tone="danger" size="md">
                                        <ShieldAlert className="h-3.5 w-3.5" />
                                        <span>{attendee.ineligible_reason}</span>
                                    </Badge>
                                ) : attendee.pending_offline ? (
                                    <>
                                        <Badge tone="warning" size="md">
                                            <CloudUpload className="h-3.5 w-3.5" />
                                            {t('Queued')}
                                        </Badge>
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="sm"
                                            onClick={() => onCancelQueued(attendee.code, activeSession?.id ?? null)}
                                            className="min-h-11 rounded-xl px-3"
                                        >
                                            {t('Cancel Queued')}
                                        </Button>
                                    </>
                                ) : attendee.checked_in_at ? (
                                    <>
                                        <Badge tone="success" size="md">
                                            <CheckCircle2 className="h-3.5 w-3.5" />
                                            {t('Admitted')}
                                        </Badge>
                                        {isOnline && (
                                            <Button
                                                type="button"
                                                variant="ghost"
                                                size="sm"
                                                onClick={() =>
                                                    onRequestUndo({
                                                        code: attendee.code,
                                                        attendeeName: attendee.attendee_name,
                                                        sessionId: activeSession?.id ?? null,
                                                        sessionName: activeSession?.name ?? null,
                                                    })
                                                }
                                                className="min-h-11 rounded-xl px-3"
                                            >
                                                <RotateCcw className="h-3.5 w-3.5" />
                                                <span>{t('Undo')}</span>
                                            </Button>
                                        )}
                                    </>
                                ) : (
                                    <Button
                                        variant="primary"
                                        size="sm"
                                        disabled={submitting}
                                        onClick={() => onCheckIn(attendee.code)}
                                        className="min-h-11 rounded-xl px-4"
                                    >
                                        {t('Check In')}
                                    </Button>
                                )}
                            </div>
                        </Card>
                    ))
                )}
            </div>
        </div>
    );
}
