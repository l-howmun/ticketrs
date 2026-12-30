import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type { EventSessionRecord, OfflineManifest, PendingOfflineScan, ScannerAttendee } from '../../types/ticketing';
import {
    loadCachedManifest,
    mergeAttendeesWithOfflineState,
    saveCachedManifest,
    sha256Hex,
    verifyOfflineScan,
} from '../scannerOffline';

function makeLocalStorageStub() {
    const store = new Map<string, string>();
    return {
        getItem: (key: string) => store.get(key) ?? null,
        setItem: (key: string, value: string) => {
            store.set(key, value);
        },
        removeItem: (key: string) => {
            store.delete(key);
        },
        clear: () => {
            store.clear();
        },
    };
}

describe('scannerOffline', () => {
    beforeEach(() => {
        vi.stubGlobal('window', { localStorage: makeLocalStorageStub() });
    });

    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('computes known SHA-256 hex digest', async () => {
        expect(await sha256Hex('hello')).toBe('2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824');
    });

    it('round-trips cached manifests in localStorage', () => {
        const manifest: OfflineManifest = {
            event_id: 42,
            event_slug: 'kl-rust-meetup',
            generated_at: '2026-12-30T00:00:00Z',
            total_tickets: 1,
            truncated: false,
            stats: { issued: 1, checkedIn: 0 },
            tickets: [],
        };
        expect(loadCachedManifest(42)).toBeNull();
        saveCachedManifest(42, manifest);
        expect(loadCachedManifest(42)).toEqual(manifest);
    });

    it('verifies valid TK1 scans, rejects bad/cross-event/voided/wrong-tier/duplicate scans', async () => {
        const payload = 'TK1.ABC123.42.1.SIGVALUE';
        const hash = await sha256Hex(payload);
        const manifest: OfflineManifest = {
            event_id: 42,
            event_slug: 'kl-rust-meetup',
            generated_at: '2026-12-30T00:00:00Z',
            total_tickets: 2,
            truncated: false,
            stats: { issued: 2, checkedIn: 0 },
            tickets: [
                {
                    code: 'TKT-001',
                    payload_sha256: hash,
                    attendee_name: 'Aina',
                    attendee_email: 'aina@example.com',
                    tier_id: 1,
                    tier_name: 'General',
                    checked_in_at: null,
                    session_check_ins: {},
                    is_voided: false,
                },
                {
                    code: 'TKT-VOID',
                    payload_sha256: await sha256Hex('TK1.VOID.42.1.SIG'),
                    attendee_name: 'Bala',
                    attendee_email: 'bala@example.com',
                    tier_id: 2,
                    tier_name: 'VIP',
                    checked_in_at: null,
                    session_check_ins: {},
                    is_voided: true,
                },
            ],
        };

        const missingManifest = await verifyOfflineScan(payload, 42, null, []);
        expect(missingManifest.response.outcome).toBe('not_found');

        const wrongEvent = await verifyOfflineScan('TK1.ABC123.99.1.SIGVALUE', 42, manifest, []);
        expect(wrongEvent.response.outcome).toBe('wrong_event');

        const badSig = await verifyOfflineScan('TK1.ABC123.42.1.WRONG', 42, manifest, []);
        expect(badSig.response.outcome).toBe('invalid_signature');

        const voided = await verifyOfflineScan('TKT-VOID', 42, manifest, []);
        expect(voided.response.outcome).toBe('order_voided');

        const vipOnly: EventSessionRecord = {
            id: 7,
            name: 'VIP Workshop',
            description: null,
            location: null,
            starts_at: null,
            ends_at: null,
            allowed_tier_id: 2,
            allowed_tier_name: 'VIP',
            sort_order: 1,
            checked_in_count: 0,
            eligible_count: 1,
        };
        const wrongTier = await verifyOfflineScan(payload, 42, manifest, [], vipOnly);
        expect(wrongTier.response.outcome).toBe('wrong_tier');

        const admitted = await verifyOfflineScan(payload, 42, manifest, []);
        expect(admitted.response.outcome).toBe('admitted');
        if (admitted.response.outcome === 'admitted') {
            expect(admitted.response.offline).toBe(true);
        }
        expect(admitted.queued).toBeDefined();

        const duplicateQueued = await verifyOfflineScan(
            payload,
            42,
            manifest,
            admitted.queued ? [admitted.queued] : [],
        );
        expect(duplicateQueued.response.outcome).toBe('already_checked_in');
    });

    it('merges pending offline scans and session eligibility accurately', () => {
        const serverAttendees: ScannerAttendee[] = [
            {
                code: 'TKT-001',
                attendee_name: 'Aina',
                attendee_email: 'aina@example.com',
                tier_id: 1,
                tier_name: 'General',
                checked_in_at: null,
                session_check_ins: {},
                is_voided: false,
            },
        ];
        const pending: PendingOfflineScan[] = [
            {
                client_id: 'scan-1',
                payload: 'TKT-001',
                code: 'TKT-001',
                attendee_name: 'Aina',
                tier_name: 'General',
                scanned_at: '2026-12-30T01:00:00Z',
                event_session_id: null,
                session_name: null,
            },
        ];

        const { attendees, pendingDelta } = mergeAttendeesWithOfflineState(serverAttendees, null, pending, null);
        expect(pendingDelta).toBe(1);
        expect(attendees[0]?.pending_offline).toBe(true);
        expect(attendees[0]?.checked_in_at).toBe('2026-12-30T01:00:00Z');
    });
});
