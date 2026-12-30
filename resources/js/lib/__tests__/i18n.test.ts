import { describe, expect, it } from 'vite-plus/test';

import { translate } from '../i18n';

describe('translate', () => {
    it('returns the translated template when present', () => {
        expect(translate({ 'Upcoming Events': 'Acara Akan Datang' }, 'Upcoming Events')).toBe('Acara Akan Datang');
    });

    it('falls back to the source key when messages are missing or empty', () => {
        expect(translate(undefined, 'Reserve Seat')).toBe('Reserve Seat');
        expect(translate({}, 'Reserve Seat')).toBe('Reserve Seat');
        expect(translate({ 'Reserve Seat': '' }, 'Reserve Seat')).toBe('Reserve Seat');
    });

    it('interpolates named and repeated placeholders while leaving unknown tokens untouched', () => {
        const messages = {
            ':remaining of :total seats remaining (:remaining left)':
                'Baki :remaining daripada :total tempat duduk (:remaining lagi, :unknown)',
        };
        expect(
            translate(messages, ':remaining of :total seats remaining (:remaining left)', {
                remaining: 3,
                total: 10,
            }),
        ).toBe('Baki 3 daripada 10 tempat duduk (3 lagi, :unknown)');
    });
});
