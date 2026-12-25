import { router, useForm, usePage } from '@inertiajs/react';
import { Pause, Pencil, Play, Plus, RefreshCw, Send, Trash2, Webhook, X } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import {
    formatEventDate,
    type EventRecord,
    type SharedPageProps,
    type WebhookDeliveryRecord,
    type WebhookEndpointRecord,
    type WebhookEventType,
} from '../types/ticketing';
import { Badge, Banner, Button, Card, CopyButton, Field, Input, SectionLabel } from './ui';

const EVENT_TYPE_OPTIONS: { value: WebhookEventType; label: string; description: string }[] = [
    { value: 'order.paid', label: 'order.paid', description: 'When an order is confirmed and tickets are minted' },
    { value: 'order.voided', label: 'order.voided', description: 'When an organizer voids a paid order' },
    {
        value: 'ticket.checked_in',
        label: 'ticket.checked_in',
        description: 'When a pass is admitted at the door scanner',
    },
    {
        value: 'ticket.transferred',
        label: 'ticket.transferred',
        description: 'When a ticket is transferred and rotated to a new QR',
    },
];

interface Props {
    event: EventRecord;
    endpoints: WebhookEndpointRecord[];
    deliveries: WebhookDeliveryRecord[];
    locale: string;
}

interface EndpointFormData {
    url: string;
    description: string;
    events: WebhookEventType[];
    is_active: boolean;
    rotate_secret: boolean;
}

function makeEmptyForm(): EndpointFormData {
    return {
        url: '',
        description: '',
        events: ['order.paid', 'ticket.checked_in'],
        is_active: true,
        rotate_secret: false,
    };
}

export default function OrganizerWebhooksPanel({ event, endpoints, deliveries, locale }: Props) {
    const page = usePage<SharedPageProps>();
    const createdSecret = typeof page.flash?.createdWebhookSecret === 'string' ? page.flash.createdWebhookSecret : null;

    const [editingId, setEditingId] = useState<number | null>(null);
    const [confirmDeleteId, setConfirmDeleteId] = useState<number | null>(null);
    const [busyEndpointId, setBusyEndpointId] = useState<number | null>(null);
    const [busyDeliveryId, setBusyDeliveryId] = useState<number | null>(null);

    const { data, setData, post, put, processing, errors, clearErrors } = useForm<EndpointFormData>(makeEmptyForm());
    const formErrors = errors as Record<string, string | undefined>;
    const isEditing = editingId !== null;

    function toggleEventType(kind: WebhookEventType) {
        if (data.events.includes(kind)) {
            setData(
                'events',
                data.events.filter((item) => item !== kind),
            );
        } else {
            setData('events', [...data.events, kind]);
        }
    }

    function startEdit(endpoint: WebhookEndpointRecord) {
        clearErrors();
        setConfirmDeleteId(null);
        setEditingId(endpoint.id);
        setData({
            url: endpoint.url,
            description: endpoint.description ?? '',
            events: endpoint.events.filter((e): e is WebhookEventType =>
                EVENT_TYPE_OPTIONS.some((opt) => opt.value === e),
            ),
            is_active: endpoint.is_active,
            rotate_secret: false,
        });
    }

    function resetForm() {
        clearErrors();
        setEditingId(null);
        setData(makeEmptyForm());
    }

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        if (isEditing && editingId !== null) {
            put(`/dashboard/events/${event.slug}/webhooks/${editingId}`, {
                preserveScroll: true,
                onSuccess: () => resetForm(),
            });
            return;
        }

        post(`/dashboard/events/${event.slug}/webhooks`, {
            preserveScroll: true,
            onSuccess: () => resetForm(),
        });
    }

    function toggleActive(endpoint: WebhookEndpointRecord) {
        setBusyEndpointId(endpoint.id);
        router.put(
            `/dashboard/events/${event.slug}/webhooks/${endpoint.id}`,
            {
                url: endpoint.url,
                description: endpoint.description ?? '',
                events: endpoint.events,
                is_active: !endpoint.is_active,
                rotate_secret: false,
            },
            {
                preserveScroll: true,
                onFinish: () => setBusyEndpointId(null),
            },
        );
    }

    function sendTest(endpoint: WebhookEndpointRecord) {
        setBusyEndpointId(endpoint.id);
        router.post(
            `/dashboard/events/${event.slug}/webhooks/${endpoint.id}/test`,
            {},
            {
                preserveScroll: true,
                onFinish: () => setBusyEndpointId(null),
            },
        );
    }

    function removeEndpoint(endpointId: number) {
        setBusyEndpointId(endpointId);
        router.delete(`/dashboard/events/${event.slug}/webhooks/${endpointId}`, {
            preserveScroll: true,
            onSuccess: () => {
                setConfirmDeleteId(null);
                if (editingId === endpointId) {
                    resetForm();
                }
            },
            onFinish: () => setBusyEndpointId(null),
        });
    }

    function redeliver(delivery: WebhookDeliveryRecord) {
        setBusyDeliveryId(delivery.id);
        router.post(
            `/dashboard/events/${event.slug}/webhook-deliveries/${delivery.id}/redeliver`,
            {},
            {
                preserveScroll: true,
                onFinish: () => setBusyDeliveryId(null),
            },
        );
    }

    return (
        <Card padding="md" className="p-5">
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                    <div className="flex items-center gap-2">
                        <Webhook aria-hidden="true" className="h-4 w-4 text-brand-text" />
                        <SectionLabel>Organizer Webhooks ({endpoints.length}/5)</SectionLabel>
                    </div>
                    <p className="mt-1 text-xs text-ink-muted">
                        Stream HMAC-SHA256 signed JSON notifications (<code>X-TicketRS-Signature</code>) to your HTTPS
                        endpoint when tickets are purchased, voided, transferred, or scanned.
                    </p>
                </div>
            </div>

            {createdSecret && (
                <Banner tone="brand" className="mt-4 p-4">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <span className="text-xs font-semibold text-brand-soft">
                            Shown once — store this secret to verify X-TicketRS-Signature headers
                        </span>
                        <CopyButton
                            value={createdSecret}
                            label="Copy Secret"
                            copiedLabel="Copied!"
                            ariaLabel="Copy webhook signing secret"
                            variant="secondary"
                            size="xs"
                        />
                    </div>
                    <p className="mt-2 break-all font-mono text-xs text-ink">{createdSecret}</p>
                </Banner>
            )}

            <form
                onSubmit={handleSubmit}
                className="mt-5 space-y-4 rounded-2xl border border-line bg-surface-inset p-4"
            >
                <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-ink">
                        {isEditing ? 'Edit Webhook Endpoint' : 'Add HTTPS Webhook Endpoint'}
                    </span>
                    {isEditing && (
                        <Button type="button" variant="ghost" size="xs" onClick={resetForm}>
                            <X className="h-3.5 w-3.5" />
                            <span>Cancel Edit</span>
                        </Button>
                    )}
                </div>

                <div className="grid gap-3 sm:grid-cols-2">
                    <Field
                        label="HTTPS Endpoint URL"
                        hint="Public HTTPS URL on port 443 or 8443."
                        error={formErrors.url}
                    >
                        <Input
                            type="url"
                            mono
                            controlSize="sm"
                            required
                            maxLength={500}
                            value={data.url}
                            invalid={Boolean(formErrors.url)}
                            onChange={(e) => setData('url', e.target.value)}
                            placeholder="https://hooks.example.org/ticketrs"
                        />
                    </Field>

                    <Field label="Description (Optional)" error={formErrors.description}>
                        <Input
                            type="text"
                            controlSize="sm"
                            maxLength={160}
                            value={data.description}
                            invalid={Boolean(formErrors.description)}
                            onChange={(e) => setData('description', e.target.value)}
                            placeholder="e.g. CRM / Slack relay"
                        />
                    </Field>
                </div>

                <div className="space-y-2">
                    <span className="text-xs font-medium text-ink-secondary">Subscribed Events</span>
                    <div className="grid gap-2 sm:grid-cols-2">
                        {EVENT_TYPE_OPTIONS.map((option) => (
                            <label
                                key={option.value}
                                className="flex cursor-pointer items-start gap-2.5 rounded-xl border border-line bg-surface px-3 py-2 text-xs"
                            >
                                <input
                                    type="checkbox"
                                    checked={data.events.includes(option.value)}
                                    onChange={() => toggleEventType(option.value)}
                                    className="mt-0.5 h-4 w-4 rounded border-line-strong accent-brand"
                                />
                                <span>
                                    <span className="block font-mono font-medium text-ink">{option.label}</span>
                                    <span className="text-[11px] text-ink-muted">{option.description}</span>
                                </span>
                            </label>
                        ))}
                    </div>
                    {formErrors.events && <p className="text-xs text-danger-soft">{formErrors.events}</p>}
                </div>

                <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="flex flex-wrap items-center gap-4">
                        <label className="flex cursor-pointer items-center gap-2 text-xs text-ink-secondary">
                            <input
                                type="checkbox"
                                checked={data.is_active}
                                onChange={(e) => setData('is_active', e.target.checked)}
                                className="h-4 w-4 rounded border-line-strong accent-brand"
                            />
                            <span>Active</span>
                        </label>

                        {isEditing && (
                            <label className="flex cursor-pointer items-center gap-2 text-xs text-warning-soft">
                                <input
                                    type="checkbox"
                                    checked={data.rotate_secret}
                                    onChange={(e) => setData('rotate_secret', e.target.checked)}
                                    className="h-4 w-4 rounded border-line-strong accent-warning"
                                />
                                <span>Rotate signing secret</span>
                            </label>
                        )}
                    </div>

                    <Button
                        type="submit"
                        variant="secondary"
                        size="sm"
                        disabled={processing || (!isEditing && endpoints.length >= 5)}
                    >
                        <Plus className="h-3.5 w-3.5" />
                        <span>{processing ? 'Saving...' : isEditing ? 'Save Webhook' : 'Add Endpoint'}</span>
                    </Button>
                </div>
            </form>

            {endpoints.length > 0 && (
                <div className="mt-5 space-y-2.5">
                    <SectionLabel>Configured Endpoints</SectionLabel>
                    {endpoints.map((endpoint) => {
                        const busy = busyEndpointId === endpoint.id;
                        return (
                            <Card key={endpoint.id} variant="inset" padding="sm" className="space-y-2">
                                <div className="flex flex-wrap items-start justify-between gap-3">
                                    <div className="min-w-0 flex-1">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <span className="break-all font-mono text-xs font-semibold text-ink">
                                                {endpoint.url}
                                            </span>
                                            <Badge tone={endpoint.is_active ? 'success' : 'neutral'}>
                                                {endpoint.is_active ? 'Active' : 'Paused'}
                                            </Badge>
                                        </div>
                                        {endpoint.description && (
                                            <p className="mt-0.5 text-xs text-ink-muted">{endpoint.description}</p>
                                        )}
                                        <div className="mt-2 flex flex-wrap items-center gap-1.5">
                                            {endpoint.events.map((name) => (
                                                <Badge key={name} tone="neutral" mono>
                                                    {name}
                                                </Badge>
                                            ))}
                                            <span className="font-mono text-[11px] text-ink-subtle">
                                                Secret: {endpoint.secret_hint}
                                            </span>
                                        </div>
                                    </div>

                                    <div className="flex flex-wrap items-center gap-1.5">
                                        <Button
                                            type="button"
                                            variant="secondary"
                                            size="xs"
                                            disabled={busy}
                                            onClick={() => sendTest(endpoint)}
                                        >
                                            <Send className="h-3 w-3" />
                                            <span>Send Test</span>
                                        </Button>
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="xs"
                                            disabled={busy}
                                            onClick={() => toggleActive(endpoint)}
                                        >
                                            {endpoint.is_active ? (
                                                <>
                                                    <Pause className="h-3 w-3" />
                                                    <span>Pause</span>
                                                </>
                                            ) : (
                                                <>
                                                    <Play className="h-3 w-3" />
                                                    <span>Resume</span>
                                                </>
                                            )}
                                        </Button>
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="xs"
                                            disabled={busy}
                                            onClick={() => startEdit(endpoint)}
                                        >
                                            <Pencil className="h-3 w-3" />
                                            <span>Edit</span>
                                        </Button>
                                        {confirmDeleteId === endpoint.id ? (
                                            <div className="flex items-center gap-1">
                                                <Button
                                                    type="button"
                                                    variant="danger"
                                                    size="xs"
                                                    disabled={busy}
                                                    onClick={() => removeEndpoint(endpoint.id)}
                                                >
                                                    Confirm
                                                </Button>
                                                <Button
                                                    type="button"
                                                    variant="ghost"
                                                    size="xs"
                                                    disabled={busy}
                                                    onClick={() => setConfirmDeleteId(null)}
                                                >
                                                    Cancel
                                                </Button>
                                            </div>
                                        ) : (
                                            <Button
                                                type="button"
                                                variant="danger-ghost"
                                                size="xs"
                                                disabled={busy}
                                                onClick={() => setConfirmDeleteId(endpoint.id)}
                                            >
                                                <Trash2 className="h-3 w-3" />
                                                <span>Delete</span>
                                            </Button>
                                        )}
                                    </div>
                                </div>
                            </Card>
                        );
                    })}
                </div>
            )}

            {deliveries.length > 0 && (
                <div className="mt-6 space-y-2.5">
                    <SectionLabel>Recent Deliveries ({deliveries.length})</SectionLabel>
                    <div className="divide-y divide-line/80 rounded-2xl border border-line bg-surface-inset px-3">
                        {deliveries.map((delivery) => {
                            const statusTone =
                                delivery.status === 'delivered'
                                    ? 'success'
                                    : delivery.status === 'failed'
                                      ? 'danger'
                                      : 'warning';
                            return (
                                <div
                                    key={delivery.id}
                                    className="flex flex-wrap items-start justify-between gap-2 py-2.5 text-xs"
                                >
                                    <div className="min-w-0 flex-1">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <Badge tone={statusTone}>{delivery.status}</Badge>
                                            <span className="font-mono font-semibold text-ink">
                                                {delivery.event_type}
                                            </span>
                                            {delivery.response_status != null && (
                                                <Badge
                                                    tone={delivery.response_status < 300 ? 'neutral' : 'danger'}
                                                    mono
                                                >
                                                    HTTP {delivery.response_status}
                                                </Badge>
                                            )}
                                            <span className="font-mono text-[11px] text-ink-subtle tabular-nums">
                                                {delivery.attempts} attempt(s)
                                            </span>
                                        </div>
                                        <div className="mt-1 break-all font-mono text-[11px] text-ink-muted">
                                            {delivery.endpoint_url}
                                        </div>
                                        {delivery.error_message && (
                                            <div className="mt-1 text-[11px] text-danger-soft">
                                                {delivery.error_message}
                                            </div>
                                        )}
                                    </div>

                                    <div className="flex shrink-0 items-center gap-2">
                                        <span className="font-mono text-[11px] text-ink-subtle tabular-nums">
                                            {formatEventDate(
                                                delivery.last_attempted_at ?? delivery.created_at,
                                                locale,
                                                event.timezone,
                                            )}
                                        </span>
                                        {delivery.status !== 'delivered' && (
                                            <Button
                                                type="button"
                                                variant="secondary"
                                                size="xs"
                                                disabled={busyDeliveryId === delivery.id}
                                                onClick={() => redeliver(delivery)}
                                            >
                                                <RefreshCw className="h-3 w-3" />
                                                <span>Redeliver</span>
                                            </Button>
                                        )}
                                    </div>
                                </div>
                            );
                        })}
                    </div>
                </div>
            )}
        </Card>
    );
}
