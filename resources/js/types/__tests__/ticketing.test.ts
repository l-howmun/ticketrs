import { describe, expect, it } from 'vite-plus/test';

import {
    computeTaxSen,
    formatEventSchedule,
    formatMoney,
    formatTaxPct,
    getBrandInkColor,
    getTimezoneOptions,
    isZeroDecimalCurrency,
    normalizeHexColor,
} from '../ticketing';

describe('currency and color helpers', () => {
    it('detects zero-decimal currencies case-insensitively', () => {
        expect(isZeroDecimalCurrency('JPY')).toBe(true);
        expect(isZeroDecimalCurrency(' krw ')).toBe(true);
        expect(isZeroDecimalCurrency('vnd')).toBe(true);
        expect(isZeroDecimalCurrency('MYR')).toBe(false);
        expect(isZeroDecimalCurrency('USD')).toBe(false);
    });

    it('formats free, decimal, and zero-decimal amounts cleanly', () => {
        expect(formatMoney(0, 'MYR', 'en-MY', 'PERCUMA')).toBe('PERCUMA');
        expect(formatMoney(3500, 'MYR', 'en-MY')).toMatch(/35/);
        expect(formatMoney(3550, 'USD', 'en-US')).toBe('$35.50');
        expect(formatMoney(5000, 'JPY', 'en-US')).toBe('¥5,000');
        expect(formatMoney(120000, 'VND', 'en-US')).toMatch(/120,000/);
    });

    it('normalizes hex brand colors and picks readable ink contrast', () => {
        expect(normalizeHexColor('#10B981')).toBe('#10b981');
        expect(normalizeHexColor('6366F1')).toBe('#6366f1');
        expect(normalizeHexColor('#fff')).toBeNull();
        expect(normalizeHexColor('not-a-color')).toBeNull();
        expect(getBrandInkColor('#fef08a')).toBe('#09090b');
        expect(getBrandInkColor('#1e1b4b')).toBe('#fafafa');
    });
});

describe('timezone and schedule helpers', () => {
    it('prepends custom current timezone without duplicating entries', () => {
        const options = getTimezoneOptions('Asia/Tokyo');
        expect(options[0]?.value).toBe('Asia/Tokyo');
        const values = options.map((o) => o.value);
        expect(new Set(values).size).toBe(values.length);
    });

    it('formats same-day and multi-day event schedules and falls back on invalid input', () => {
        const sameDay = formatEventSchedule(
            '2026-12-30T02:00:00Z',
            '2026-12-30T04:00:00Z',
            'Asia/Kuala_Lumpur',
            'en-MY',
        );
        expect(sameDay).toContain('–');
        const multiDay = formatEventSchedule(
            '2026-12-30T10:00:00Z',
            '2026-12-31T10:00:00Z',
            'Asia/Kuala_Lumpur',
            'en-MY',
        );
        expect(multiDay).toContain('31 Dec');
        expect(formatEventSchedule('invalid-date')).toBe('invalid-date');
    });
});

describe('tax helpers', () => {
    it('matches backend exclusive, inclusive, zero, and rounding tax math', () => {
        expect(computeTaxSen(0, 800, false)).toEqual({ taxSen: 0, totalSen: 0 });
        expect(computeTaxSen(10000, 0, false)).toEqual({ taxSen: 0, totalSen: 10000 });
        expect(computeTaxSen(10000, 800, false)).toEqual({ taxSen: 800, totalSen: 10800 });
        expect(computeTaxSen(1000, 625, false)).toEqual({ taxSen: 63, totalSen: 1063 });
        expect(computeTaxSen(10800, 800, true)).toEqual({ taxSen: 800, totalSen: 10800 });
        expect(computeTaxSen(10000, 600, true)).toEqual({ taxSen: 566, totalSen: 10000 });
    });

    it('formats basis-point tax rates cleanly', () => {
        expect(formatTaxPct(800)).toBe('8');
        expect(formatTaxPct(650)).toBe('6.5');
        expect(formatTaxPct(625)).toBe('6.25');
        expect(formatTaxPct(0)).toBe('0');
    });
});
