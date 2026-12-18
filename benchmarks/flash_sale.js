import http from 'k6/http';
import { check } from 'k6';
import { Counter } from 'k6/metrics';

/**
 * TicketRS Flash-Sale Concurrency Stress Test
 *
 * Hammers POST /api/events/:slug/reserve with concurrent virtual users fighting
 * for limited seats to prove ZERO oversells and ZERO 5xx errors under contention.
 *
 * Usage:
 *   k6 run benchmarks/flash_sale.js
 *   BASE_URL=http://127.0.0.1:8000 EVENT_SLUG=kl-pickleball-open-social k6 run benchmarks/flash_sale.js
 */

const BASE_URL = __ENV.BASE_URL || 'http://127.0.0.1:8000';
const EVENT_SLUG = __ENV.EVENT_SLUG || 'kl-pickleball-open-social';

const reservedCount = new Counter('tickets_reserved');
const soldOutCount = new Counter('tickets_sold_out');
const unexpectedErrors = new Counter('unexpected_errors');

export const options = {
    scenarios: {
        flash_sale_drop: {
            executor: 'shared-iterations',
            vus: Number(__ENV.VUS || 100),
            iterations: Number(__ENV.ITERATIONS || 400),
            maxDuration: '30s',
        },
    },
    thresholds: {
        http_req_duration: ['p(95)<250'],
        unexpected_errors: ['count==0'],
    },
};

export function setup() {
    const res = http.get(`${BASE_URL}/api/events/${EVENT_SLUG}`);
    check(res, { 'event exists': (r) => r.status === 200 });

    const body = res.json();
    const tier = body.tiers[0];

    console.log(
        `[setup] Event=${EVENT_SLUG}, Tier=${tier.name} (id=${tier.id}), Capacity=${tier.capacity}, Remaining=${tier.remaining}`,
    );

    return {
        tierId: tier.id,
        initialRemaining: tier.remaining,
    };
}

export default function (data) {
    const payload = JSON.stringify({
        ticket_tier_id: data.tierId,
        buyer_name: `Load Test User ${__VU}-${__ITER}`,
        buyer_email: `vu${__VU}.iter${__ITER}@loadtest.ticketrs.my`,
        quantity: 1,
    });

    const res = http.post(`${BASE_URL}/api/events/${EVENT_SLUG}/reserve`, payload, {
        headers: {
            'Content-Type': 'application/json',
            Accept: 'application/json',
        },
    });

    if (res.status === 201) {
        reservedCount.add(1);
    } else if (res.status === 409) {
        soldOutCount.add(1);
    } else {
        unexpectedErrors.add(1);
        console.error(`Unexpected HTTP ${res.status}: ${res.body}`);
    }

    check(res, {
        'status is 201 Created or 409 Sold Out': (r) => r.status === 201 || r.status === 409,
    });
}

export function teardown(data) {
    const res = http.get(`${BASE_URL}/api/events/${EVENT_SLUG}`);
    const body = res.json();
    const tier = body.tiers.find((t) => t.id === data.tierId);

    console.log(
        `[teardown] Tier=${tier.name}: InitialRemaining=${data.initialRemaining}, FinalRemaining=${tier.remaining}, Delta=${data.initialRemaining - tier.remaining}`,
    );

    if (tier.remaining < 0) {
        throw new Error(`OVERSELL DETECTED! Final remaining = ${tier.remaining}`);
    }
}
