import { router, useForm } from '@inertiajs/react';
import { CalendarClock, Layers, MapPin, Pencil, Plus, QrCode, Shield, Trash2, X } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { formatEventSchedule, type EventRecord, type EventSessionRecord, type TicketTier } from '../types/ticketing';
import { Badge, Button, ButtonLink, Card, Field, Input, SectionLabel, Select } from './ui';

interface Props {
    event: EventRecord;
    tiers: TicketTier[];
    sessions: EventSessionRecord[];
    locale: string;
}

interface SessionFormData {
    name: string;
    description: string;
    location: string;
    starts_at: string;
    ends_at: string;
    allowed_tier_id: string;
}

function makeEmptyForm(): SessionFormData {
    return {
        name: '',
        description: '',
        location: '',
        starts_at: '',
        ends_at: '',
        allowed_tier_id: '',
    };
}

function toLocalDatetimeInput(iso: string | null, timezone: string): string {
    if (!iso) {
        return '';
    }

    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) {
        return '';
    }

    try {
        const formatted = new Intl.DateTimeFormat('sv-SE', {
            timeZone: timezone,
            hourCycle: 'h23',
            year: 'numeric',
            month: '2-digit',
            day: '2-digit',
            hour: '2-digit',
            minute: '2-digit',
        }).format(parsed);
        return formatted.replace(' ', 'T');
    } catch {
        return iso.slice(0, 16);
    }
}

export default function EventSessionsPanel({ event, tiers, sessions, locale }: Props) {
    const [editingId, setEditingId] = useState<number | null>(null);
    const [confirmDeleteId, setConfirmDeleteId] = useState<number | null>(null);
    const [busyId, setBusyId] = useState<number | null>(null);

    const { data, setData, transform, post, put, processing, errors, clearErrors } =
        useForm<SessionFormData>(makeEmptyForm());
    const formErrors = errors as Record<string, string | undefined>;
    const isEditing = editingId !== null;

    function startEdit(session: EventSessionRecord) {
        clearErrors();
        setConfirmDeleteId(null);
        setEditingId(session.id);
        setData({
            name: session.name,
            description: session.description ?? '',
            location: session.location ?? '',
            starts_at: toLocalDatetimeInput(session.starts_at, event.timezone),
            ends_at: toLocalDatetimeInput(session.ends_at, event.timezone),
            allowed_tier_id: session.allowed_tier_id !== null ? String(session.allowed_tier_id) : '',
        });
    }

    function resetForm() {
        clearErrors();
        setEditingId(null);
        setData(makeEmptyForm());
    }

    function handleSubmit(e: FormEvent) {
        e.preventDefault();

        transform((current) => {
            const parsedTier = Number.parseInt(current.allowed_tier_id, 10);
            return {
                name: current.name.trim(),
                description: current.description.trim() || null,
                location: current.location.trim() || null,
                starts_at: current.starts_at.trim() || null,
                ends_at: current.ends_at.trim() || null,
                allowed_tier_id: current.allowed_tier_id && !Number.isNaN(parsedTier) ? parsedTier : null,
            };
        });

        if (editingId !== null) {
            put(`/dashboard/events/${event.slug}/sessions/${editingId}`, {
                preserveScroll: true,
                onSuccess: resetForm,
            });
        } else {
            post(`/dashboard/events/${event.slug}/sessions`, {
                preserveScroll: true,
                onSuccess: resetForm,
            });
        }
    }

    function deleteSession(id: number) {
        setBusyId(id);
        router.delete(`/dashboard/events/${event.slug}/sessions/${id}`, {
            preserveScroll: true,
            onSuccess: () => {
                setConfirmDeleteId(null);
                if (editingId === id) {
                    resetForm();
                }
            },
            onFinish: () => setBusyId(null),
        });
    }

    return (
        <Card padding="md" className="p-5 sm:p-6">
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                    <div className="flex items-center gap-2">
                        <Layers aria-hidden="true" className="h-4 w-4 text-brand-text" />
                        <SectionLabel>Sessions &amp; Track Check-In ({sessions.length})</SectionLabel>
                    </div>
                    <p className="mt-1 text-xs leading-relaxed text-ink-muted">
                        Add optional workshops, meal counters, or conference tracks with independent scan locks and
                        optional ticket-tier rules inside the offline door scanner.
                    </p>
                </div>
            </div>

            <form onSubmit={handleSubmit} className="mt-4 rounded-2xl border border-line bg-surface-inset p-4">
                <div className="mb-3 flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-ink">
                        {isEditing ? 'Edit Session / Track' : 'Add Session / Track'}
                    </span>
                    {isEditing && (
                        <Button type="button" variant="subtle" size="xs" onClick={resetForm}>
                            <X className="h-3.5 w-3.5" />
                            <span>Cancel Edit</span>
                        </Button>
                    )}
                </div>

                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                    <Field id="session-name" label="Session Name" error={formErrors.name}>
                        <Input
                            id="session-name"
                            name="name"
                            type="text"
                            maxLength={120}
                            value={data.name}
                            invalid={Boolean(formErrors.name)}
                            onChange={(e) => setData('name', e.target.value)}
                            placeholder="e.g. Workshop A or Lunch Voucher"
                        />
                    </Field>

                    <Field id="session-location" label="Location / Room (Optional)" error={formErrors.location}>
                        <Input
                            id="session-location"
                            name="location"
                            type="text"
                            maxLength={160}
                            value={data.location}
                            invalid={Boolean(formErrors.location)}
                            onChange={(e) => setData('location', e.target.value)}
                            placeholder="e.g. Room 204 or Dining Hall"
                        />
                    </Field>

                    <Field id="session-allowed-tier" label="Admission Rule" error={formErrors.allowed_tier_id}>
                        <Select
                            id="session-allowed-tier"
                            name="allowed_tier_id"
                            value={data.allowed_tier_id}
                            invalid={Boolean(formErrors.allowed_tier_id)}
                            onChange={(e) => setData('allowed_tier_id', e.target.value)}
                        >
                            <option value="">All ticket tiers allowed</option>
                            {tiers.map((tier) => (
                                <option key={tier.id} value={String(tier.id)}>
                                    {tier.name} only
                                </option>
                            ))}
                        </Select>
                    </Field>

                    <Field id="session-starts-at" label={`Starts At (${event.timezone})`} error={formErrors.starts_at}>
                        <Input
                            id="session-starts-at"
                            name="starts_at"
                            type="datetime-local"
                            value={data.starts_at}
                            invalid={Boolean(formErrors.starts_at)}
                            onChange={(e) => setData('starts_at', e.target.value)}
                        />
                    </Field>

                    <Field id="session-ends-at" label={`Ends At (${event.timezone})`} error={formErrors.ends_at}>
                        <Input
                            id="session-ends-at"
                            name="ends_at"
                            type="datetime-local"
                            value={data.ends_at}
                            invalid={Boolean(formErrors.ends_at)}
                            onChange={(e) => setData('ends_at', e.target.value)}
                        />
                    </Field>

                    <Field id="session-description" label="Notes (Optional)" error={formErrors.description}>
                        <Input
                            id="session-description"
                            name="description"
                            type="text"
                            maxLength={300}
                            value={data.description}
                            invalid={Boolean(formErrors.description)}
                            onChange={(e) => setData('description', e.target.value)}
                            placeholder="e.g. One redemption per attendee"
                        />
                    </Field>
                </div>

                <div className="mt-4 flex justify-end">
                    <Button type="submit" variant="secondary" size="sm" disabled={processing}>
                        <Plus className="h-3.5 w-3.5" />
                        <span>{processing ? 'Saving...' : isEditing ? 'Save Session' : 'Create Session'}</span>
                    </Button>
                </div>
            </form>

            {sessions.length > 0 && (
                <div className="mt-4 divide-y divide-line/80">
                    {sessions.map((session) => {
                        const pct =
                            session.eligible_count > 0
                                ? Math.round((session.checked_in_count / session.eligible_count) * 100)
                                : 0;

                        return (
                            <div
                                key={session.id}
                                className="flex flex-wrap items-center justify-between gap-3 py-3 text-xs"
                            >
                                <div className="min-w-0 flex-1 space-y-1">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="font-semibold text-ink">{session.name}</span>
                                        <Badge tone="brand" size="sm" mono>
                                            {session.checked_in_count}/{session.eligible_count} ({pct}%)
                                        </Badge>
                                        {session.allowed_tier_name ? (
                                            <Badge tone="info" size="sm">
                                                <Shield className="h-3 w-3" />
                                                <span>{session.allowed_tier_name} only</span>
                                            </Badge>
                                        ) : (
                                            <Badge tone="neutral" size="sm">
                                                All Tiers
                                            </Badge>
                                        )}
                                        {editingId === session.id && (
                                            <Badge tone="brand" size="sm">
                                                Editing
                                            </Badge>
                                        )}
                                    </div>

                                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-ink-muted">
                                        {session.location && (
                                            <span className="inline-flex items-center gap-1">
                                                <MapPin className="h-3 w-3 text-ink-subtle" />
                                                <span>{session.location}</span>
                                            </span>
                                        )}
                                        {session.starts_at && (
                                            <span className="inline-flex items-center gap-1">
                                                <CalendarClock className="h-3 w-3 text-ink-subtle" />
                                                <span>
                                                    {formatEventSchedule(
                                                        session.starts_at,
                                                        session.ends_at,
                                                        event.timezone,
                                                        locale,
                                                    )}
                                                </span>
                                            </span>
                                        )}
                                        {session.description && <span>{session.description}</span>}
                                    </div>
                                </div>

                                <div className="flex flex-wrap items-center gap-1.5">
                                    <ButtonLink
                                        href={`/events/${event.slug}/scanner?session=${session.id}`}
                                        variant="brand-outline"
                                        size="xs"
                                    >
                                        <QrCode className="h-3 w-3" />
                                        <span>Scanner</span>
                                    </ButtonLink>
                                    <Button type="button" variant="subtle" size="xs" onClick={() => startEdit(session)}>
                                        <Pencil className="h-3 w-3" />
                                        <span>Edit</span>
                                    </Button>
                                    {confirmDeleteId === session.id ? (
                                        <Button
                                            type="button"
                                            variant="danger"
                                            size="xs"
                                            disabled={busyId === session.id}
                                            onClick={() => deleteSession(session.id)}
                                        >
                                            Confirm Delete
                                        </Button>
                                    ) : (
                                        <Button
                                            type="button"
                                            variant="subtle"
                                            size="xs"
                                            onClick={() => setConfirmDeleteId(session.id)}
                                        >
                                            <Trash2 className="h-3 w-3" />
                                            <span>Delete</span>
                                        </Button>
                                    )}
                                </div>
                            </div>
                        );
                    })}
                </div>
            )}
        </Card>
    );
}
