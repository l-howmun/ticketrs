import type {
    CheckInResponse,
    EventSessionRecord,
    OfflineManifest,
    PendingOfflineScan,
    ScannerAttendee,
    SyncConflict,
} from '../types/ticketing';

const STORAGE_PREFIX = 'ticketrs:scanner:v1';

const SHA256_K = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

function rotr(value: number, bits: number): number {
    return (value >>> bits) | (value << (32 - bits));
}

function sha256Fallback(input: string): string {
    const data = new TextEncoder().encode(input);
    const bitLen = data.length * 8;
    const paddedLen = Math.ceil((data.length + 9) / 64) * 64;
    const buffer = new Uint8Array(paddedLen);
    buffer.set(data);
    buffer[data.length] = 0x80;

    const view = new DataView(buffer.buffer);
    const highBits = Math.floor(bitLen / 0x100000000);
    const lowBits = bitLen >>> 0;
    view.setUint32(paddedLen - 8, highBits, false);
    view.setUint32(paddedLen - 4, lowBits, false);

    let h0 = 0x6a09e667;
    let h1 = 0xbb67ae85;
    let h2 = 0x3c6ef372;
    let h3 = 0xa54ff53a;
    let h4 = 0x510e527f;
    let h5 = 0x9b05688c;
    let h6 = 0x1f83d9ab;
    let h7 = 0x5be0cd19;

    const w = new Uint32Array(64);

    for (let offset = 0; offset < paddedLen; offset += 64) {
        for (let i = 0; i < 16; i++) {
            w[i] = view.getUint32(offset + i * 4, false);
        }
        for (let i = 16; i < 64; i++) {
            const s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >>> 3);
            const s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >>> 10);
            w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
        }

        let a = h0;
        let b = h1;
        let c = h2;
        let d = h3;
        let e = h4;
        let f = h5;
        let g = h6;
        let h = h7;

        for (let i = 0; i < 64; i++) {
            const s1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
            const ch = (e & f) ^ (~e & g);
            const temp1 = (h + s1 + ch + SHA256_K[i] + w[i]) >>> 0;
            const s0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
            const maj = (a & b) ^ (a & c) ^ (b & c);
            const temp2 = (s0 + maj) >>> 0;

            h = g;
            g = f;
            f = e;
            e = (d + temp1) >>> 0;
            d = c;
            c = b;
            b = a;
            a = (temp1 + temp2) >>> 0;
        }

        h0 = (h0 + a) >>> 0;
        h1 = (h1 + b) >>> 0;
        h2 = (h2 + c) >>> 0;
        h3 = (h3 + d) >>> 0;
        h4 = (h4 + e) >>> 0;
        h5 = (h5 + f) >>> 0;
        h6 = (h6 + g) >>> 0;
        h7 = (h7 + h) >>> 0;
    }

    return [h0, h1, h2, h3, h4, h5, h6, h7].map((word) => word.toString(16).padStart(8, '0')).join('');
}

export async function sha256Hex(input: string): Promise<string> {
    const normalized = input.trim();
    if (typeof crypto !== 'undefined' && crypto.subtle && typeof crypto.subtle.digest === 'function') {
        try {
            const encoded = new TextEncoder().encode(normalized);
            const digest = await crypto.subtle.digest('SHA-256', encoded);
            return Array.from(new Uint8Array(digest))
                .map((b) => b.toString(16).padStart(2, '0'))
                .join('');
        } catch {
            // Fall through to pure-TS SHA-256 on non-HTTPS LAN dev origins.
        }
    }
    return sha256Fallback(normalized);
}

function manifestKey(eventId: number): string {
    return `${STORAGE_PREFIX}:manifest:${eventId}`;
}

function queueKey(eventId: number): string {
    return `${STORAGE_PREFIX}:queue:${eventId}`;
}

function conflictsKey(eventId: number): string {
    return `${STORAGE_PREFIX}:conflicts:${eventId}`;
}

function safeReadJson<T>(key: string, fallback: T): T {
    if (typeof window === 'undefined') {
        return fallback;
    }
    try {
        const raw = window.localStorage.getItem(key);
        if (!raw) {
            return fallback;
        }
        return JSON.parse(raw) as T;
    } catch {
        return fallback;
    }
}

function safeWriteJson(key: string, value: unknown): void {
    if (typeof window === 'undefined') {
        return;
    }
    try {
        window.localStorage.setItem(key, JSON.stringify(value));
    } catch {
        // Ignore storage quota or private-mode failures.
    }
}

export function loadCachedManifest(eventId: number): OfflineManifest | null {
    return safeReadJson<OfflineManifest | null>(manifestKey(eventId), null);
}

export function saveCachedManifest(eventId: number, manifest: OfflineManifest): void {
    safeWriteJson(manifestKey(eventId), manifest);
}

export function loadPendingScans(eventId: number): PendingOfflineScan[] {
    return safeReadJson<PendingOfflineScan[]>(queueKey(eventId), []);
}

export function savePendingScans(eventId: number, scans: PendingOfflineScan[]): void {
    safeWriteJson(queueKey(eventId), scans);
}

export function loadSyncConflicts(eventId: number): SyncConflict[] {
    return safeReadJson<SyncConflict[]>(conflictsKey(eventId), []);
}

export function saveSyncConflicts(eventId: number, conflicts: SyncConflict[]): void {
    safeWriteJson(conflictsKey(eventId), conflicts);
}

export function makeClientId(): string {
    if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
        return crypto.randomUUID();
    }
    return `scan-${Date.now()}-${Math.random().toString(16).slice(2, 10)}`;
}

export interface OfflineVerifyOutcome {
    response: CheckInResponse;
    queued?: PendingOfflineScan;
}

export async function verifyOfflineScan(
    rawInput: string,
    eventId: number,
    manifest: OfflineManifest | null,
    pendingScans: PendingOfflineScan[],
    activeSession: EventSessionRecord | null = null,
): Promise<OfflineVerifyOutcome> {
    const trimmed = rawInput.trim();
    if (!manifest) {
        return {
            response: {
                outcome: 'not_found',
                reason: 'Offline pass cache is not downloaded yet. Reconnect once to cache passes for offline scanning.',
            },
        };
    }

    if (trimmed.startsWith('TK1.')) {
        const parts = trimmed.split('.');
        if (parts.length !== 5) {
            return {
                response: {
                    outcome: 'invalid_signature',
                    reason: 'Invalid cryptographic signature — QR code may be forged or corrupted.',
                },
            };
        }

        const scannedEventId = Number.parseInt(parts[2], 10);
        if (!Number.isFinite(scannedEventId)) {
            return {
                response: {
                    outcome: 'invalid_signature',
                    reason: 'Invalid ticket QR payload format.',
                },
            };
        }

        if (scannedEventId !== eventId) {
            return {
                response: {
                    outcome: 'wrong_event',
                    reason: 'This valid ticket belongs to a different event.',
                },
            };
        }

        const hash = await sha256Hex(trimmed);
        const ticket = manifest.tickets.find((item) => item.payload_sha256 === hash);
        if (!ticket) {
            return {
                response: {
                    outcome: 'invalid_signature',
                    reason: manifest.truncated
                        ? 'QR hash not found in cached pass slice (event exceeds offline cache cap). Reconnect to verify.'
                        : 'QR signature hash does not match any pass in the cached event manifest.',
                },
            };
        }

        return evaluateCachedTicket(trimmed, ticket, pendingScans, activeSession);
    }

    const code = trimmed.toUpperCase();
    const ticket = manifest.tickets.find((item) => item.code.toUpperCase() === code);
    if (!ticket) {
        return {
            response: {
                outcome: 'not_found',
                reason: manifest.truncated
                    ? `No ticket matching '${code}' in cached pass slice. Reconnect to search all attendees.`
                    : `No ticket found matching '${code}' in the cached event manifest.`,
            },
        };
    }

    return evaluateCachedTicket(trimmed, ticket, pendingScans, activeSession);
}

function evaluateCachedTicket(
    payload: string,
    ticket: OfflineManifest['tickets'][number],
    pendingScans: PendingOfflineScan[],
    activeSession: EventSessionRecord | null,
): OfflineVerifyOutcome {
    if (ticket.is_voided) {
        return {
            response: {
                outcome: 'order_voided',
                reason: 'Order has been voided — this ticket is no longer valid for entry.',
            },
        };
    }

    const activeSessionId = activeSession ? activeSession.id : null;
    if (activeSession?.allowed_tier_id != null && ticket.tier_id !== activeSession.allowed_tier_id) {
        const requiredTierName = activeSession.allowed_tier_name ?? 'Restricted tier';
        return {
            response: {
                outcome: 'wrong_tier',
                code: ticket.code,
                attendee_name: ticket.attendee_name,
                tier_name: ticket.tier_name,
                required_tier_name: requiredTierName,
                session_name: activeSession.name,
                reason: `${activeSession.name} is only open to '${requiredTierName}' tickets (this pass is '${ticket.tier_name}').`,
                offline: true,
            },
        };
    }

    const existingCheckedInAt = activeSession
        ? (ticket.session_check_ins?.[String(activeSession.id)] ?? null)
        : ticket.checked_in_at;

    if (existingCheckedInAt) {
        return {
            response: {
                outcome: 'already_checked_in',
                code: ticket.code,
                attendee_name: ticket.attendee_name,
                tier_name: ticket.tier_name,
                checked_in_at: existingCheckedInAt,
                session_id: activeSessionId,
                session_name: activeSession?.name ?? null,
                offline: true,
            },
        };
    }

    const alreadyQueued = pendingScans.find(
        (item) => item.code === ticket.code && (item.event_session_id ?? null) === activeSessionId,
    );
    if (alreadyQueued) {
        return {
            response: {
                outcome: 'already_checked_in',
                code: ticket.code,
                attendee_name: ticket.attendee_name,
                tier_name: ticket.tier_name,
                checked_in_at: alreadyQueued.scanned_at,
                session_id: activeSessionId,
                session_name: activeSession?.name ?? null,
                offline: true,
            },
        };
    }

    const scannedAt = new Date().toISOString();
    const queued: PendingOfflineScan = {
        client_id: makeClientId(),
        payload,
        code: ticket.code,
        attendee_name: ticket.attendee_name,
        tier_name: ticket.tier_name,
        scanned_at: scannedAt,
        event_session_id: activeSessionId,
        session_name: activeSession?.name ?? null,
    };

    return {
        response: {
            outcome: 'admitted',
            code: ticket.code,
            attendee_name: ticket.attendee_name,
            attendee_email: ticket.attendee_email,
            tier_name: ticket.tier_name,
            checked_in_at: scannedAt,
            session_id: activeSessionId,
            session_name: activeSession?.name ?? null,
            offline: true,
        },
        queued,
    };
}

export function mergeAttendeesWithOfflineState(
    serverAttendees: ScannerAttendee[],
    manifest: OfflineManifest | null,
    pendingScans: PendingOfflineScan[],
    activeSession: EventSessionRecord | null = null,
): { attendees: ScannerAttendee[]; pendingDelta: number } {
    const activeSessionId = activeSession ? activeSession.id : null;
    const sessionKey = activeSession ? String(activeSession.id) : null;
    const pendingByCode = new Map(
        pendingScans
            .filter((scan) => (scan.event_session_id ?? null) === activeSessionId)
            .map((scan) => [scan.code, scan]),
    );
    const source: ScannerAttendee[] = manifest
        ? manifest.tickets.map((t) => ({
              code: t.code,
              attendee_name: t.attendee_name,
              attendee_email: t.attendee_email,
              tier_id: t.tier_id,
              tier_name: t.tier_name,
              checked_in_at: t.checked_in_at,
              session_check_ins: t.session_check_ins ?? {},
              is_voided: t.is_voided,
          }))
        : serverAttendees;

    const serverByCode = new Map(serverAttendees.map((a) => [a.code, a]));
    let pendingDelta = 0;
    const seen = new Set<string>();

    const ineligibleReasonFor = (tierId: number | undefined): string | null => {
        if (activeSession?.allowed_tier_id != null && tierId !== activeSession.allowed_tier_id) {
            return `Requires ${activeSession.allowed_tier_name ?? 'restricted tier'}`;
        }
        return null;
    };

    const resolveStationCheckedIn = (item: ScannerAttendee, serverItem?: ScannerAttendee): string | null => {
        if (sessionKey) {
            if (serverItem?.session_check_ins) {
                return serverItem.session_check_ins[sessionKey] ?? null;
            }
            return item.session_check_ins?.[sessionKey] ?? null;
        }
        return serverItem ? serverItem.checked_in_at : item.checked_in_at;
    };

    const merged: ScannerAttendee[] = source.map((item) => {
        seen.add(item.code);
        const serverItem = serverByCode.get(item.code);
        const effectiveCheckedIn = resolveStationCheckedIn(item, serverItem);
        const effectiveVoided = serverItem ? serverItem.is_voided : item.is_voided;
        const effectiveTierId = serverItem?.tier_id ?? item.tier_id;
        const pending = pendingByCode.get(item.code);
        const ineligible_reason = ineligibleReasonFor(effectiveTierId);

        if (pending && !effectiveCheckedIn && !effectiveVoided && !ineligible_reason) {
            pendingDelta += 1;
            return {
                ...item,
                tier_id: effectiveTierId,
                is_voided: effectiveVoided,
                checked_in_at: pending.scanned_at,
                pending_offline: true,
                ineligible_reason,
            };
        }

        return {
            ...item,
            tier_id: effectiveTierId,
            is_voided: effectiveVoided,
            checked_in_at: effectiveCheckedIn,
            pending_offline: false,
            ineligible_reason,
        };
    });

    for (const serverItem of serverAttendees) {
        if (!seen.has(serverItem.code)) {
            const effectiveCheckedIn = resolveStationCheckedIn(serverItem, serverItem);
            const ineligible_reason = ineligibleReasonFor(serverItem.tier_id);
            const pending = pendingByCode.get(serverItem.code);
            if (pending && !effectiveCheckedIn && !serverItem.is_voided && !ineligible_reason) {
                pendingDelta += 1;
                merged.push({
                    ...serverItem,
                    checked_in_at: pending.scanned_at,
                    pending_offline: true,
                    ineligible_reason,
                });
            } else {
                merged.push({
                    ...serverItem,
                    checked_in_at: effectiveCheckedIn,
                    pending_offline: false,
                    ineligible_reason,
                });
            }
        }
    }

    return { attendees: merged, pendingDelta };
}
