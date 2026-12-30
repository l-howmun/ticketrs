import { AlertTriangle, CheckCircle2, WifiOff, X } from 'lucide-react';

import type { UseI18nResult } from '../../lib/i18n';
import type { SyncConflict } from '../../types/ticketing';
import { Banner, Button } from '../ui';

export interface ScannerHistoryPanelProps {
    networkError: string | null;
    syncNotice: string | null;
    syncConflicts: SyncConflict[];
    undoNotice: { tone: 'info' | 'danger'; message: string } | null;
    t: UseI18nResult['t'];
    onDismissNetworkError: () => void;
    onDismissSyncNotice: () => void;
    onDismissConflicts: () => void;
    onDismissUndoNotice: () => void;
}

export function ScannerHistoryPanel({
    networkError,
    syncNotice,
    syncConflicts,
    undoNotice,
    t,
    onDismissNetworkError,
    onDismissSyncNotice,
    onDismissConflicts,
    onDismissUndoNotice,
}: ScannerHistoryPanelProps) {
    return (
        <>
            {networkError && (
                <Banner tone="warning" role="status" className="flex items-start justify-between gap-3 p-3.5 text-xs">
                    <div className="flex items-start gap-2">
                        <WifiOff className="mt-0.5 h-4 w-4 shrink-0 text-warning" />
                        <span>{networkError}</span>
                    </div>
                    <button
                        type="button"
                        onClick={onDismissNetworkError}
                        aria-label={t('Dismiss network notice')}
                        className="shrink-0 rounded-lg p-1 text-ink-muted hover:text-ink"
                    >
                        <X className="h-3.5 w-3.5" />
                    </button>
                </Banner>
            )}

            {syncNotice && (
                <Banner tone="success" role="status" className="flex items-start justify-between gap-3 p-3.5 text-xs">
                    <div className="flex items-start gap-2">
                        <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-brand-text" />
                        <span>{syncNotice}</span>
                    </div>
                    <button
                        type="button"
                        onClick={onDismissSyncNotice}
                        aria-label={t('Dismiss sync notice')}
                        className="shrink-0 rounded-lg p-1 text-ink-muted hover:text-ink"
                    >
                        <X className="h-3.5 w-3.5" />
                    </button>
                </Banner>
            )}

            {syncConflicts.length > 0 && (
                <Banner tone="warning" role="alert" className="space-y-2 p-3.5">
                    <div className="flex items-start justify-between gap-2">
                        <div className="flex items-center gap-2 text-xs font-semibold text-warning-text">
                            <AlertTriangle className="h-4 w-4 shrink-0 text-warning" />
                            <span className="tabular-nums">
                                {t('Offline Sync Conflicts (:count)', { count: syncConflicts.length })}
                            </span>
                        </div>
                        <Button type="button" variant="ghost" size="xs" onClick={onDismissConflicts}>
                            {t('Dismiss')}
                        </Button>
                    </div>
                    <ul className="space-y-1 text-xs text-ink-secondary">
                        {syncConflicts.map((conflict) => (
                            <li key={conflict.client_id} className="rounded-lg bg-surface-inset/70 px-2.5 py-1.5">
                                <span className="font-semibold text-ink">{conflict.attendee_name}</span>{' '}
                                <span className="font-mono text-[11px] text-ink-muted">({conflict.code})</span>
                                {conflict.session_name ? ` · ${conflict.session_name}` : ''} — {conflict.message}
                            </li>
                        ))}
                    </ul>
                </Banner>
            )}

            {undoNotice && (
                <Banner
                    tone={undoNotice.tone === 'danger' ? 'danger' : 'neutral'}
                    role={undoNotice.tone === 'danger' ? 'alert' : 'status'}
                    className="flex items-start justify-between gap-3 p-3.5 text-xs"
                >
                    <span>{undoNotice.message}</span>
                    <button
                        type="button"
                        onClick={onDismissUndoNotice}
                        aria-label={t('Dismiss undo notice')}
                        className="shrink-0 rounded-lg p-1 text-ink-muted hover:text-ink"
                    >
                        <X className="h-3.5 w-3.5" />
                    </button>
                </Banner>
            )}
        </>
    );
}
