import { router, useForm } from '@inertiajs/react';
import { Trash2, UserPlus, Users } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { Badge, Button, Card, ConfirmDialog, Field, Input, SectionLabel, Select } from './ui';

export type EventMemberRole = 'manager' | 'finance' | 'checkin';

export interface EventMemberRecord {
    id: number;
    user_id: number;
    name: string;
    email: string;
    role: EventMemberRole;
    created_at: string;
}

interface Props {
    eventSlug: string;
    members: EventMemberRecord[];
}

const ROLE_LABELS: Record<EventMemberRole, string> = {
    manager: 'Manager',
    finance: 'Finance',
    checkin: 'Check-in Staff',
};

const ROLE_TONES: Record<EventMemberRole, 'brand' | 'info' | 'neutral'> = {
    manager: 'brand',
    finance: 'info',
    checkin: 'neutral',
};

const ROLE_DESCRIPTIONS: Record<EventMemberRole, string> = {
    manager: 'Edit event, checkout, audience, orders, exports & scanner (cannot delete event or manage team)',
    finance: 'View dashboard, approve/void orders, bulk invoices, comp orders, CSV exports & scanner',
    checkin: 'Door scanner & ticket check-in only (no revenue or event settings)',
};

export default function EventTeamPanel({ eventSlug, members }: Props) {
    const [busyId, setBusyId] = useState<number | null>(null);
    const [removeTarget, setRemoveTarget] = useState<EventMemberRecord | null>(null);

    const inviteForm = useForm<{ email: string; role: EventMemberRole }>({
        email: '',
        role: 'checkin',
    });

    function handleInvite(e: FormEvent) {
        e.preventDefault();
        inviteForm.post(`/dashboard/events/${eventSlug}/members`, {
            preserveScroll: true,
            onSuccess: () => inviteForm.reset('email'),
        });
    }

    function handleRoleChange(memberId: number, role: EventMemberRole) {
        router.patch(
            `/dashboard/events/${eventSlug}/members/${memberId}`,
            { role },
            {
                preserveScroll: true,
                onStart: () => setBusyId(memberId),
                onFinish: () => setBusyId(null),
            },
        );
    }

    function handleRemove() {
        if (!removeTarget) {
            return;
        }
        router.delete(`/dashboard/events/${eventSlug}/members/${removeTarget.id}`, {
            preserveScroll: true,
            onStart: () => setBusyId(removeTarget.id),
            onFinish: () => {
                setBusyId(null);
                setRemoveTarget(null);
            },
        });
    }

    return (
        <Card padding="md" className="mt-8">
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                    <div className="flex items-center gap-2">
                        <Users aria-hidden="true" className="h-4 w-4 text-brand-text" />
                        <SectionLabel>Event Team &amp; Co-Organizers ({members.length})</SectionLabel>
                    </div>
                    <p className="mt-1 text-xs text-ink-muted">
                        Grant existing TicketRS accounts scoped access to manage this event, handle orders and invoices,
                        or check in attendees at the door.
                    </p>
                </div>
            </div>

            <form
                onSubmit={handleInvite}
                className="mt-4 grid gap-3 rounded-2xl border border-line bg-surface-inset p-4 sm:grid-cols-[1fr_12rem_auto] sm:items-end"
            >
                <Field id="team-member-email" label="Member Email" error={inviteForm.errors.email}>
                    <Input
                        name="email"
                        type="email"
                        inputMode="email"
                        required
                        autoComplete="off"
                        spellCheck={false}
                        controlSize="sm"
                        value={inviteForm.data.email}
                        invalid={Boolean(inviteForm.errors.email)}
                        onChange={(e) => inviteForm.setData('email', e.target.value)}
                        placeholder="teammate@example.my"
                    />
                </Field>

                <Field id="team-member-role" label="Role" error={inviteForm.errors.role}>
                    <Select
                        name="role"
                        controlSize="sm"
                        value={inviteForm.data.role}
                        onChange={(e) => inviteForm.setData('role', e.target.value as EventMemberRole)}
                    >
                        <option value="manager">Manager</option>
                        <option value="finance">Finance</option>
                        <option value="checkin">Check-in Staff</option>
                    </Select>
                </Field>

                <Button type="submit" size="sm" disabled={inviteForm.processing}>
                    <UserPlus aria-hidden="true" className="h-3.5 w-3.5" />
                    <span>{inviteForm.processing ? 'Adding...' : 'Add Member'}</span>
                </Button>

                <p className="text-[11px] text-ink-subtle sm:col-span-3">{ROLE_DESCRIPTIONS[inviteForm.data.role]}</p>
            </form>

            {members.length === 0 ? (
                <p className="mt-4 text-xs text-ink-muted">
                    No co-organizers added yet. Only you (and site admins) can access this event right now.
                </p>
            ) : (
                <div className="mt-4 divide-y divide-line rounded-2xl border border-line bg-surface-inset px-3">
                    {members.map((member) => {
                        const busy = busyId === member.id;
                        return (
                            <div
                                key={member.id}
                                className="flex flex-wrap items-center justify-between gap-3 py-3 text-xs"
                            >
                                <div className="min-w-0 flex-1">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="font-semibold text-ink">{member.name}</span>
                                        <Badge tone={ROLE_TONES[member.role]}>{ROLE_LABELS[member.role]}</Badge>
                                    </div>
                                    <div className="mt-0.5 truncate font-mono text-[11px] text-ink-muted">
                                        {member.email}
                                    </div>
                                </div>

                                <div className="flex items-center gap-2">
                                    <Select
                                        aria-label={`Role for ${member.name}`}
                                        controlSize="sm"
                                        disabled={busy}
                                        value={member.role}
                                        onChange={(e) => handleRoleChange(member.id, e.target.value as EventMemberRole)}
                                        className="w-36"
                                    >
                                        <option value="manager">Manager</option>
                                        <option value="finance">Finance</option>
                                        <option value="checkin">Check-in Staff</option>
                                    </Select>

                                    <Button
                                        type="button"
                                        variant="danger-ghost"
                                        size="icon"
                                        aria-label={`Remove ${member.name} from team`}
                                        disabled={busy}
                                        onClick={() => setRemoveTarget(member)}
                                    >
                                        <Trash2 aria-hidden="true" className="h-3.5 w-3.5" />
                                    </Button>
                                </div>
                            </div>
                        );
                    })}
                </div>
            )}

            <ConfirmDialog
                open={removeTarget !== null}
                onClose={() => setRemoveTarget(null)}
                onConfirm={handleRemove}
                title="Remove team member?"
                description={
                    removeTarget
                        ? `${removeTarget.name} (${removeTarget.email}) will immediately lose ${ROLE_LABELS[removeTarget.role]} access to this event.`
                        : ''
                }
                confirmLabel="Remove Member"
                processing={removeTarget !== null && busyId === removeTarget.id}
            />
        </Card>
    );
}
