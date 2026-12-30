import { ArrowLeft, CloudUpload, Download, Globe, RefreshCw, Wifi, WifiOff } from 'lucide-react';

import type { UseI18nResult } from '../../lib/i18n';
import type { EventSessionRecord, OfflineManifest } from '../../types/ticketing';
import { Badge, Button, ButtonLink, cn } from '../ui';

export interface ScannerStatusBarProps {
    eventSlug: string;
    eventTitle: string;
    activeSession: EventSessionRecord | null;
    isSignedVolunteer: boolean;
    effectiveCheckedIn: number;
    baseIssued: number;
    pct: number;
    isOnline: boolean;
    manifest: OfflineManifest | null;
    manifestSyncing: boolean;
    pendingCount: number;
    syncing: boolean;
    canInstallApp: boolean;
    i18n: UseI18nResult;
    onSyncPending: () => void;
    onRefreshManifest: () => void;
    onInstallApp: () => void;
    onLocaleChange: (nextLocale: string) => void;
}

export function ScannerStatusBar({
    eventSlug,
    eventTitle,
    activeSession,
    isSignedVolunteer,
    effectiveCheckedIn,
    baseIssued,
    pct,
    isOnline,
    manifest,
    manifestSyncing,
    pendingCount,
    syncing,
    canInstallApp,
    i18n,
    onSyncPending,
    onRefreshManifest,
    onInstallApp,
    onLocaleChange,
}: ScannerStatusBarProps) {
    const { t, locale, availableLocales } = i18n;

    return (
        <header className="sticky top-0 z-20 border-b border-line bg-canvas/95 px-4 py-3 backdrop-blur-md">
            <div className="mx-auto flex max-w-xl items-center justify-between gap-2">
                <div className="min-w-0">
                    <div className="flex items-center gap-2">
                        {!isSignedVolunteer && (
                            <ButtonLink
                                href={`/dashboard/events/${eventSlug}`}
                                variant="ghost"
                                size="icon"
                                aria-label={t('Back to event')}
                            >
                                <ArrowLeft className="h-4 w-4" />
                            </ButtonLink>
                        )}
                        <span className="truncate text-sm font-semibold text-ink">{eventTitle}</span>
                    </div>
                    <div className="mt-0.5 text-[11px] text-ink-muted">
                        {activeSession
                            ? t('Session: :name', { name: activeSession.name })
                            : isSignedVolunteer
                              ? t('Volunteer Signed Scanner Pass')
                              : t('Organizer Mobile Scanner')}
                    </div>
                </div>

                <Badge tone="brand" size="md" mono className="shrink-0 font-semibold">
                    {effectiveCheckedIn}/{baseIssued} ({pct}%)
                </Badge>
            </div>

            <div className="mx-auto mt-2.5 flex max-w-xl flex-wrap items-center justify-between gap-2 border-t border-line/70 pt-2">
                <div className="flex flex-wrap items-center gap-2">
                    <Badge tone={isOnline ? 'success' : 'warning'} size="sm">
                        {isOnline ? <Wifi className="h-3 w-3" /> : <WifiOff className="h-3 w-3" />}
                        <span>{isOnline ? t('Online') : t('Offline Mode')}</span>
                    </Badge>
                    {manifest ? (
                        <span className="font-mono text-[11px] text-ink-subtle tabular-nums">
                            {manifest.truncated
                                ? t('Cached :count passes (partial)', { count: manifest.tickets.length })
                                : t('Cached :count passes', { count: manifest.tickets.length })}{' '}
                            · {formatShortTime(manifest.generated_at, i18n.intlLocale)}
                        </span>
                    ) : (
                        <span className="text-[11px] text-ink-subtle">{t('Offline cache not ready')}</span>
                    )}
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                    {availableLocales.length > 1 && (
                        <label className="relative inline-flex items-center">
                            <Globe
                                aria-hidden="true"
                                className="pointer-events-none absolute left-2 h-3.5 w-3.5 text-ink-subtle"
                            />
                            <select
                                aria-label={t('Language')}
                                value={locale}
                                onChange={(e) => onLocaleChange(e.target.value)}
                                className="h-8 cursor-pointer rounded-lg border border-line bg-surface pl-7 pr-2 text-xs font-medium text-ink-secondary transition-colors hover:border-line-strong hover:text-ink focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                            >
                                {availableLocales.map((option) => (
                                    <option key={option.code} value={option.code}>
                                        {option.label}
                                    </option>
                                ))}
                            </select>
                        </label>
                    )}
                    {pendingCount > 0 && (
                        <Button
                            type="button"
                            variant="brand-outline"
                            size="xs"
                            disabled={!isOnline || syncing}
                            onClick={onSyncPending}
                            className="min-h-8 font-mono tabular-nums"
                        >
                            <CloudUpload className={cn('h-3.5 w-3.5', syncing && 'motion-safe:animate-pulse')} />
                            <span>{syncing ? t('Syncing...') : t('Sync :count', { count: pendingCount })}</span>
                        </Button>
                    )}
                    {isOnline && (
                        <Button
                            type="button"
                            variant="ghost"
                            size="xs"
                            disabled={manifestSyncing}
                            onClick={onRefreshManifest}
                            aria-label={t('Refresh offline pass cache')}
                            className="min-h-8"
                        >
                            <RefreshCw className={cn('h-3.5 w-3.5', manifestSyncing && 'motion-safe:animate-spin')} />
                            <span className="sr-only sm:not-sr-only">{t('Refresh')}</span>
                        </Button>
                    )}
                    {canInstallApp && (
                        <Button type="button" variant="subtle" size="xs" onClick={onInstallApp} className="min-h-8">
                            <Download className="h-3.5 w-3.5" />
                            <span>{t('Install App')}</span>
                        </Button>
                    )}
                </div>
            </div>
        </header>
    );
}

function formatShortTime(iso: string, intlLocale: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) {
        return iso;
    }
    return parsed.toLocaleTimeString(intlLocale, { hour: '2-digit', minute: '2-digit' });
}
