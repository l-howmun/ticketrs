import { Head, router, usePage } from '@inertiajs/react';
import jsQR from 'jsqr';
import { Camera, CameraOff, Layers, MapPin, QrCode, Shield, Users } from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';

import { ScannerHistoryPanel } from '../../components/scanner/ScannerHistoryPanel';
import { ScannerLookupPanel } from '../../components/scanner/ScannerLookupPanel';
import { ScannerResultBanner } from '../../components/scanner/ScannerResultBanner';
import { ScannerStatusBar } from '../../components/scanner/ScannerStatusBar';
import { Badge, Button, Card, cn, ConfirmDialog, Field, Input, Select } from '../../components/ui';
import { useI18n } from '../../lib/i18n';
import {
    loadCachedManifest,
    loadPendingScans,
    loadSyncConflicts,
    mergeAttendeesWithOfflineState,
    saveCachedManifest,
    savePendingScans,
    saveSyncConflicts,
    verifyOfflineScan,
} from '../../support/scannerOffline';
import {
    applyBrandColor,
    type CheckInResponse,
    type EventRecord,
    type EventSessionRecord,
    type OfflineManifest,
    type PendingOfflineScan,
    type ScannerAttendee,
    type SharedPageProps,
    type SyncConflict,
    type UndoCheckInResponse,
} from '../../types/ticketing';

interface BeforeInstallPromptEvent extends Event {
    prompt: () => Promise<void>;
    userChoice: Promise<{ outcome: 'accepted' | 'dismissed' }>;
}

interface SyncBatchResponse {
    results: Array<CheckInResponse & { client_id: string }>;
    summary: {
        admitted: number;
        already_checked_in: number;
        rejected: number;
    };
    stats: {
        issued: number;
        checkedIn: number;
    };
    sessions?: EventSessionRecord[];
}

const MAX_SYNC_BATCH = 200;

interface Props {
    event: EventRecord;
    attendees: ScannerAttendee[];
    sessions?: EventSessionRecord[];
    totalAttendees: number;
    hasMoreAttendees: boolean;
    checkInUrl: string;
    lookupUrl: string;
    manifestUrl: string;
    syncUrl: string;
    undoUrl: string;
    isSignedVolunteer: boolean;
    brandColor?: string | null;
    stats: {
        issued: number;
        checkedIn: number;
    };
}

export default function Scanner({
    event,
    attendees,
    sessions = [],
    totalAttendees,
    hasMoreAttendees,
    checkInUrl,
    lookupUrl,
    manifestUrl,
    syncUrl,
    undoUrl,
    isSignedVolunteer,
    brandColor = null,
    stats,
}: Props) {
    const page = usePage<SharedPageProps>();
    const i18n = useI18n();
    const { t, locale } = i18n;
    const effectiveBrandColor = brandColor ?? page.props.site?.brandColor ?? null;
    const [tab, setTab] = useState<'camera' | 'lookup'>('camera');
    const [activeSessionId, setActiveSessionId] = useState<number | null>(() => {
        if (typeof window === 'undefined') {
            return null;
        }
        const raw = new URLSearchParams(window.location.search).get('session');
        if (!raw) {
            return null;
        }
        const parsed = Number.parseInt(raw, 10);
        if (!Number.isFinite(parsed) || parsed <= 0) {
            return null;
        }
        return sessions.some((session) => session.id === parsed) ? parsed : null;
    });
    const [manualPayload, setManualPayload] = useState('');
    const [searchQuery, setSearchQuery] = useState('');
    const [remoteAttendees, setRemoteAttendees] = useState<ScannerAttendee[] | null>(null);
    const [remoteTotal, setRemoteTotal] = useState<number | null>(null);
    const [remoteLoading, setRemoteLoading] = useState(false);

    const [isOnline, setIsOnline] = useState(() => (typeof navigator === 'undefined' ? true : navigator.onLine));
    const [manifest, setManifest] = useState<OfflineManifest | null>(() => loadCachedManifest(event.id));
    const [pendingScans, setPendingScans] = useState<PendingOfflineScan[]>(() => loadPendingScans(event.id));
    const [syncConflicts, setSyncConflicts] = useState<SyncConflict[]>(() => loadSyncConflicts(event.id));
    const [manifestSyncing, setManifestSyncing] = useState(false);
    const [syncing, setSyncing] = useState(false);
    const [syncNotice, setSyncNotice] = useState<string | null>(null);
    const [networkError, setNetworkError] = useState<string | null>(null);
    const [installPrompt, setInstallPrompt] = useState<BeforeInstallPromptEvent | null>(null);

    const [submitting, setSubmitting] = useState(false);
    const [lastResult, setLastResult] = useState<CheckInResponse | null>(null);
    const [undoTarget, setUndoTarget] = useState<{
        code: string;
        attendeeName: string;
        sessionId: number | null;
        sessionName: string | null;
    } | null>(null);
    const [undoReason, setUndoReason] = useState('');
    const [undoSubmitting, setUndoSubmitting] = useState(false);
    const [undoNotice, setUndoNotice] = useState<{ tone: 'info' | 'danger'; message: string } | null>(null);

    const [cameraActive, setCameraActive] = useState(false);
    const [cameraError, setCameraError] = useState<string | null>(null);

    const availableSessions = useMemo(
        () => (sessions.length > 0 ? sessions : (manifest?.sessions ?? [])),
        [manifest, sessions],
    );
    const activeSession = useMemo(
        () => availableSessions.find((session) => session.id === activeSessionId) ?? null,
        [activeSessionId, availableSessions],
    );

    const videoRef = useRef<HTMLVideoElement | null>(null);
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const streamRef = useRef<MediaStream | null>(null);
    const audioCtxRef = useRef<AudioContext | null>(null);
    const cameraTabRef = useRef<HTMLButtonElement | null>(null);
    const lookupTabRef = useRef<HTMLButtonElement | null>(null);
    const cooldownRef = useRef<{ value: string; until: number }>({ value: '', until: 0 });
    const manifestRef = useRef<OfflineManifest | null>(manifest);
    const pendingScansRef = useRef<PendingOfflineScan[]>(pendingScans);
    const activeSessionRef = useRef<EventSessionRecord | null>(activeSession);
    const syncingRef = useRef(false);

    useEffect(() => {
        applyBrandColor(effectiveBrandColor);
    }, [effectiveBrandColor]);

    useEffect(() => {
        manifestRef.current = manifest;
    }, [manifest]);

    useEffect(() => {
        pendingScansRef.current = pendingScans;
    }, [pendingScans]);

    useEffect(() => {
        activeSessionRef.current = activeSession;
    }, [activeSession]);

    useEffect(() => {
        if (typeof navigator !== 'undefined' && 'serviceWorker' in navigator) {
            void navigator.serviceWorker.register('/scanner-sw.js').catch(() => {
                // Service worker registration is optional (e.g. non-HTTPS dev).
            });
        }

        const handleBeforeInstallPrompt = (e: Event) => {
            e.preventDefault();
            setInstallPrompt(e as BeforeInstallPromptEvent);
        };
        const handleInstalled = () => {
            setInstallPrompt(null);
        };

        window.addEventListener('beforeinstallprompt', handleBeforeInstallPrompt);
        window.addEventListener('appinstalled', handleInstalled);
        return () => {
            window.removeEventListener('beforeinstallprompt', handleBeforeInstallPrompt);
            window.removeEventListener('appinstalled', handleInstalled);
        };
    }, []);

    const persistQueue = useCallback(
        (next: PendingOfflineScan[]) => {
            pendingScansRef.current = next;
            setPendingScans(next);
            savePendingScans(event.id, next);
        },
        [event.id],
    );

    const persistConflicts = useCallback(
        (next: SyncConflict[]) => {
            setSyncConflicts(next);
            saveSyncConflicts(event.id, next);
        },
        [event.id],
    );

    const refreshManifest = useCallback(async () => {
        if (typeof navigator !== 'undefined' && !navigator.onLine) {
            return;
        }
        setManifestSyncing(true);
        try {
            const response = await fetch(manifestUrl, {
                method: 'GET',
                headers: { Accept: 'application/json' },
            });
            if (!response.ok) {
                return;
            }
            const data = (await response.json()) as OfflineManifest;
            manifestRef.current = data;
            setManifest(data);
            saveCachedManifest(event.id, data);
        } catch {
            // Keep existing cached manifest on transient network failure.
        } finally {
            setManifestSyncing(false);
        }
    }, [event.id, manifestUrl]);

    const syncPendingScans = useCallback(async () => {
        if (syncingRef.current || pendingScansRef.current.length === 0) {
            return;
        }
        if (typeof navigator !== 'undefined' && !navigator.onLine) {
            return;
        }

        syncingRef.current = true;
        setSyncing(true);
        setNetworkError(null);
        setSyncNotice(null);

        try {
            let totalAdmitted = 0;
            let totalAlready = 0;
            let totalRejected = 0;
            const newConflicts: SyncConflict[] = [];
            let remaining = [...pendingScansRef.current];

            while (remaining.length > 0) {
                const batch = remaining.slice(0, MAX_SYNC_BATCH);
                const batchById = new Map(batch.map((item) => [item.client_id, item]));
                const response = await fetch(syncUrl, {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/json',
                        Accept: 'application/json',
                    },
                    body: JSON.stringify({
                        scans: batch.map((item) => ({
                            client_id: item.client_id,
                            payload: item.payload,
                            scanned_at: item.scanned_at,
                            event_session_id: item.event_session_id ?? null,
                        })),
                    }),
                });

                if (!response.ok) {
                    setNetworkError(
                        t('Sync paused (HTTP :status). Offline scans remain safely queued.', {
                            status: response.status,
                        }),
                    );
                    break;
                }

                const data = (await response.json()) as SyncBatchResponse;
                totalAdmitted += data.summary.admitted;
                totalAlready += data.summary.already_checked_in;
                totalRejected += data.summary.rejected;

                const processedIds = new Set(data.results.map((r) => r.client_id));
                for (const res of data.results) {
                    if (res.outcome === 'admitted') {
                        continue;
                    }
                    const source = batchById.get(res.client_id);
                    const message =
                        res.outcome === 'already_checked_in'
                            ? t('Already checked in on another device (:time).', { time: res.checked_in_at })
                            : res.reason;
                    newConflicts.push({
                        client_id: res.client_id,
                        code:
                            source?.code ??
                            (res.outcome === 'already_checked_in' || res.outcome === 'wrong_tier'
                                ? res.code
                                : 'UNKNOWN'),
                        attendee_name:
                            source?.attendee_name ??
                            (res.outcome === 'already_checked_in' || res.outcome === 'wrong_tier'
                                ? res.attendee_name
                                : t('Unknown Attendee')),
                        outcome: res.outcome,
                        message,
                        session_name: source?.session_name ?? null,
                    });
                }

                remaining = remaining.filter((item) => !processedIds.has(item.client_id));
                persistQueue(remaining);

                if (processedIds.size === 0) {
                    break;
                }
            }

            if (newConflicts.length > 0) {
                const existing = loadSyncConflicts(event.id);
                const existingIds = new Set(existing.map((c) => c.client_id));
                persistConflicts(
                    [...newConflicts.filter((c) => !existingIds.has(c.client_id)), ...existing].slice(0, 50),
                );
            }

            if (totalAdmitted > 0 || totalAlready > 0 || totalRejected > 0) {
                const parts: string[] = [];
                if (totalAdmitted > 0) parts.push(t(':count admitted', { count: totalAdmitted }));
                if (totalAlready > 0) parts.push(t(':count already scanned', { count: totalAlready }));
                if (totalRejected > 0) parts.push(t(':count rejected', { count: totalRejected }));
                setSyncNotice(t('Synced offline queue: :summary.', { summary: parts.join(', ') }));
                await refreshManifest();
                router.reload({ only: ['attendees', 'stats', 'sessions'] });
            }
        } catch {
            setNetworkError(
                t('Connection lost during sync. Offline scans remain queued and will retry automatically.'),
            );
        } finally {
            syncingRef.current = false;
            setSyncing(false);
        }
    }, [event.id, persistConflicts, persistQueue, refreshManifest, syncUrl, t]);

    useEffect(() => {
        const handleOnline = () => {
            setIsOnline(true);
            setNetworkError(null);
            void syncPendingScans().then(() => refreshManifest());
        };
        const handleOffline = () => {
            setIsOnline(false);
        };

        window.addEventListener('online', handleOnline);
        window.addEventListener('offline', handleOffline);

        if (navigator.onLine) {
            void refreshManifest();
            if (pendingScansRef.current.length > 0) {
                void syncPendingScans();
            }
        }

        return () => {
            window.removeEventListener('online', handleOnline);
            window.removeEventListener('offline', handleOffline);
        };
    }, [refreshManifest, syncPendingScans]);

    const playFeedback = useCallback((success: boolean) => {
        if (typeof navigator !== 'undefined' && 'vibrate' in navigator) {
            navigator.vibrate(success ? 80 : [100, 60, 100]);
        }

        try {
            const AudioCtx = window.AudioContext;
            if (!AudioCtx) {
                return;
            }
            if (!audioCtxRef.current || audioCtxRef.current.state === 'closed') {
                audioCtxRef.current = new AudioCtx();
            }
            const ctx = audioCtxRef.current;
            if (ctx.state === 'suspended') {
                void ctx.resume();
            }
            const osc = ctx.createOscillator();
            const gain = ctx.createGain();
            osc.type = 'sine';
            osc.frequency.value = success ? 880 : 240;
            gain.gain.value = 0.08;
            osc.connect(gain);
            gain.connect(ctx.destination);
            osc.start();
            osc.stop(ctx.currentTime + (success ? 0.14 : 0.28));
        } catch {
            // Audio blocked before user interaction.
        }
    }, []);

    useEffect(() => {
        return () => {
            if (audioCtxRef.current && audioCtxRef.current.state !== 'closed') {
                void audioCtxRef.current.close();
            }
        };
    }, []);

    const handleOfflineCheckIn = useCallback(
        async (trimmed: string) => {
            const outcome = await verifyOfflineScan(
                trimmed,
                event.id,
                manifestRef.current,
                pendingScansRef.current,
                activeSessionRef.current,
            );
            setLastResult(outcome.response);
            playFeedback(outcome.response.outcome === 'admitted');
            if (outcome.queued) {
                persistQueue([...pendingScansRef.current, outcome.queued]);
            }
        },
        [event.id, persistQueue, playFeedback],
    );

    const submitPayload = useCallback(
        async (raw: string) => {
            const trimmed = raw.trim();
            if (!trimmed) {
                return;
            }

            const station = activeSessionRef.current;
            setSubmitting(true);
            setUndoNotice(null);
            setNetworkError(null);
            try {
                if (typeof navigator !== 'undefined' && !navigator.onLine) {
                    await handleOfflineCheckIn(trimmed);
                    return;
                }

                const response = await fetch(checkInUrl, {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/json',
                        Accept: 'application/json',
                    },
                    body: JSON.stringify({
                        payload: trimmed,
                        event_session_id: station?.id ?? null,
                    }),
                });

                const json = (await response.json()) as CheckInResponse;
                setLastResult(json);
                playFeedback(json.outcome === 'admitted');

                if (json.outcome === 'admitted') {
                    const sessionId = json.session_id ?? null;
                    const sessionKey = sessionId !== null ? String(sessionId) : null;
                    setRemoteAttendees((prev) =>
                        prev
                            ? prev.map((a) => {
                                  if (a.code !== json.code) {
                                      return a;
                                  }
                                  if (sessionKey) {
                                      return {
                                          ...a,
                                          session_check_ins: {
                                              ...a.session_check_ins,
                                              [sessionKey]: json.checked_in_at,
                                          },
                                      };
                                  }
                                  return { ...a, checked_in_at: json.checked_in_at };
                              })
                            : null,
                    );
                    if (manifestRef.current) {
                        const updatedManifest: OfflineManifest = {
                            ...manifestRef.current,
                            stats: sessionKey
                                ? manifestRef.current.stats
                                : {
                                      ...manifestRef.current.stats,
                                      checkedIn: manifestRef.current.stats.checkedIn + 1,
                                  },
                            sessions: sessionKey
                                ? manifestRef.current.sessions?.map((s) =>
                                      s.id === sessionId ? { ...s, checked_in_count: s.checked_in_count + 1 } : s,
                                  )
                                : manifestRef.current.sessions,
                            tickets: manifestRef.current.tickets.map((t) => {
                                if (t.code !== json.code) {
                                    return t;
                                }
                                if (sessionKey) {
                                    return {
                                        ...t,
                                        session_check_ins: {
                                            ...t.session_check_ins,
                                            [sessionKey]: json.checked_in_at,
                                        },
                                    };
                                }
                                return { ...t, checked_in_at: json.checked_in_at };
                            }),
                        };
                        manifestRef.current = updatedManifest;
                        setManifest(updatedManifest);
                        saveCachedManifest(event.id, updatedManifest);
                    }
                    router.reload({ only: ['attendees', 'stats', 'sessions'] });
                }
            } catch {
                if (manifestRef.current) {
                    await handleOfflineCheckIn(trimmed);
                    setNetworkError(t('Network unavailable — verified against cached passes and queued for sync.'));
                } else {
                    playFeedback(false);
                    setNetworkError(
                        t('Network error while verifying ticket, and no offline pass cache is downloaded yet.'),
                    );
                }
            } finally {
                setSubmitting(false);
            }
        },
        [checkInUrl, event.id, handleOfflineCheckIn, playFeedback, t],
    );

    const handleCancelQueued = useCallback(
        (code: string, sessionId: number | null) => {
            const next = pendingScansRef.current.filter(
                (item) => !(item.code === code && (item.event_session_id ?? null) === sessionId),
            );
            persistQueue(next);
            setUndoNotice({
                tone: 'info',
                message: t('Removed queued offline check-in for :code.', { code }),
            });
            setLastResult((prev) =>
                prev &&
                prev.outcome === 'admitted' &&
                prev.offline &&
                prev.code === code &&
                (prev.session_id ?? null) === sessionId
                    ? null
                    : prev,
            );
        },
        [persistQueue, t],
    );

    const confirmUndoCheckIn = useCallback(async () => {
        if (!undoTarget) {
            return;
        }
        setUndoSubmitting(true);
        setUndoNotice(null);
        try {
            const response = await fetch(undoUrl, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                },
                body: JSON.stringify({
                    code: undoTarget.code,
                    reason: undoReason.trim() || null,
                    event_session_id: undoTarget.sessionId,
                }),
            });

            const json = (await response.json()) as UndoCheckInResponse;
            if (json.outcome === 'undone') {
                const sessionId = json.session_id ?? null;
                const sessionKey = sessionId !== null ? String(sessionId) : null;
                setRemoteAttendees((prev) =>
                    prev
                        ? prev.map((a) => {
                              if (a.code !== json.code) {
                                  return a;
                              }
                              if (sessionKey) {
                                  const nextSessions = { ...a.session_check_ins };
                                  delete nextSessions[sessionKey];
                                  return { ...a, session_check_ins: nextSessions };
                              }
                              return { ...a, checked_in_at: null };
                          })
                        : null,
                );
                if (manifestRef.current) {
                    const updatedManifest: OfflineManifest = {
                        ...manifestRef.current,
                        stats: sessionKey
                            ? manifestRef.current.stats
                            : {
                                  ...manifestRef.current.stats,
                                  checkedIn: Math.max(0, manifestRef.current.stats.checkedIn - 1),
                              },
                        sessions: sessionKey
                            ? manifestRef.current.sessions?.map((s) =>
                                  s.id === sessionId
                                      ? { ...s, checked_in_count: Math.max(0, s.checked_in_count - 1) }
                                      : s,
                              )
                            : manifestRef.current.sessions,
                        tickets: manifestRef.current.tickets.map((t) => {
                            if (t.code !== json.code) {
                                return t;
                            }
                            if (sessionKey) {
                                const nextSessions = { ...t.session_check_ins };
                                delete nextSessions[sessionKey];
                                return { ...t, session_check_ins: nextSessions };
                            }
                            return { ...t, checked_in_at: null };
                        }),
                    };
                    manifestRef.current = updatedManifest;
                    setManifest(updatedManifest);
                    saveCachedManifest(event.id, updatedManifest);
                }
                setLastResult((prev) =>
                    prev &&
                    (prev.outcome === 'admitted' || prev.outcome === 'already_checked_in') &&
                    prev.code === json.code &&
                    (prev.session_id ?? null) === sessionId
                        ? null
                        : prev,
                );
                setUndoNotice({
                    tone: 'info',
                    message: json.session_name
                        ? t('Check-in reversed for :name (:code) in :session.', {
                              name: json.attendee_name,
                              code: json.code,
                              session: json.session_name,
                          })
                        : t('Check-in reversed for :name (:code).', {
                              name: json.attendee_name,
                              code: json.code,
                          }),
                });
                router.reload({ only: ['attendees', 'stats', 'sessions'] });
            } else {
                setUndoNotice({
                    tone: 'danger',
                    message: json.reason,
                });
            }
            setUndoTarget(null);
            setUndoReason('');
        } catch {
            setUndoNotice({
                tone: 'danger',
                message: t('Could not reverse check-in while offline. Reconnect and try again.'),
            });
            setUndoTarget(null);
            setUndoReason('');
        } finally {
            setUndoSubmitting(false);
        }
    }, [event.id, t, undoReason, undoTarget, undoUrl]);

    const stopCamera = useCallback(() => {
        if (streamRef.current) {
            for (const track of streamRef.current.getTracks()) {
                track.stop();
            }
            streamRef.current = null;
        }
        setCameraActive(false);
    }, []);

    async function startCamera() {
        setCameraError(null);
        try {
            const stream = await navigator.mediaDevices.getUserMedia({
                video: { facingMode: { ideal: 'environment' } },
            });
            streamRef.current = stream;
            if (videoRef.current) {
                videoRef.current.srcObject = stream;
                await videoRef.current.play();
            }
            setCameraActive(true);
        } catch {
            setCameraError(
                t('Camera requires HTTPS on mobile browsers. Use the Attendee Lookup tab or paste a TK1 token below.'),
            );
        }
    }

    useEffect(() => {
        if (!cameraActive || tab !== 'camera') {
            return;
        }

        let cancelled = false;
        let timeoutId: number | null = null;

        const scheduleNext = () => {
            if (!cancelled && document.visibilityState === 'visible') {
                timeoutId = window.setTimeout(scanFrame, 120);
            }
        };

        const scanFrame = () => {
            if (cancelled || document.visibilityState !== 'visible') {
                return;
            }

            const video = videoRef.current;
            const canvas = canvasRef.current;
            if (video && canvas && video.readyState === video.HAVE_ENOUGH_DATA) {
                canvas.width = video.videoWidth;
                canvas.height = video.videoHeight;
                const ctx = canvas.getContext('2d', { willReadFrequently: true });
                if (ctx) {
                    ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
                    const imageData = ctx.getImageData(0, 0, canvas.width, canvas.height);
                    const code = jsQR(imageData.data, imageData.width, imageData.height);

                    if (code?.data) {
                        const now = Date.now();
                        if (code.data !== cooldownRef.current.value || now >= cooldownRef.current.until) {
                            cooldownRef.current = { value: code.data, until: now + 3000 };
                            void submitPayload(code.data);
                        }
                    }
                }
            }

            scheduleNext();
        };

        const handleVisibilityChange = () => {
            if (timeoutId !== null) {
                window.clearTimeout(timeoutId);
                timeoutId = null;
            }
            if (document.visibilityState === 'visible') {
                scheduleNext();
            }
        };

        document.addEventListener('visibilitychange', handleVisibilityChange);
        scheduleNext();

        return () => {
            cancelled = true;
            if (timeoutId !== null) {
                window.clearTimeout(timeoutId);
            }
            document.removeEventListener('visibilitychange', handleVisibilityChange);
        };
    }, [cameraActive, tab, submitPayload]);

    useEffect(() => () => stopCamera(), [stopCamera]);

    const hasFullOfflineManifest = manifest !== null && !manifest.truncated;

    useEffect(() => {
        if (tab !== 'lookup') {
            return;
        }
        const trimmed = searchQuery.trim();
        if (!trimmed || !hasMoreAttendees || !isOnline || hasFullOfflineManifest) {
            setRemoteAttendees(null);
            setRemoteTotal(null);
            return;
        }

        let cancelled = false;
        const timer = window.setTimeout(() => {
            setRemoteLoading(true);
            void (async () => {
                try {
                    const response = await fetch(lookupUrl, {
                        method: 'POST',
                        headers: {
                            'Content-Type': 'application/json',
                            Accept: 'application/json',
                        },
                        body: JSON.stringify({ query: trimmed }),
                    });
                    if (!cancelled && response.ok) {
                        const data = (await response.json()) as { attendees: ScannerAttendee[]; total: number };
                        setRemoteAttendees(data.attendees);
                        setRemoteTotal(data.total);
                    }
                } catch {
                    // Fall back to locally loaded/cached slice on transient network failure.
                } finally {
                    if (!cancelled) {
                        setRemoteLoading(false);
                    }
                }
            })();
        }, 250);

        return () => {
            cancelled = true;
            window.clearTimeout(timer);
        };
    }, [tab, searchQuery, hasMoreAttendees, isOnline, hasFullOfflineManifest, lookupUrl]);

    const { attendees: mergedAttendees, pendingDelta } = useMemo(
        () => mergeAttendeesWithOfflineState(attendees, manifest, pendingScans, activeSession),
        [attendees, manifest, pendingScans, activeSession],
    );

    const filteredAttendees = useMemo(() => {
        if (remoteAttendees !== null) {
            const activeSessionIdVal = activeSession ? activeSession.id : null;
            const sessionKey = activeSession ? String(activeSession.id) : null;
            const pendingByCode = new Set(
                pendingScans.filter((p) => (p.event_session_id ?? null) === activeSessionIdVal).map((p) => p.code),
            );
            return remoteAttendees.map((a) => {
                const effectiveCheckedIn = sessionKey ? (a.session_check_ins?.[sessionKey] ?? null) : a.checked_in_at;
                const ineligible_reason =
                    activeSession?.allowed_tier_id != null && a.tier_id !== activeSession.allowed_tier_id
                        ? t('Requires :tier', { tier: activeSession.allowed_tier_name ?? t('restricted tier') })
                        : null;
                return {
                    ...a,
                    checked_in_at: effectiveCheckedIn,
                    ineligible_reason,
                    pending_offline: !effectiveCheckedIn && !ineligible_reason && pendingByCode.has(a.code),
                };
            });
        }
        const q = searchQuery.trim().toLowerCase();
        if (!q) {
            return mergedAttendees;
        }
        return mergedAttendees.filter(
            (a) =>
                a.attendee_name.toLowerCase().includes(q) ||
                a.attendee_email.toLowerCase().includes(q) ||
                a.code.toLowerCase().includes(q),
        );
    }, [activeSession, mergedAttendees, pendingScans, remoteAttendees, searchQuery, t]);

    function handleStationChange(rawValue: string) {
        const nextId = rawValue ? Number.parseInt(rawValue, 10) : null;
        setActiveSessionId(nextId !== null && Number.isFinite(nextId) ? nextId : null);
        setLastResult(null);
        setUndoNotice(null);
        cooldownRef.current = { value: '', until: 0 };
    }

    function handleManualSubmit(e: FormEvent) {
        e.preventDefault();
        void submitPayload(manualPayload);
        setManualPayload('');
    }

    function selectTab(nextTab: 'camera' | 'lookup') {
        if (nextTab === 'lookup') {
            stopCamera();
        }
        setTab(nextTab);
    }

    function handleTabKeyDown(e: KeyboardEvent<HTMLButtonElement>) {
        if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight' && e.key !== 'Home' && e.key !== 'End') {
            return;
        }
        e.preventDefault();
        const nextTab: 'camera' | 'lookup' =
            e.key === 'Home' ? 'camera' : e.key === 'End' ? 'lookup' : tab === 'camera' ? 'lookup' : 'camera';
        selectTab(nextTab);
        (nextTab === 'camera' ? cameraTabRef : lookupTabRef).current?.focus();
    }

    function handleLocaleChange(nextLocale: string) {
        if (!nextLocale || nextLocale === locale) {
            return;
        }
        router.post('/locale', { locale: nextLocale }, { preserveScroll: true });
    }

    async function handleInstallApp() {
        if (!installPrompt) {
            return;
        }
        await installPrompt.prompt();
        await installPrompt.userChoice;
        setInstallPrompt(null);
    }

    const baseIssued = activeSession ? activeSession.eligible_count : stats.issued;
    const baseCheckedIn = activeSession ? activeSession.checked_in_count : stats.checkedIn;
    const effectiveCheckedIn = baseCheckedIn + pendingDelta;
    const pct = baseIssued > 0 ? Math.round((effectiveCheckedIn / baseIssued) * 100) : 0;
    const lookupCount = manifest ? manifest.tickets.length : totalAttendees;

    return (
        <div className="flex min-h-[100dvh] flex-col bg-canvas text-ink">
            <Head title={t('Door Scanner · :title', { title: event.title })} />

            <ScannerStatusBar
                eventSlug={event.slug}
                eventTitle={event.title}
                activeSession={activeSession}
                isSignedVolunteer={isSignedVolunteer}
                effectiveCheckedIn={effectiveCheckedIn}
                baseIssued={baseIssued}
                pct={pct}
                isOnline={isOnline}
                manifest={manifest}
                manifestSyncing={manifestSyncing}
                pendingCount={pendingScans.length}
                syncing={syncing}
                canInstallApp={installPrompt !== null}
                i18n={i18n}
                onSyncPending={() => void syncPendingScans()}
                onRefreshManifest={() => void refreshManifest()}
                onInstallApp={() => void handleInstallApp()}
                onLocaleChange={handleLocaleChange}
            />

            <main className="mx-auto flex w-full max-w-xl flex-1 flex-col gap-4 p-4">
                {availableSessions.length > 0 && (
                    <Card padding="none" className="space-y-2 p-3.5">
                        <div className="flex items-center gap-2 text-xs font-semibold text-ink">
                            <Layers aria-hidden="true" className="h-4 w-4 text-brand-text" />
                            <label htmlFor="scanner-session-select">{t('Check-In Station')}</label>
                        </div>
                        <Select
                            id="scanner-session-select"
                            name="event_session_id"
                            value={activeSession ? String(activeSession.id) : ''}
                            onChange={(e) => handleStationChange(e.target.value)}
                            className="min-h-11 text-xs"
                        >
                            <option value="">
                                {t('Main Entrance (:checked/:issued)', {
                                    checked: stats.checkedIn,
                                    issued: stats.issued,
                                })}
                            </option>
                            {availableSessions.map((session) => (
                                <option key={session.id} value={String(session.id)}>
                                    {session.name} ({session.checked_in_count}/{session.eligible_count})
                                    {session.allowed_tier_name
                                        ? ` · ${t(':tier only', { tier: session.allowed_tier_name })}`
                                        : ''}
                                </option>
                            ))}
                        </Select>
                        {activeSession && (activeSession.location || activeSession.allowed_tier_name) && (
                            <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-ink-muted">
                                {activeSession.location && (
                                    <Badge tone="neutral" size="sm">
                                        <MapPin className="h-3 w-3" />
                                        <span>{activeSession.location}</span>
                                    </Badge>
                                )}
                                {activeSession.allowed_tier_name && (
                                    <Badge tone="info" size="sm">
                                        <Shield className="h-3 w-3" />
                                        <span>{t(':tier only', { tier: activeSession.allowed_tier_name })}</span>
                                    </Badge>
                                )}
                            </div>
                        )}
                    </Card>
                )}

                <div
                    role="tablist"
                    aria-label={t('Scanner check-in mode')}
                    className="grid grid-cols-2 gap-1 rounded-2xl border border-line bg-surface p-1"
                >
                    <button
                        ref={cameraTabRef}
                        id="scanner-tab-camera"
                        type="button"
                        role="tab"
                        aria-selected={tab === 'camera'}
                        tabIndex={tab === 'camera' ? 0 : -1}
                        onClick={() => selectTab('camera')}
                        onKeyDown={handleTabKeyDown}
                        className={cn(
                            'flex min-h-11 cursor-pointer items-center justify-center gap-1.5 rounded-xl py-2 text-xs font-semibold transition-colors',
                            'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60',
                            tab === 'camera' ? 'bg-brand text-brand-ink' : 'text-ink-muted hover:text-ink',
                        )}
                    >
                        <QrCode aria-hidden="true" className="h-4 w-4" />
                        <span>{t('QR Camera')}</span>
                    </button>
                    <button
                        ref={lookupTabRef}
                        id="scanner-tab-lookup"
                        type="button"
                        role="tab"
                        aria-selected={tab === 'lookup'}
                        tabIndex={tab === 'lookup' ? 0 : -1}
                        onClick={() => selectTab('lookup')}
                        onKeyDown={handleTabKeyDown}
                        className={cn(
                            'flex min-h-11 cursor-pointer items-center justify-center gap-1.5 rounded-xl py-2 text-xs font-semibold transition-colors',
                            'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60',
                            tab === 'lookup' ? 'bg-brand text-brand-ink' : 'text-ink-muted hover:text-ink',
                        )}
                    >
                        <Users aria-hidden="true" className="h-4 w-4" />
                        <span className="tabular-nums">{t('Name Lookup (:count)', { count: lookupCount })}</span>
                    </button>
                </div>

                <ScannerHistoryPanel
                    networkError={networkError}
                    syncNotice={syncNotice}
                    syncConflicts={syncConflicts}
                    undoNotice={undoNotice}
                    t={t}
                    onDismissNetworkError={() => setNetworkError(null)}
                    onDismissSyncNotice={() => setSyncNotice(null)}
                    onDismissConflicts={() => persistConflicts([])}
                    onDismissUndoNotice={() => setUndoNotice(null)}
                />

                {lastResult && (
                    <ScannerResultBanner
                        result={lastResult}
                        isOnline={isOnline}
                        t={t}
                        onUndo={
                            lastResult.outcome === 'admitted' || lastResult.outcome === 'already_checked_in'
                                ? () => {
                                      const sessionId = lastResult.session_id ?? null;
                                      const sessionName = lastResult.session_name ?? null;
                                      if (lastResult.offline && lastResult.outcome === 'admitted') {
                                          handleCancelQueued(lastResult.code, sessionId);
                                      } else {
                                          setUndoReason('');
                                          setUndoTarget({
                                              code: lastResult.code,
                                              attendeeName: lastResult.attendee_name,
                                              sessionId,
                                              sessionName,
                                          });
                                      }
                                  }
                                : undefined
                        }
                    />
                )}

                {tab === 'camera' ? (
                    <div role="tabpanel" aria-labelledby="scanner-tab-camera" className="flex flex-1 flex-col gap-4">
                        <div className="relative overflow-hidden rounded-3xl border border-line bg-black">
                            <video
                                ref={videoRef}
                                muted
                                playsInline
                                className={cn(
                                    'aspect-[3/4] w-full object-cover sm:aspect-video',
                                    cameraActive ? 'block' : 'hidden',
                                )}
                            />
                            <canvas ref={canvasRef} className="hidden" />

                            {cameraActive && (
                                <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
                                    <div className="h-52 w-52 rounded-3xl border-2 border-brand-hover/80 shadow-[0_0_0_9999px_rgba(0,0,0,0.45)]" />
                                </div>
                            )}

                            {!cameraActive && (
                                <div className="flex aspect-[4/3] flex-col items-center justify-center p-6 text-center">
                                    <Camera className="h-10 w-10 text-ink-subtle" />
                                    <p className="mt-3 max-w-xs text-xs text-ink-muted">
                                        {t(
                                            "Point your phone's rear camera at an attendee's QR ticket for instant check-in — works seamlessly offline once passes are cached.",
                                        )}
                                    </p>
                                    <Button
                                        variant="primary"
                                        size="lg"
                                        onClick={() => void startCamera()}
                                        className="mt-5 min-h-11 rounded-2xl px-6"
                                    >
                                        <Camera className="h-4 w-4" />
                                        <span>{t('Start Rear Camera')}</span>
                                    </Button>
                                </div>
                            )}
                        </div>

                        {cameraActive && (
                            <Button variant="danger" size="md" onClick={stopCamera} className="min-h-11 rounded-2xl">
                                <CameraOff className="h-4 w-4" />
                                <span>{t('Pause Camera')}</span>
                            </Button>
                        )}

                        {cameraError && <p className="text-xs text-warning-soft">{cameraError}</p>}

                        <form onSubmit={handleManualSubmit} className="flex gap-2">
                            <label htmlFor="scanner-manual-payload" className="sr-only">
                                {t('Ticket token or code')}
                            </label>
                            <Input
                                id="scanner-manual-payload"
                                name="payload"
                                type="text"
                                mono
                                autoComplete="off"
                                spellCheck={false}
                                enterKeyHint="go"
                                value={manualPayload}
                                onChange={(e) => setManualPayload(e.target.value)}
                                placeholder={t('Paste TK1... token or TKT-... code')}
                                className="min-h-11 flex-1 text-xs"
                            />
                            <Button
                                type="submit"
                                variant="secondary"
                                size="md"
                                disabled={submitting || !manualPayload.trim()}
                                className="min-h-11"
                            >
                                {submitting ? '...' : t('Verify')}
                            </Button>
                        </form>
                    </div>
                ) : (
                    <ScannerLookupPanel
                        searchQuery={searchQuery}
                        onSearchQueryChange={setSearchQuery}
                        attendeesCount={attendees.length}
                        totalAttendees={totalAttendees}
                        hasMoreAttendees={hasMoreAttendees}
                        manifest={manifest}
                        isOnline={isOnline}
                        remoteLoading={remoteLoading}
                        remoteCount={remoteAttendees ? remoteAttendees.length : null}
                        remoteTotal={remoteTotal}
                        filteredAttendees={filteredAttendees}
                        activeSession={activeSession}
                        submitting={submitting}
                        t={t}
                        onCheckIn={(code) => void submitPayload(code)}
                        onCancelQueued={handleCancelQueued}
                        onRequestUndo={(target) => {
                            setUndoReason('');
                            setUndoTarget(target);
                        }}
                    />
                )}
            </main>

            <ConfirmDialog
                open={undoTarget !== null}
                onClose={() => {
                    if (!undoSubmitting) {
                        setUndoTarget(null);
                        setUndoReason('');
                    }
                }}
                onConfirm={() => void confirmUndoCheckIn()}
                title={
                    undoTarget?.sessionName
                        ? t('Undo :session check-in?', { session: undoTarget.sessionName })
                        : t('Undo check-in?')
                }
                description={
                    undoTarget
                        ? undoTarget.sessionName
                            ? t(
                                  'This resets :session check-in for :name (:code). Main entrance check-in is unaffected.',
                                  {
                                      session: undoTarget.sessionName,
                                      name: undoTarget.attendeeName,
                                      code: undoTarget.code,
                                  },
                              )
                            : t(
                                  'This resets check-in for :name (:code) so the pass can be scanned again. The reversal is recorded in the audit log.',
                                  {
                                      name: undoTarget.attendeeName,
                                      code: undoTarget.code,
                                  },
                              )
                        : ''
                }
                confirmLabel={t('Undo Check-In')}
                cancelLabel={t('Cancel')}
                processing={undoSubmitting}
            >
                <Field label={t('Reason (optional)')} hint={t('Recorded in the event check-in audit log.')}>
                    <Input
                        name="undo_reason"
                        type="text"
                        maxLength={255}
                        value={undoReason}
                        onChange={(e) => setUndoReason(e.target.value)}
                        placeholder={t('e.g. Scanned wrong ticket in line')}
                    />
                </Field>
            </ConfirmDialog>
        </div>
    );
}
