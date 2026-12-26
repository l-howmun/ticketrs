import { Head, router, usePage } from '@inertiajs/react';
import jsQR from 'jsqr';
import {
    AlertTriangle,
    ArrowLeft,
    Camera,
    CameraOff,
    CheckCircle2,
    CloudUpload,
    Download,
    Layers,
    MapPin,
    QrCode,
    RefreshCw,
    RotateCcw,
    Search,
    Shield,
    ShieldAlert,
    Users,
    Wifi,
    WifiOff,
    X,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';

import { Badge, Banner, Button, ButtonLink, Card, cn, ConfirmDialog, Field, Input, Select } from '../../components/ui';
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
                    setNetworkError(`Sync paused (HTTP ${response.status}). Offline scans remain safely queued.`);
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
                            ? `Already checked in on another device (${res.checked_in_at}).`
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
                                : 'Unknown Attendee'),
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
                if (totalAdmitted > 0) parts.push(`${totalAdmitted} admitted`);
                if (totalAlready > 0) parts.push(`${totalAlready} already scanned`);
                if (totalRejected > 0) parts.push(`${totalRejected} rejected`);
                setSyncNotice(`Synced offline queue: ${parts.join(', ')}.`);
                await refreshManifest();
                router.reload({ only: ['attendees', 'stats', 'sessions'] });
            }
        } catch {
            setNetworkError('Connection lost during sync. Offline scans remain queued and will retry automatically.');
        } finally {
            syncingRef.current = false;
            setSyncing(false);
        }
    }, [event.id, persistConflicts, persistQueue, refreshManifest, syncUrl]);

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
                    setNetworkError('Network unavailable — verified against cached passes and queued for sync.');
                } else {
                    playFeedback(false);
                    setNetworkError(
                        'Network error while verifying ticket, and no offline pass cache is downloaded yet.',
                    );
                }
            } finally {
                setSubmitting(false);
            }
        },
        [checkInUrl, event.id, handleOfflineCheckIn, playFeedback],
    );

    const handleCancelQueued = useCallback(
        (code: string, sessionId: number | null) => {
            const next = pendingScansRef.current.filter(
                (item) => !(item.code === code && (item.event_session_id ?? null) === sessionId),
            );
            persistQueue(next);
            setUndoNotice({
                tone: 'info',
                message: `Removed queued offline check-in for ${code}.`,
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
        [persistQueue],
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
                        ? `Check-in reversed for ${json.attendee_name} (${json.code}) in ${json.session_name}.`
                        : `Check-in reversed for ${json.attendee_name} (${json.code}).`,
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
                message: 'Could not reverse check-in while offline. Reconnect and try again.',
            });
            setUndoTarget(null);
            setUndoReason('');
        } finally {
            setUndoSubmitting(false);
        }
    }, [event.id, undoReason, undoTarget, undoUrl]);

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
                'Camera requires HTTPS on mobile browsers. Use the Attendee Lookup tab or paste a TK1 token below.',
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
                        ? `Requires ${activeSession.allowed_tier_name ?? 'restricted tier'}`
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
    }, [activeSession, mergedAttendees, pendingScans, remoteAttendees, searchQuery]);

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

    function handleTabKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
        if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight' && event.key !== 'Home' && event.key !== 'End') {
            return;
        }
        event.preventDefault();
        const nextTab: 'camera' | 'lookup' =
            event.key === 'Home' ? 'camera' : event.key === 'End' ? 'lookup' : tab === 'camera' ? 'lookup' : 'camera';
        selectTab(nextTab);
        (nextTab === 'camera' ? cameraTabRef : lookupTabRef).current?.focus();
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
            <Head title={`Door Scanner · ${event.title}`} />

            <header className="sticky top-0 z-20 border-b border-line bg-canvas/95 px-4 py-3 backdrop-blur-md">
                <div className="mx-auto flex max-w-xl items-center justify-between gap-2">
                    <div className="min-w-0">
                        <div className="flex items-center gap-2">
                            {!isSignedVolunteer && (
                                <ButtonLink
                                    href={`/dashboard/events/${event.slug}`}
                                    variant="ghost"
                                    size="icon"
                                    aria-label="Back to event"
                                >
                                    <ArrowLeft className="h-4 w-4" />
                                </ButtonLink>
                            )}
                            <span className="truncate text-sm font-semibold text-ink">{event.title}</span>
                        </div>
                        <div className="mt-0.5 text-[11px] text-ink-muted">
                            {activeSession
                                ? `Session: ${activeSession.name}`
                                : isSignedVolunteer
                                  ? 'Volunteer Signed Scanner Pass'
                                  : 'Organizer Mobile Scanner'}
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
                            <span>{isOnline ? 'Online' : 'Offline Mode'}</span>
                        </Badge>
                        {manifest ? (
                            <span className="font-mono text-[11px] text-ink-subtle tabular-nums">
                                Cached {manifest.tickets.length} passes
                                {manifest.truncated ? ' (partial)' : ''} · {formatShortTime(manifest.generated_at)}
                            </span>
                        ) : (
                            <span className="text-[11px] text-ink-subtle">Offline cache not ready</span>
                        )}
                    </div>

                    <div className="flex items-center gap-1.5">
                        {pendingScans.length > 0 && (
                            <Button
                                type="button"
                                variant="brand-outline"
                                size="xs"
                                disabled={!isOnline || syncing}
                                onClick={() => void syncPendingScans()}
                                className="min-h-8 font-mono tabular-nums"
                            >
                                <CloudUpload className={cn('h-3.5 w-3.5', syncing && 'motion-safe:animate-pulse')} />
                                <span>{syncing ? 'Syncing...' : `Sync ${pendingScans.length}`}</span>
                            </Button>
                        )}
                        {isOnline && (
                            <Button
                                type="button"
                                variant="ghost"
                                size="xs"
                                disabled={manifestSyncing}
                                onClick={() => void refreshManifest()}
                                aria-label="Refresh offline pass cache"
                                className="min-h-8"
                            >
                                <RefreshCw
                                    className={cn('h-3.5 w-3.5', manifestSyncing && 'motion-safe:animate-spin')}
                                />
                                <span className="sr-only sm:not-sr-only">Refresh</span>
                            </Button>
                        )}
                        {installPrompt && (
                            <Button
                                type="button"
                                variant="subtle"
                                size="xs"
                                onClick={() => void handleInstallApp()}
                                className="min-h-8"
                            >
                                <Download className="h-3.5 w-3.5" />
                                <span>Install App</span>
                            </Button>
                        )}
                    </div>
                </div>
            </header>

            <main className="mx-auto flex w-full max-w-xl flex-1 flex-col gap-4 p-4">
                {availableSessions.length > 0 && (
                    <Card padding="none" className="space-y-2 p-3.5">
                        <div className="flex items-center gap-2 text-xs font-semibold text-ink">
                            <Layers aria-hidden="true" className="h-4 w-4 text-brand-text" />
                            <label htmlFor="scanner-session-select">Check-In Station</label>
                        </div>
                        <Select
                            id="scanner-session-select"
                            name="event_session_id"
                            value={activeSession ? String(activeSession.id) : ''}
                            onChange={(e) => handleStationChange(e.target.value)}
                            className="min-h-11 text-xs"
                        >
                            <option value="">
                                Main Entrance ({stats.checkedIn}/{stats.issued})
                            </option>
                            {availableSessions.map((session) => (
                                <option key={session.id} value={String(session.id)}>
                                    {session.name} ({session.checked_in_count}/{session.eligible_count})
                                    {session.allowed_tier_name ? ` · ${session.allowed_tier_name} only` : ''}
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
                                        <span>{activeSession.allowed_tier_name} only</span>
                                    </Badge>
                                )}
                            </div>
                        )}
                    </Card>
                )}

                <div
                    role="tablist"
                    aria-label="Scanner check-in mode"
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
                        <span>QR Camera</span>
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
                        <span className="tabular-nums">Name Lookup ({lookupCount})</span>
                    </button>
                </div>

                {networkError && (
                    <Banner
                        tone="warning"
                        role="status"
                        className="flex items-start justify-between gap-3 p-3.5 text-xs"
                    >
                        <div className="flex items-start gap-2">
                            <WifiOff className="mt-0.5 h-4 w-4 shrink-0 text-warning" />
                            <span>{networkError}</span>
                        </div>
                        <button
                            type="button"
                            onClick={() => setNetworkError(null)}
                            aria-label="Dismiss network notice"
                            className="shrink-0 rounded-lg p-1 text-ink-muted hover:text-ink"
                        >
                            <X className="h-3.5 w-3.5" />
                        </button>
                    </Banner>
                )}

                {syncNotice && (
                    <Banner
                        tone="success"
                        role="status"
                        className="flex items-start justify-between gap-3 p-3.5 text-xs"
                    >
                        <div className="flex items-start gap-2">
                            <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-brand-text" />
                            <span>{syncNotice}</span>
                        </div>
                        <button
                            type="button"
                            onClick={() => setSyncNotice(null)}
                            aria-label="Dismiss sync notice"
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
                                <span className="tabular-nums">Offline Sync Conflicts ({syncConflicts.length})</span>
                            </div>
                            <Button type="button" variant="ghost" size="xs" onClick={() => persistConflicts([])}>
                                Dismiss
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
                            onClick={() => setUndoNotice(null)}
                            aria-label="Dismiss undo notice"
                            className="shrink-0 rounded-lg p-1 text-ink-muted hover:text-ink"
                        >
                            <X className="h-3.5 w-3.5" />
                        </button>
                    </Banner>
                )}

                {lastResult && (
                    <ScanResultBanner
                        result={lastResult}
                        isOnline={isOnline}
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
                                        Point your phone&apos;s rear camera at an attendee&apos;s QR ticket for instant
                                        check-in — works seamlessly offline once passes are cached.
                                    </p>
                                    <Button
                                        variant="primary"
                                        size="lg"
                                        onClick={() => void startCamera()}
                                        className="mt-5 min-h-11 rounded-2xl px-6"
                                    >
                                        <Camera className="h-4 w-4" />
                                        <span>Start Rear Camera</span>
                                    </Button>
                                </div>
                            )}
                        </div>

                        {cameraActive && (
                            <Button variant="danger" size="md" onClick={stopCamera} className="min-h-11 rounded-2xl">
                                <CameraOff className="h-4 w-4" />
                                <span>Pause Camera</span>
                            </Button>
                        )}

                        {cameraError && <p className="text-xs text-warning-soft">{cameraError}</p>}

                        <form onSubmit={handleManualSubmit} className="flex gap-2">
                            <label htmlFor="scanner-manual-payload" className="sr-only">
                                Ticket token or code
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
                                placeholder="Paste TK1... token or TKT-... code"
                                className="min-h-11 flex-1 text-xs"
                            />
                            <Button
                                type="submit"
                                variant="secondary"
                                size="md"
                                disabled={submitting || !manualPayload.trim()}
                                className="min-h-11"
                            >
                                {submitting ? '...' : 'Verify'}
                            </Button>
                        </form>
                    </div>
                ) : (
                    <div role="tabpanel" aria-labelledby="scanner-tab-lookup" className="space-y-3">
                        <search>
                            <label htmlFor="scanner-attendee-search" className="sr-only">
                                Search attendees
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
                                    onChange={(e) => setSearchQuery(e.target.value)}
                                    placeholder="Search attendee name, email, or ticket code..."
                                    className="min-h-11 pl-10"
                                />
                            </div>
                        </search>

                        {!manifest && hasMoreAttendees && !searchQuery.trim() && (
                            <p className="text-[11px] text-ink-subtle">
                                Showing latest {attendees.length} of {totalAttendees} tickets. Type a name, email, or
                                code to search all attendees.
                            </p>
                        )}
                        {manifest?.truncated && !isOnline && (
                            <p className="text-[11px] text-warning-soft">
                                Offline cache holds the first {manifest.tickets.length} of {manifest.total_tickets}{' '}
                                tickets. Reconnect to search remaining attendees.
                            </p>
                        )}
                        {remoteLoading && <p className="text-[11px] text-ink-muted">Searching all attendees...</p>}
                        {!remoteLoading &&
                            remoteAttendees !== null &&
                            remoteTotal !== null &&
                            remoteTotal > remoteAttendees.length && (
                                <p className="text-[11px] text-ink-subtle">
                                    Showing top {remoteAttendees.length} of {remoteTotal} matches — refine your search.
                                </p>
                            )}

                        <div className="space-y-2">
                            {filteredAttendees.length === 0 ? (
                                <p className="py-12 text-center text-xs text-ink-subtle">
                                    No matching attendees found.
                                </p>
                            ) : (
                                filteredAttendees.map((attendee) => (
                                    <Card
                                        key={attendee.code}
                                        padding="none"
                                        className="flex flex-wrap items-center justify-between gap-3 p-3.5"
                                    >
                                        <div className="min-w-0 flex-1">
                                            <div className="truncate text-sm font-semibold text-ink">
                                                {attendee.attendee_name}
                                            </div>
                                            <div className="truncate font-mono text-[11px] text-ink-muted">
                                                {attendee.code} · {attendee.tier_name}
                                            </div>
                                        </div>

                                        <div className="flex shrink-0 items-center gap-2">
                                            {attendee.is_voided ? (
                                                <Badge tone="danger" size="md">
                                                    <ShieldAlert className="h-3.5 w-3.5" />
                                                    Voided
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
                                                        Queued
                                                    </Badge>
                                                    <Button
                                                        type="button"
                                                        variant="ghost"
                                                        size="sm"
                                                        onClick={() =>
                                                            handleCancelQueued(attendee.code, activeSession?.id ?? null)
                                                        }
                                                        className="min-h-11 rounded-xl px-3"
                                                    >
                                                        Cancel Queued
                                                    </Button>
                                                </>
                                            ) : attendee.checked_in_at ? (
                                                <>
                                                    <Badge tone="success" size="md">
                                                        <CheckCircle2 className="h-3.5 w-3.5" />
                                                        Admitted
                                                    </Badge>
                                                    {isOnline && (
                                                        <Button
                                                            type="button"
                                                            variant="ghost"
                                                            size="sm"
                                                            onClick={() => {
                                                                setUndoReason('');
                                                                setUndoTarget({
                                                                    code: attendee.code,
                                                                    attendeeName: attendee.attendee_name,
                                                                    sessionId: activeSession?.id ?? null,
                                                                    sessionName: activeSession?.name ?? null,
                                                                });
                                                            }}
                                                            className="min-h-11 rounded-xl px-3"
                                                        >
                                                            <RotateCcw className="h-3.5 w-3.5" />
                                                            <span>Undo</span>
                                                        </Button>
                                                    )}
                                                </>
                                            ) : (
                                                <Button
                                                    variant="primary"
                                                    size="sm"
                                                    disabled={submitting}
                                                    onClick={() => void submitPayload(attendee.code)}
                                                    className="min-h-11 rounded-xl px-4"
                                                >
                                                    Check In
                                                </Button>
                                            )}
                                        </div>
                                    </Card>
                                ))
                            )}
                        </div>
                    </div>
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
                title={undoTarget?.sessionName ? `Undo ${undoTarget.sessionName} check-in?` : 'Undo check-in?'}
                description={
                    undoTarget
                        ? undoTarget.sessionName
                            ? `This resets ${undoTarget.sessionName} check-in for ${undoTarget.attendeeName} (${undoTarget.code}). Main entrance check-in is unaffected.`
                            : `This resets check-in for ${undoTarget.attendeeName} (${undoTarget.code}) so the pass can be scanned again. The reversal is recorded in the audit log.`
                        : ''
                }
                confirmLabel="Undo Check-In"
                processing={undoSubmitting}
            >
                <Field label="Reason (optional)" hint="Recorded in the event check-in audit log.">
                    <Input
                        name="undo_reason"
                        type="text"
                        maxLength={255}
                        value={undoReason}
                        onChange={(e) => setUndoReason(e.target.value)}
                        placeholder="e.g. Scanned wrong ticket in line"
                    />
                </Field>
            </ConfirmDialog>
        </div>
    );
}

function ScanResultBanner({
    result,
    isOnline,
    onUndo,
}: {
    result: CheckInResponse;
    isOnline: boolean;
    onUndo?: () => void;
}) {
    if (result.outcome === 'admitted') {
        const showUndo = onUndo && (result.offline || isOnline);
        return (
            <Banner tone="success" emphasis="strong" role="status" className="p-4">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="flex items-start gap-3">
                        <CheckCircle2 className="h-7 w-7 shrink-0 text-brand-text" />
                        <div>
                            <div className="text-base font-bold text-success-text">
                                {result.offline ? 'ADMITTED · OFFLINE QUEUED' : 'ADMITTED'}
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
                            <span>{result.offline ? 'Cancel Queued' : 'Undo'}</span>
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
                                ALREADY SCANNED{result.session_name ? ` · ${result.session_name.toUpperCase()}` : ''}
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
                            <span>Undo</span>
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
                            DENIED · WRONG TIER{result.session_name ? ` · ${result.session_name.toUpperCase()}` : ''}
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
                        DENIED · {result.outcome.replaceAll('_', ' ').toUpperCase()}
                    </div>
                    <div className="text-xs text-danger-text/90">{result.reason}</div>
                </div>
            </div>
        </Banner>
    );
}

function formatShortTime(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) {
        return iso;
    }
    return parsed.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}
