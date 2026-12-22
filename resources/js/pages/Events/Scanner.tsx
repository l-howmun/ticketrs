import { Head, router, usePage } from '@inertiajs/react';
import jsQR from 'jsqr';
import {
    AlertTriangle,
    ArrowLeft,
    Camera,
    CameraOff,
    CheckCircle2,
    QrCode,
    Search,
    ShieldAlert,
    Users,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';

import { Badge, Banner, Button, ButtonLink, Card, cn, Input } from '../../components/ui';
import {
    applyBrandColor,
    type CheckInResponse,
    type EventRecord,
    type ScannerAttendee,
    type SharedPageProps,
} from '../../types/ticketing';

interface Props {
    event: EventRecord;
    attendees: ScannerAttendee[];
    totalAttendees: number;
    hasMoreAttendees: boolean;
    checkInUrl: string;
    lookupUrl: string;
    isSignedVolunteer: boolean;
    stats: {
        issued: number;
        checkedIn: number;
    };
}

export default function Scanner({
    event,
    attendees,
    totalAttendees,
    hasMoreAttendees,
    checkInUrl,
    lookupUrl,
    isSignedVolunteer,
    stats,
}: Props) {
    const page = usePage<SharedPageProps>();
    const brandColor = page.props.site?.brandColor ?? null;
    const [tab, setTab] = useState<'camera' | 'lookup'>('camera');
    const [manualPayload, setManualPayload] = useState('');
    const [searchQuery, setSearchQuery] = useState('');
    const [remoteAttendees, setRemoteAttendees] = useState<ScannerAttendee[] | null>(null);
    const [remoteTotal, setRemoteTotal] = useState<number | null>(null);
    const [remoteLoading, setRemoteLoading] = useState(false);

    useEffect(() => {
        applyBrandColor(brandColor);
    }, [brandColor]);
    const [submitting, setSubmitting] = useState(false);
    const [lastResult, setLastResult] = useState<CheckInResponse | null>(null);
    const [cameraActive, setCameraActive] = useState(false);
    const [cameraError, setCameraError] = useState<string | null>(null);

    const videoRef = useRef<HTMLVideoElement | null>(null);
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const streamRef = useRef<MediaStream | null>(null);
    const audioCtxRef = useRef<AudioContext | null>(null);
    const cameraTabRef = useRef<HTMLButtonElement | null>(null);
    const lookupTabRef = useRef<HTMLButtonElement | null>(null);
    const cooldownRef = useRef<{ value: string; until: number }>({ value: '', until: 0 });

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

    const submitPayload = useCallback(
        async (raw: string) => {
            const trimmed = raw.trim();
            if (!trimmed) {
                return;
            }

            setSubmitting(true);
            try {
                const response = await fetch(checkInUrl, {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/json',
                        Accept: 'application/json',
                    },
                    body: JSON.stringify({ payload: trimmed }),
                });

                const json = (await response.json()) as CheckInResponse;
                setLastResult(json);
                playFeedback(json.outcome === 'admitted');

                if (json.outcome === 'admitted') {
                    setRemoteAttendees((prev) =>
                        prev
                            ? prev.map((a) => (a.code === json.code ? { ...a, checked_in_at: json.checked_in_at } : a))
                            : null,
                    );
                    router.reload({ only: ['attendees', 'stats'] });
                }
            } catch {
                playFeedback(false);
                setLastResult({
                    outcome: 'invalid_signature',
                    reason: 'Network error while verifying ticket.',
                });
            } finally {
                setSubmitting(false);
            }
        },
        [checkInUrl, playFeedback],
    );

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

    useEffect(() => {
        if (tab !== 'lookup') {
            return;
        }
        const trimmed = searchQuery.trim();
        if (!trimmed) {
            setRemoteAttendees(null);
            setRemoteTotal(null);
            return;
        }
        if (!hasMoreAttendees) {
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
                    // Fall back to locally loaded slice on transient network failure.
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
    }, [tab, searchQuery, hasMoreAttendees, lookupUrl]);

    const filteredAttendees = useMemo(() => {
        if (remoteAttendees !== null) {
            return remoteAttendees;
        }
        const q = searchQuery.trim().toLowerCase();
        if (!q) {
            return attendees;
        }
        return attendees.filter(
            (a) =>
                a.attendee_name.toLowerCase().includes(q) ||
                a.attendee_email.toLowerCase().includes(q) ||
                a.code.toLowerCase().includes(q),
        );
    }, [attendees, remoteAttendees, searchQuery]);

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

    const pct = stats.issued > 0 ? Math.round((stats.checkedIn / stats.issued) * 100) : 0;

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
                            {isSignedVolunteer ? 'Volunteer Signed Scanner Pass' : 'Organizer Mobile Scanner'}
                        </div>
                    </div>

                    <Badge tone="brand" size="md" mono className="shrink-0 font-semibold">
                        {stats.checkedIn}/{stats.issued} ({pct}%)
                    </Badge>
                </div>
            </header>

            <main className="mx-auto flex w-full max-w-xl flex-1 flex-col gap-4 p-4">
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
                            'flex min-h-10 cursor-pointer items-center justify-center gap-1.5 rounded-xl py-2 text-xs font-semibold transition-colors',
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
                            'flex min-h-10 cursor-pointer items-center justify-center gap-1.5 rounded-xl py-2 text-xs font-semibold transition-colors',
                            'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60',
                            tab === 'lookup' ? 'bg-brand text-brand-ink' : 'text-ink-muted hover:text-ink',
                        )}
                    >
                        <Users aria-hidden="true" className="h-4 w-4" />
                        <span className="tabular-nums">Name Lookup ({totalAttendees})</span>
                    </button>
                </div>

                {lastResult && <ScanResultBanner result={lastResult} />}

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
                                        cryptographic check-in with vibration &amp; sound.
                                    </p>
                                    <Button
                                        variant="primary"
                                        size="lg"
                                        onClick={() => void startCamera()}
                                        className="mt-5 rounded-2xl px-6"
                                    >
                                        <Camera className="h-4 w-4" />
                                        <span>Start Rear Camera</span>
                                    </Button>
                                </div>
                            )}
                        </div>

                        {cameraActive && (
                            <Button variant="danger" size="md" onClick={stopCamera} className="rounded-2xl">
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
                                className="flex-1 text-xs"
                            />
                            <Button
                                type="submit"
                                variant="secondary"
                                size="md"
                                disabled={submitting || !manualPayload.trim()}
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
                                    className="pointer-events-none absolute top-3 left-3.5 h-4 w-4 text-ink-subtle"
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
                                    className="pl-10"
                                />
                            </div>
                        </search>

                        {hasMoreAttendees && !searchQuery.trim() && (
                            <p className="text-[11px] text-ink-subtle">
                                Showing latest {attendees.length} of {totalAttendees} tickets. Type a name, email, or
                                code to search all attendees.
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
                                        className="flex items-center justify-between gap-3 p-3.5"
                                    >
                                        <div className="min-w-0">
                                            <div className="truncate text-sm font-semibold text-ink">
                                                {attendee.attendee_name}
                                            </div>
                                            <div className="truncate font-mono text-[11px] text-ink-muted">
                                                {attendee.code} · {attendee.tier_name}
                                            </div>
                                        </div>

                                        {attendee.is_voided ? (
                                            <Badge tone="danger" size="md" className="shrink-0">
                                                <ShieldAlert className="h-3.5 w-3.5" />
                                                Voided
                                            </Badge>
                                        ) : attendee.checked_in_at ? (
                                            <Badge tone="success" size="md" className="shrink-0">
                                                <CheckCircle2 className="h-3.5 w-3.5" />
                                                Admitted
                                            </Badge>
                                        ) : (
                                            <Button
                                                variant="primary"
                                                size="sm"
                                                disabled={submitting}
                                                onClick={() => void submitPayload(attendee.code)}
                                                className="min-h-10 shrink-0 rounded-xl px-4"
                                            >
                                                Check In
                                            </Button>
                                        )}
                                    </Card>
                                ))
                            )}
                        </div>
                    </div>
                )}
            </main>
        </div>
    );
}

function ScanResultBanner({ result }: { result: CheckInResponse }) {
    if (result.outcome === 'admitted') {
        return (
            <Banner tone="success" emphasis="strong" role="status" className="p-4">
                <div className="flex items-start gap-3">
                    <CheckCircle2 className="h-7 w-7 shrink-0 text-brand-text" />
                    <div>
                        <div className="text-base font-bold text-success-text">ADMITTED</div>
                        <div className="text-sm font-medium text-ink">
                            {result.attendee_name} · {result.tier_name}
                        </div>
                        <div className="font-mono text-xs text-success-text/80">{result.code}</div>
                    </div>
                </div>
            </Banner>
        );
    }

    if (result.outcome === 'already_checked_in') {
        return (
            <Banner tone="warning" emphasis="strong" role="alert" className="p-4">
                <div className="flex items-start gap-3">
                    <AlertTriangle className="h-7 w-7 shrink-0 text-warning" />
                    <div>
                        <div className="text-base font-bold text-warning-text">ALREADY SCANNED</div>
                        <div className="text-sm font-medium text-ink">
                            {result.attendee_name} ({result.tier_name})
                        </div>
                        <div className="font-mono text-xs text-warning-text/80">{result.code}</div>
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
