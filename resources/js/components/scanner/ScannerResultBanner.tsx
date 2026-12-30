import { AlertTriangle, CheckCircle2, RotateCcw, ShieldAlert } from 'lucide-react';

import type { UseI18nResult } from '../../lib/i18n';
import type { CheckInResponse } from '../../types/ticketing';
import { Banner, Button } from '../ui';

export interface ScannerResultBannerProps {
    result: CheckInResponse;
    isOnline: boolean;
    t: UseI18nResult['t'];
    onUndo?: () => void;
}

export function ScannerResultBanner({ result, isOnline, t, onUndo }: ScannerResultBannerProps) {
    if (result.outcome === 'admitted') {
        const showUndo = onUndo && (result.offline || isOnline);
        return (
            <Banner tone="success" emphasis="strong" role="status" className="p-4">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="flex items-start gap-3">
                        <CheckCircle2 className="h-7 w-7 shrink-0 text-brand-text" />
                        <div>
                            <div className="text-base font-bold text-success-text">
                                {result.offline ? t('ADMITTED · OFFLINE QUEUED') : t('ADMITTED')}
                                {result.session_name ? ` · ${result.session_name.toUpperCase()}` : ''}
                            </div>
                            <div className="text-sm font-medium text-ink">
                                {result.attendee_name} · {result.tier_name}
                            </div>
                            <div className="font-mono text-xs text-success-text/80">{result.code}</div>
                        </div>
                    </div>
                    {showUndo && (
                        <Button type="button" variant="subtle" size="sm" onClick={onUndo} className="min-h-11 shrink-0">
                            <RotateCcw className="h-3.5 w-3.5" />
                            <span>{result.offline ? t('Cancel Queued') : t('Undo')}</span>
                        </Button>
                    )}
                </div>
            </Banner>
        );
    }

    if (result.outcome === 'already_checked_in') {
        const showUndo = onUndo && !result.offline && isOnline;
        return (
            <Banner tone="warning" emphasis="strong" role="alert" className="p-4">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="flex items-start gap-3">
                        <AlertTriangle className="h-7 w-7 shrink-0 text-warning" />
                        <div>
                            <div className="text-base font-bold text-warning-text">
                                {t('ALREADY SCANNED')}
                                {result.session_name ? ` · ${result.session_name.toUpperCase()}` : ''}
                            </div>
                            <div className="text-sm font-medium text-ink">
                                {result.attendee_name} ({result.tier_name})
                            </div>
                            <div className="font-mono text-xs text-warning-text/80">{result.code}</div>
                        </div>
                    </div>
                    {showUndo && (
                        <Button type="button" variant="subtle" size="sm" onClick={onUndo} className="min-h-11 shrink-0">
                            <RotateCcw className="h-3.5 w-3.5" />
                            <span>{t('Undo')}</span>
                        </Button>
                    )}
                </div>
            </Banner>
        );
    }

    if (result.outcome === 'wrong_tier') {
        return (
            <Banner tone="danger" emphasis="strong" role="alert" className="p-4">
                <div className="flex items-start gap-3">
                    <ShieldAlert className="h-7 w-7 shrink-0 text-danger" />
                    <div>
                        <div className="text-base font-bold text-danger-text">
                            {t('DENIED · WRONG TIER')}
                            {result.session_name ? ` · ${result.session_name.toUpperCase()}` : ''}
                        </div>
                        <div className="text-sm font-medium text-ink">
                            {result.attendee_name} ({result.tier_name})
                        </div>
                        <div className="text-xs text-danger-text/90">{result.reason}</div>
                    </div>
                </div>
            </Banner>
        );
    }

    return (
        <Banner tone="danger" emphasis="strong" role="alert" className="p-4">
            <div className="flex items-start gap-3">
                <ShieldAlert className="h-7 w-7 shrink-0 text-danger" />
                <div>
                    <div className="text-base font-bold text-danger-text">
                        {t('DENIED · :outcome', {
                            outcome: result.outcome.replaceAll('_', ' ').toUpperCase(),
                        })}
                    </div>
                    <div className="text-xs text-danger-text/90">{result.reason}</div>
                </div>
            </div>
        </Banner>
    );
}
