import { Head, Link, router } from '@inertiajs/react';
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
import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from 'react';

import type { CheckInResponse, EventRecord, ScannerAttendee } from '../../types/ticketing';

interface Props {
    event: EventRecord;
    attendees: ScannerAttendee[];
    checkInUrl: string;
    isSignedVolunteer: boolean;
    stats: {
        issued: number;
        checkedIn: number;
    };
}

export default function Scanner({ event, attendees, checkInUrl, isSignedVolunteer, stats }: Props) {
    const [tab, setTab] = useState<'camera' | 'lookup'>('camera');
    const [manualPayload, setManualPayload] = useState('');
    const [searchQuery, setSearchQuery] = useState('');
    const [submitting, setSubmitting] = useState(false);
    const [lastResult, setLastResult] = useState<CheckInResponse | null>(null);
    const [cameraActive, setCameraActive] = useState(false);
    const [cameraError, setCameraError] = useState<string | null>(null);

    const videoRef = useRef<HTMLVideoElement | null>(null);
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const streamRef = useRef<MediaStream | null>(null);
    const cooldownRef = useRef<{ value: string; until: number }>({ value: '', until: 0 });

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
                triggerFeedback(json.outcome === 'admitted');

                if (json.outcome === 'admitted') {
                    router.reload({ only: ['attendees', 'stats'] });
                }
            } catch {
                triggerFeedback(false);
                setLastResult({
                    outcome: 'invalid_signature',
                    reason: 'Network error while verifying ticket.',
                });
            } finally {
                setSubmitting(false);
            }
        },
        [checkInUrl],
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

        const interval = window.setInterval(() => {
            const video = videoRef.current;
            const canvas = canvasRef.current;
            if (!video || !canvas || video.readyState !== video.HAVE_ENOUGH_DATA) {
                return;
            }

            canvas.width = video.videoWidth;
            canvas.height = video.videoHeight;
            const ctx = canvas.getContext('2d', { willReadFrequently: true });
            if (!ctx) {
                return;
            }

            ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
            const imageData = ctx.getImageData(0, 0, canvas.width, canvas.height);
            const code = jsQR(imageData.data, imageData.width, imageData.height);

            if (code?.data) {
                const now = Date.now();
                if (code.data === cooldownRef.current.value && now < cooldownRef.current.until) {
                    return;
                }

                cooldownRef.current = { value: code.data, until: now + 3000 };
                void submitPayload(code.data);
            }
        }, 120);

        return () => window.clearInterval(interval);
    }, [cameraActive, tab, submitPayload]);

    useEffect(() => () => stopCamera(), [stopCamera]);

    const filteredAttendees = useMemo(() => {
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
    }, [attendees, searchQuery]);

    function handleManualSubmit(e: FormEvent) {
        e.preventDefault();
        void submitPayload(manualPayload);
        setManualPayload('');
    }

    const pct = stats.issued > 0 ? Math.round((stats.checkedIn / stats.issued) * 100) : 0;

    return (
        <div className="flex min-h-[100dvh] flex-col bg-zinc-950 text-zinc-100">
            <Head title={`Door Scanner · ${event.title}`} />

            <header className="sticky top-0 z-20 border-b border-zinc-800 bg-zinc-950/95 px-4 py-3 backdrop-blur-md">
                <div className="mx-auto flex max-w-xl items-center justify-between gap-2">
                    <div className="min-w-0">
                        <div className="flex items-center gap-2">
                            {!isSignedVolunteer && (
                                <Link
                                    href={`/dashboard/events/${event.slug}`}
                                    className="rounded-lg p-1 text-zinc-400 hover:bg-zinc-900 hover:text-white"
                                >
                                    <ArrowLeft className="h-4 w-4" />
                                </Link>
                            )}
                            <span className="truncate text-sm font-semibold text-white">{event.title}</span>
                        </div>
                        <div className="mt-0.5 text-[11px] text-zinc-400">
                            {isSignedVolunteer ? 'Volunteer Signed Scanner Pass' : 'Organizer Mobile Scanner'}
                        </div>
                    </div>

                    <div className="shrink-0 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3 py-1 font-mono text-xs font-semibold text-emerald-300">
                        {stats.checkedIn}/{stats.issued} ({pct}%)
                    </div>
                </div>
            </header>

            <main className="mx-auto flex w-full max-w-xl flex-1 flex-col gap-4 p-4">
                <div className="grid grid-cols-2 gap-1 rounded-2xl border border-zinc-800 bg-zinc-900 p-1">
                    <button
                        type="button"
                        onClick={() => setTab('camera')}
                        className={`flex items-center justify-center gap-1.5 rounded-xl py-2 text-xs font-semibold transition-colors ${
                            tab === 'camera' ? 'bg-emerald-500 text-zinc-950' : 'text-zinc-400 hover:text-white'
                        }`}
                    >
                        <QrCode className="h-4 w-4" />
                        <span>QR Camera</span>
                    </button>
                    <button
                        type="button"
                        onClick={() => {
                            stopCamera();
                            setTab('lookup');
                        }}
                        className={`flex items-center justify-center gap-1.5 rounded-xl py-2 text-xs font-semibold transition-colors ${
                            tab === 'lookup' ? 'bg-emerald-500 text-zinc-950' : 'text-zinc-400 hover:text-white'
                        }`}
                    >
                        <Users className="h-4 w-4" />
                        <span>Name Lookup ({attendees.length})</span>
                    </button>
                </div>

                {lastResult && <ScanResultBanner result={lastResult} />}

                {tab === 'camera' ? (
                    <div className="flex flex-1 flex-col gap-4">
                        <div className="relative overflow-hidden rounded-3xl border border-zinc-800 bg-black">
                            <video
                                ref={videoRef}
                                muted
                                playsInline
                                className={`aspect-[3/4] w-full object-cover sm:aspect-video ${
                                    cameraActive ? 'block' : 'hidden'
                                }`}
                            />
                            <canvas ref={canvasRef} className="hidden" />

                            {cameraActive && (
                                <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
                                    <div className="h-52 w-52 rounded-3xl border-2 border-emerald-400/80 shadow-[0_0_0_9999px_rgba(0,0,0,0.45)]" />
                                </div>
                            )}

                            {!cameraActive && (
                                <div className="flex aspect-[4/3] flex-col items-center justify-center p-6 text-center">
                                    <Camera className="h-10 w-10 text-zinc-700" />
                                    <p className="mt-3 max-w-xs text-xs text-zinc-400">
                                        Point your phone&apos;s rear camera at an attendee&apos;s QR ticket for instant
                                        cryptographic check-in with vibration &amp; sound.
                                    </p>
                                    <button
                                        type="button"
                                        onClick={() => void startCamera()}
                                        className="mt-5 inline-flex items-center gap-2 rounded-2xl bg-emerald-500 px-6 py-3 text-sm font-semibold text-zinc-950 hover:bg-emerald-400"
                                    >
                                        <Camera className="h-4 w-4" />
                                        <span>Start Rear Camera</span>
                                    </button>
                                </div>
                            )}
                        </div>

                        {cameraActive && (
                            <button
                                type="button"
                                onClick={stopCamera}
                                className="inline-flex items-center justify-center gap-2 rounded-2xl border border-rose-500/40 bg-rose-500/10 py-2.5 text-xs font-semibold text-rose-300"
                            >
                                <CameraOff className="h-4 w-4" />
                                <span>Pause Camera</span>
                            </button>
                        )}

                        {cameraError && <p className="text-xs text-amber-300">{cameraError}</p>}

                        <form onSubmit={handleManualSubmit} className="flex gap-2">
                            <input
                                type="text"
                                value={manualPayload}
                                onChange={(e) => setManualPayload(e.target.value)}
                                placeholder="Paste TK1... token or TKT-... code"
                                className="flex-1 rounded-xl border border-zinc-800 bg-zinc-900 px-3.5 py-2.5 font-mono text-xs text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
                            />
                            <button
                                type="submit"
                                disabled={submitting || !manualPayload.trim()}
                                className="rounded-xl bg-white px-4 py-2.5 text-xs font-semibold text-zinc-950 hover:bg-zinc-200 disabled:opacity-50"
                            >
                                {submitting ? '...' : 'Verify'}
                            </button>
                        </form>
                    </div>
                ) : (
                    <div className="space-y-3">
                        <div className="relative">
                            <Search className="pointer-events-none absolute top-3 left-3.5 h-4 w-4 text-zinc-500" />
                            <input
                                type="search"
                                value={searchQuery}
                                onChange={(e) => setSearchQuery(e.target.value)}
                                placeholder="Search attendee name, email, or ticket code..."
                                className="w-full rounded-xl border border-zinc-800 bg-zinc-900 py-2.5 pr-4 pl-10 text-sm text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
                            />
                        </div>

                        <div className="space-y-2">
                            {filteredAttendees.length === 0 ? (
                                <p className="py-12 text-center text-xs text-zinc-500">No matching attendees found.</p>
                            ) : (
                                filteredAttendees.map((attendee) => (
                                    <div
                                        key={attendee.code}
                                        className="flex items-center justify-between gap-3 rounded-2xl border border-zinc-800 bg-zinc-900/70 p-3.5"
                                    >
                                        <div className="min-w-0">
                                            <div className="truncate text-sm font-semibold text-white">
                                                {attendee.attendee_name}
                                            </div>
                                            <div className="truncate font-mono text-[11px] text-zinc-400">
                                                {attendee.code} · {attendee.tier_name}
                                            </div>
                                        </div>

                                        {attendee.checked_in_at ? (
                                            <span className="inline-flex shrink-0 items-center gap-1 rounded-xl bg-emerald-500/15 px-3 py-1.5 text-xs font-medium text-emerald-300">
                                                <CheckCircle2 className="h-3.5 w-3.5" />
                                                Admitted
                                            </span>
                                        ) : (
                                            <button
                                                type="button"
                                                disabled={submitting}
                                                onClick={() => void submitPayload(attendee.code)}
                                                className="shrink-0 rounded-xl bg-emerald-500 px-3.5 py-2 text-xs font-semibold text-zinc-950 hover:bg-emerald-400 disabled:opacity-50"
                                            >
                                                Check In
                                            </button>
                                        )}
                                    </div>
                                ))
                            )}
                        </div>
                    </div>
                )}
            </main>
        </div>
    );
}

function triggerFeedback(success: boolean) {
    if (typeof navigator !== 'undefined' && 'vibrate' in navigator) {
        navigator.vibrate(success ? 80 : [100, 60, 100]);
    }

    try {
        const AudioCtx = window.AudioContext;
        if (!AudioCtx) {
            return;
        }
        const ctx = new AudioCtx();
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
}

function ScanResultBanner({ result }: { result: CheckInResponse }) {
    if (result.outcome === 'admitted') {
        return (
            <div className="rounded-2xl border-2 border-emerald-400 bg-emerald-500/20 p-4 shadow-lg">
                <div className="flex items-start gap-3">
                    <CheckCircle2 className="h-7 w-7 shrink-0 text-emerald-400" />
                    <div>
                        <div className="text-base font-bold text-emerald-200">ADMITTED</div>
                        <div className="text-sm font-medium text-white">
                            {result.attendee_name} · {result.tier_name}
                        </div>
                        <div className="font-mono text-xs text-emerald-200/80">{result.code}</div>
                    </div>
                </div>
            </div>
        );
    }

    if (result.outcome === 'already_checked_in') {
        return (
            <div className="rounded-2xl border-2 border-amber-400 bg-amber-500/20 p-4 shadow-lg">
                <div className="flex items-start gap-3">
                    <AlertTriangle className="h-7 w-7 shrink-0 text-amber-400" />
                    <div>
                        <div className="text-base font-bold text-amber-200">ALREADY SCANNED</div>
                        <div className="text-sm font-medium text-white">
                            {result.attendee_name} ({result.tier_name})
                        </div>
                        <div className="font-mono text-xs text-amber-200/80">{result.code}</div>
                    </div>
                </div>
            </div>
        );
    }

    return (
        <div className="rounded-2xl border-2 border-rose-500 bg-rose-500/20 p-4 shadow-lg">
            <div className="flex items-start gap-3">
                <ShieldAlert className="h-7 w-7 shrink-0 text-rose-400" />
                <div>
                    <div className="text-base font-bold text-rose-200">
                        DENIED · {result.outcome.replaceAll('_', ' ').toUpperCase()}
                    </div>
                    <div className="text-xs text-rose-100">{result.reason}</div>
                </div>
            </div>
        </div>
    );
}
