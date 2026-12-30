import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import {
    AlertTriangle,
    ArrowLeft,
    ArrowRightLeft,
    Ban,
    BarChart3,
    CalendarClock,
    CheckCircle2,
    ChevronLeft,
    ChevronRight,
    Download,
    ExternalLink,
    Layers,
    Lock,
    Pencil,
    QrCode,
    ReceiptText,
    RotateCcw,
    Search,
    Share2,
    Users,
    Webhook,
} from 'lucide-react';
import { useRef, useState, type FormEvent, type KeyboardEvent } from 'react';

import BulkBatchesPanel from '../../components/BulkBatchesPanel';
import CompTicketForm from '../../components/CompTicketForm';
import EventAddonsPanel from '../../components/EventAddonsPanel';
import EventAnalyticsPanel from '../../components/EventAnalyticsPanel';
import EventSeriesPanel from '../../components/EventSeriesPanel';
import EventSessionsPanel from '../../components/EventSessionsPanel';
import EventTeamPanel, { type EventMemberRecord } from '../../components/EventTeamPanel';
import OrderStatusBadge from '../../components/OrderStatusBadge';
import OrganizerWebhooksPanel from '../../components/OrganizerWebhooksPanel';
import PromoCodesPanel from '../../components/PromoCodesPanel';
import RegistrationQuestionsEditor from '../../components/RegistrationQuestionsEditor';
import WaitlistAndBroadcastPanel from '../../components/WaitlistAndBroadcastPanel';
import {
    Badge,
    Banner,
    Button,
    ButtonAnchor,
    ButtonLink,
    Card,
    cn,
    ConfirmDialog,
    CopyButton,
    Field,
    Input,
    SectionLabel,
} from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import {
    formatEventDate,
    formatEventSchedule,
    formatMoney,
    type BulkBatchRecord,
    type CheckInAuditRow,
    type EventAddonRecord,
    type EventAnalytics,
    type EventBroadcast,
    type EventQuestion,
    type EventRecord,
    type EventSeriesView,
    type EventSessionRecord,
    type OrderAddonRecord,
    type OrderAnswer,
    type OrderStatus,
    type PromoCodeRecord,
    type ReminderSummary,
    type SharedPageProps,
    type TicketTier,
    type TicketTransferRow,
    type WaitlistEntry,
    type WebhookDeliveryRecord,
    type WebhookEndpointRecord,
} from '../../types/ticketing';

interface OrderRow {
    id: number;
    reference: string;
    buyer_name: string;
    buyer_email: string;
    tier_name: string;
    quantity: number;
    promo_code: string | null;
    discount_sen: number;
    addons_total_sen?: number;
    total_sen: number;
    status: OrderStatus;
    is_comp: boolean;
    voided_at: string | null;
    void_reason: string | null;
    needs_refund_at: string | null;
    needs_refund_ref: string | null;
    receipt_note: string | null;
    receipt_image_url: string | null;
    invoice_url?: string | null;
    payment_provider: string | null;
    created_at: string;
    answers: OrderAnswer[];
    addons?: OrderAddonRecord[];
}

interface AttendeeRow {
    id: number;
    order_id: number;
    code: string;
    attendee_name: string;
    attendee_email: string;
    tier_name: string;
    checked_in_at: string | null;
    session_check_ins?: Record<string, string>;
    transfer_count: number;
    transferred_at: string | null;
    is_voided: boolean;
    answers: OrderAnswer[];
}

interface PaginationMeta {
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
    previous_page_url: string | null;
    next_page_url: string | null;
}

interface Props {
    event: EventRecord;
    tiers: TicketTier[];
    sessions?: EventSessionRecord[];
    addons?: EventAddonRecord[];
    bulkBatches?: BulkBatchRecord[];
    analytics?: EventAnalytics;
    eventSeries?: EventSeriesView | null;
    members?: EventMemberRecord[];
    permissions?: {
        canManageEvent: boolean;
        canManageFinance: boolean;
        canManageTeam: boolean;
        canDeleteEvent: boolean;
    };
    canPublishEvents?: boolean;
    capacitySummary?: {
        maxCapacity: number | null;
        totalAllocated: number;
        sharedRemaining: number | null;
    };
    reminderSummary?: ReminderSummary;
    webhookEndpoints?: WebhookEndpointRecord[];
    webhookDeliveries?: WebhookDeliveryRecord[];
    questions: EventQuestion[];
    promoCodes: PromoCodeRecord[];
    pendingOrders: OrderRow[];
    refundOrders: OrderRow[];
    orders: OrderRow[];
    ordersPagination: PaginationMeta;
    attendees: AttendeeRow[];
    attendeesPagination: PaginationMeta;
    recentUndoAudits: CheckInAuditRow[];
    recentTicketTransfers: TicketTransferRow[];
    filters: {
        ordersQ: string;
        attendeesQ: string;
    };
    waitlistEntries: WaitlistEntry[];
    waitlistCount: number;
    unnotifiedWaitlistCount: number;
    paidRecipientCount: number;
    broadcasts: EventBroadcast[];
    stats: {
        revenueSen: number;
        ticketsIssued: number;
        ticketsCheckedIn: number;
    };
    links: {
        signedScannerUrl: string;
        publicEventUrl: string;
        embedUrl?: string;
        webhookUrl: string | null;
        csvExportUrl: string;
        ordersCsvUrl?: string;
        checkInsCsvUrl?: string;
    };
}

type EventTab = 'operations' | 'checkout' | 'audience' | 'analytics';
const EVENT_TABS: EventTab[] = ['operations', 'checkout', 'audience', 'analytics'];

function parseEventTab(url: string): EventTab {
    const queryIndex = url.indexOf('?');
    if (queryIndex === -1) {
        return 'operations';
    }
    const raw = new URLSearchParams(url.slice(queryIndex + 1)).get('tab');
    return raw && (EVENT_TABS as string[]).includes(raw) ? (raw as EventTab) : 'operations';
}

export default function EventShow({
    event,
    tiers,
    sessions = [],
    addons = [],
    bulkBatches = [],
    analytics,
    eventSeries = null,
    members = [],
    permissions = {
        canManageEvent: true,
        canManageFinance: true,
        canManageTeam: true,
        canDeleteEvent: true,
    },
    canPublishEvents = true,
    capacitySummary,
    reminderSummary,
    webhookEndpoints = [],
    webhookDeliveries = [],
    questions,
    promoCodes,
    pendingOrders,
    refundOrders,
    orders,
    ordersPagination,
    attendees,
    attendeesPagination,
    recentUndoAudits,
    recentTicketTransfers,
    filters,
    waitlistEntries,
    waitlistCount,
    unnotifiedWaitlistCount,
    paidRecipientCount,
    broadcasts,
    stats,
    links,
}: Props) {
    const page = usePage<SharedPageProps>();
    const { props } = page;
    const locale = props.site?.defaultLocale ?? 'en-MY';
    const canManageEvent = permissions.canManageEvent;
    const canManageTeam = permissions.canManageTeam;
    const visibleTabs: EventTab[] = canManageEvent ? EVENT_TABS : ['operations', 'analytics'];
    const [activeTab, setActiveTab] = useState<EventTab>(() => {
        const parsed = parseEventTab(page.url);
        return canManageEvent || parsed === 'analytics' ? parsed : 'operations';
    });
    const tabRefs = useRef<Partial<Record<EventTab, HTMLButtonElement | null>>>({});
    const [voidingRef, setVoidingRef] = useState<string | null>(null);
    const [voidReason, setVoidReason] = useState('');
    const [voidSubmitting, setVoidSubmitting] = useState(false);
    const [undoTarget, setUndoTarget] = useState<{
        attendee: AttendeeRow;
        sessionId: number | null;
        sessionName: string | null;
    } | null>(null);
    const [undoReason, setUndoReason] = useState('');
    const [undoSubmitting, setUndoSubmitting] = useState(false);
    const [editTicketTarget, setEditTicketTarget] = useState<AttendeeRow | null>(null);
    const [transferTicketTarget, setTransferTicketTarget] = useState<AttendeeRow | null>(null);
    const [ordersSearch, setOrdersSearch] = useState(filters.ordersQ ?? '');
    const [attendeesSearch, setAttendeesSearch] = useState(filters.attendeesQ ?? '');

    function selectTab(nextTab: EventTab) {
        setActiveTab(nextTab);
        if (typeof window !== 'undefined') {
            const url = new URL(window.location.href);
            if (nextTab === 'operations') {
                url.searchParams.delete('tab');
            } else {
                url.searchParams.set('tab', nextTab);
            }
            window.history.replaceState(window.history.state, '', `${url.pathname}${url.search}${url.hash}`);
        }
    }

    function handleTabKeyDown(eventKey: KeyboardEvent<HTMLButtonElement>, currentTab: EventTab) {
        const index = visibleTabs.indexOf(currentTab);
        let nextIndex: number | null = null;
        if (eventKey.key === 'ArrowRight') {
            nextIndex = (index + 1) % visibleTabs.length;
        } else if (eventKey.key === 'ArrowLeft') {
            nextIndex = (index - 1 + visibleTabs.length) % visibleTabs.length;
        } else if (eventKey.key === 'Home') {
            nextIndex = 0;
        } else if (eventKey.key === 'End') {
            nextIndex = visibleTabs.length - 1;
        }

        if (nextIndex !== null) {
            eventKey.preventDefault();
            const target = visibleTabs[nextIndex];
            selectTab(target);
            tabRefs.current[target]?.focus();
        }
    }

    const editTicketForm = useForm({
        attendee_name: '',
        attendee_email: '',
    });
    const transferTicketForm = useForm({
        to_name: '',
        to_email: '',
    });

    function openEditAttendee(attendee: AttendeeRow) {
        editTicketForm.setData({
            attendee_name: attendee.attendee_name,
            attendee_email: attendee.attendee_email,
        });
        editTicketForm.clearErrors();
        setEditTicketTarget(attendee);
    }

    function openTransferAttendee(attendee: AttendeeRow) {
        transferTicketForm.reset();
        transferTicketForm.clearErrors();
        setTransferTicketTarget(attendee);
    }

    function submitEditAttendee() {
        if (!editTicketTarget) {
            return;
        }
        editTicketForm.put(`/dashboard/events/${event.slug}/tickets/${editTicketTarget.id}`, {
            preserveScroll: true,
            onSuccess: () => setEditTicketTarget(null),
        });
    }

    function submitTransferAttendee() {
        if (!transferTicketTarget) {
            return;
        }
        transferTicketForm.post(`/dashboard/events/${event.slug}/tickets/${transferTicketTarget.id}/transfers`, {
            preserveScroll: true,
            onSuccess: () => setTransferTicketTarget(null),
        });
    }

    function submitUndoCheckIn() {
        if (!undoTarget) {
            return;
        }
        setUndoSubmitting(true);
        router.delete(`/dashboard/events/${event.slug}/tickets/${undoTarget.attendee.id}/check-in`, {
            data: {
                reason: undoReason.trim() || null,
                event_session_id: undoTarget.sessionId,
            },
            preserveScroll: true,
            onSuccess: () => {
                setUndoTarget(null);
                setUndoReason('');
            },
            onFinish: () => setUndoSubmitting(false),
        });
    }

    function applyFilter(key: 'orders_q' | 'attendees_q', value: string) {
        const params: Record<string, string> = {};
        const nextOrders = key === 'orders_q' ? value.trim() : filters.ordersQ.trim();
        const nextAttendees = key === 'attendees_q' ? value.trim() : filters.attendeesQ.trim();
        if (nextOrders) params.orders_q = nextOrders;
        if (nextAttendees) params.attendees_q = nextAttendees;
        if (activeTab !== 'operations') params.tab = activeTab;

        router.get(`/dashboard/events/${event.slug}`, params, {
            preserveState: true,
            preserveScroll: true,
            replace: true,
        });
    }

    function markRefundResolved(reference: string) {
        router.post(`/dashboard/orders/${reference}/refund-resolved`, {}, { preserveScroll: true });
    }

    function handleOrdersSearch(e: FormEvent) {
        e.preventDefault();
        applyFilter('orders_q', ordersSearch);
    }

    function handleAttendeesSearch(e: FormEvent) {
        e.preventDefault();
        applyFilter('attendees_q', attendeesSearch);
    }

    function approveOrder(reference: string) {
        router.post(`/dashboard/orders/${reference}/approve`, {}, { preserveScroll: true });
    }

    function submitVoidOrder(reference: string) {
        setVoidSubmitting(true);
        router.post(
            `/dashboard/orders/${reference}/void`,
            { void_reason: voidReason.trim() || null },
            {
                preserveScroll: true,
                onSuccess: () => {
                    setVoidingRef(null);
                    setVoidReason('');
                },
                onFinish: () => setVoidSubmitting(false),
            },
        );
    }

    const totalRemaining = tiers.reduce((sum, tier) => sum + Math.max(0, tier.remaining), 0);

    return (
        <AppLayout>
            <Head title={`Manage ${event.title} — ${props.site?.name ?? 'TicketRS'}`} />

            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <Link
                    href="/dashboard"
                    className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                >
                    <ArrowLeft className="h-4 w-4" />
                    <span>Organizer Dashboard</span>
                </Link>

                <div className="flex flex-wrap items-center gap-2">
                    {canManageEvent && (
                        <ButtonLink href={`/dashboard/events/${event.slug}/edit`} variant="secondary" size="sm">
                            <Pencil className="h-3.5 w-3.5" />
                            <span>Edit Event</span>
                        </ButtonLink>
                    )}
                    <ButtonAnchor href={links.csvExportUrl} variant="secondary" size="sm">
                        <Download className="h-3.5 w-3.5" />
                        <span>Export CSV</span>
                    </ButtonAnchor>
                    <ButtonLink href={`/events/${event.slug}`} variant="secondary" size="sm">
                        <ExternalLink className="h-3.5 w-3.5" />
                        <span>Public Page</span>
                    </ButtonLink>
                    <ButtonLink href={`/events/${event.slug}/scanner`} variant="primary" size="sm">
                        <QrCode className="h-3.5 w-3.5" />
                        <span>Open Door Scanner</span>
                    </ButtonLink>
                </div>
            </div>

            <Card padding="md" className="rounded-3xl">
                <div className="flex flex-wrap items-start justify-between gap-4">
                    <div>
                        <div className="flex flex-wrap items-center gap-2">
                            {!event.published && <Badge tone="warning">Draft</Badge>}
                            <Badge tone={event.is_free ? 'info' : 'brand'}>
                                {event.is_free ? 'Free RSVP Event' : `Paid · ${event.payment_provider}`}
                            </Badge>
                            {reminderSummary && (
                                <Badge tone={reminderSummary.enabled ? 'neutral' : 'warning'} mono>
                                    {reminderSummary.enabled
                                        ? `24h Reminders On (${reminderSummary.sentCount}/${reminderSummary.sentCount + reminderSummary.pendingCount} sent)`
                                        : '24h Reminders Off'}
                                </Badge>
                            )}
                        </div>
                        <h1 className="mt-2 text-2xl font-semibold tracking-tight text-ink">{event.title}</h1>
                        <p className="mt-1 text-xs text-ink-muted">
                            {formatEventSchedule(event.starts_at, event.ends_at, event.timezone, locale)} (
                            {event.timezone}) · {event.venue}, {event.city}
                        </p>
                    </div>

                    <div className="flex gap-5 font-mono tabular-nums">
                        <div className="text-right">
                            <div className="text-[11px] uppercase tracking-wider text-ink-subtle">Revenue</div>
                            <div className="text-lg font-semibold text-brand-text">
                                {formatMoney(stats.revenueSen, event.currency, locale)}
                            </div>
                        </div>
                        <div className="text-right">
                            <div className="text-[11px] uppercase tracking-wider text-ink-subtle">Checked In</div>
                            <div className="text-lg font-semibold text-ink">
                                {stats.ticketsCheckedIn}/{stats.ticketsIssued}
                            </div>
                        </div>
                    </div>
                </div>

                <div className="mt-6 grid gap-3 border-t border-line pt-5 md:grid-cols-2">
                    <Banner tone="brand" className="p-4">
                        <div className="flex items-center justify-between gap-2">
                            <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-brand-soft">
                                <Share2 className="h-3.5 w-3.5" />
                                Volunteer Mobile Scanner Link (24h Signed)
                            </span>
                            <CopyButton
                                value={links.signedScannerUrl}
                                label="Copy for Crew"
                                copiedLabel="Copied!"
                                ariaLabel="Copy signed volunteer door scanner link"
                                variant="primary"
                                size="xs"
                            />
                        </div>
                        <p className="mt-1.5 text-xs text-ink-muted">
                            Share this link with door volunteers on WhatsApp — they can scan QRs on their phone without
                            needing your organizer login.
                        </p>
                    </Banner>

                    {links.webhookUrl ? (
                        <Card variant="inset" padding="sm">
                            <div className="flex items-center justify-between gap-2">
                                <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-ink-secondary">
                                    <Webhook className="h-3.5 w-3.5 text-ink-muted" />
                                    Payment Gateway Webhook URL
                                </span>
                                <CopyButton
                                    value={links.webhookUrl}
                                    label="Copy URL"
                                    copiedLabel="Copied!"
                                    ariaLabel="Copy payment gateway webhook URL"
                                    variant="secondary"
                                    size="xs"
                                />
                            </div>
                            <p className="mt-1.5 break-all font-mono text-[11px] text-ink-muted">{links.webhookUrl}</p>
                        </Card>
                    ) : (
                        <Card variant="inset" padding="sm">
                            <div className="flex items-center justify-between gap-2">
                                <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-ink-secondary">
                                    <ExternalLink className="h-3.5 w-3.5 text-ink-muted" />
                                    Public Event Share Link
                                </span>
                                <CopyButton
                                    value={links.publicEventUrl}
                                    label="Copy Link"
                                    copiedLabel="Copied!"
                                    ariaLabel="Copy public event share link"
                                    variant="secondary"
                                    size="xs"
                                />
                            </div>
                            <p className="mt-1.5 break-all font-mono text-[11px] text-ink-muted">
                                {links.publicEventUrl}
                            </p>
                        </Card>
                    )}
                </div>
            </Card>

            {refundOrders.length > 0 && (
                <section className="mt-8">
                    <SectionLabel className="mb-3 text-danger-soft">
                        Action Required — Refunds Needed ({refundOrders.length})
                    </SectionLabel>
                    <div className="space-y-2.5">
                        {refundOrders.map((order) => (
                            <Banner
                                key={order.id}
                                tone="danger"
                                className="flex flex-wrap items-center justify-between gap-4 p-4"
                            >
                                <div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <AlertTriangle className="h-4 w-4 text-danger" />
                                        <span className="font-mono text-xs font-semibold text-danger-soft">
                                            {order.reference}
                                        </span>
                                        <span className="text-sm font-semibold text-ink">{order.buyer_name}</span>
                                        <span className="text-xs text-ink-muted">({order.buyer_email})</span>
                                    </div>
                                    <div className="mt-1 text-xs text-danger-text/90">
                                        Payment arrived after hold expired or order was voided (
                                        <strong className="font-mono text-ink tabular-nums">
                                            {formatMoney(order.total_sen, event.currency, locale)}
                                        </strong>
                                        {order.needs_refund_ref ? (
                                            <>
                                                {' '}
                                                · Ref: <span className="font-mono">{order.needs_refund_ref}</span>
                                            </>
                                        ) : null}
                                        ). Issue a refund in your payment gateway, then mark resolved.
                                    </div>
                                </div>
                                <Button
                                    variant="secondary"
                                    size="sm"
                                    onClick={() => markRefundResolved(order.reference)}
                                >
                                    <CheckCircle2 className="h-4 w-4" />
                                    <span>Mark Refunded</span>
                                </Button>
                            </Banner>
                        ))}
                    </div>
                </section>
            )}

            {pendingOrders.length > 0 && (
                <section className="mt-8">
                    <SectionLabel className="mb-3 text-warning-soft">
                        Pending Orders — Manual DuitNow / Bank Approval ({pendingOrders.length})
                    </SectionLabel>
                    <div className="space-y-2.5">
                        {pendingOrders.map((order) => (
                            <Banner
                                key={order.id}
                                tone="warning"
                                className="flex flex-wrap items-center justify-between gap-4 p-4"
                            >
                                <div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="font-mono text-xs font-semibold text-warning-soft">
                                            {order.reference}
                                        </span>
                                        <span className="text-sm font-semibold text-ink">{order.buyer_name}</span>
                                        <span className="text-xs text-ink-muted">({order.buyer_email})</span>
                                    </div>
                                    <div className="mt-0.5 text-xs text-ink-muted">
                                        {order.tier_name} × {order.quantity} ·{' '}
                                        <strong className="font-mono text-ink tabular-nums">
                                            {formatMoney(order.total_sen, event.currency, locale)}
                                        </strong>
                                    </div>
                                    {(order.receipt_note || order.receipt_image_url) && (
                                        <div className="mt-2 flex flex-wrap items-center gap-2.5 text-xs">
                                            {order.receipt_note && (
                                                <span className="inline-flex items-center gap-1 rounded-lg border border-warning/20 bg-surface-inset px-2 py-1 font-mono text-[11px] text-ink">
                                                    <ReceiptText className="h-3.5 w-3.5 text-warning" />
                                                    {order.receipt_note}
                                                </span>
                                            )}
                                            {order.receipt_image_url && (
                                                <a
                                                    href={order.receipt_image_url}
                                                    target="_blank"
                                                    rel="noreferrer"
                                                    className="inline-flex items-center gap-1 rounded-lg border border-line-strong bg-surface-inset px-2 py-1 text-[11px] font-medium text-brand-text hover:text-brand-soft"
                                                >
                                                    <ExternalLink className="h-3 w-3" />
                                                    <span>View Receipt</span>
                                                </a>
                                            )}
                                        </div>
                                    )}
                                    {order.answers.length > 0 && (
                                        <div className="mt-2 flex flex-wrap gap-1.5">
                                            {order.answers.map((answer) => (
                                                <span
                                                    key={answer.id}
                                                    className="rounded-lg border border-line bg-surface-inset px-2 py-0.5 text-[11px] text-ink-secondary"
                                                >
                                                    <span className="text-ink-subtle">{answer.question_label}:</span>{' '}
                                                    {answer.answer_value}
                                                </span>
                                            ))}
                                        </div>
                                    )}
                                </div>

                                <Button variant="primary" size="sm" onClick={() => approveOrder(order.reference)}>
                                    <CheckCircle2 className="h-4 w-4" />
                                    <span>Approve Payment &amp; Issue QR</span>
                                </Button>
                            </Banner>
                        ))}
                    </div>
                </section>
            )}

            <div
                role="tablist"
                aria-label="Event management sections"
                className={cn(
                    'mt-8 grid grid-cols-2 gap-1.5 rounded-2xl border border-line bg-surface p-1.5',
                    canManageEvent && 'sm:grid-cols-4',
                )}
            >
                {(
                    [
                        {
                            id: 'operations',
                            label: 'Operations',
                            icon: QrCode,
                            badgeCount: ordersPagination.total,
                            badgeTone: 'neutral' as const,
                            showZero: true,
                        },
                        {
                            id: 'checkout',
                            label: 'Checkout & Perks',
                            icon: Layers,
                            badgeCount: promoCodes.length + addons.length + questions.length,
                            badgeTone: 'neutral' as const,
                            showZero: true,
                        },
                        {
                            id: 'audience',
                            label: 'Audience & Series',
                            icon: Users,
                            badgeCount: waitlistCount,
                            badgeTone: unnotifiedWaitlistCount > 0 ? ('warning' as const) : ('neutral' as const),
                            showZero: false,
                        },
                        {
                            id: 'analytics',
                            label: 'Analytics & Webhooks',
                            icon: BarChart3,
                            badgeCount: webhookEndpoints.length,
                            badgeTone: 'neutral' as const,
                            showZero: false,
                        },
                    ] as const
                )
                    .filter((item) => visibleTabs.includes(item.id))
                    .map((item) => {
                        const Icon = item.icon;
                        const selected = activeTab === item.id;
                        return (
                            <button
                                key={item.id}
                                ref={(node) => {
                                    tabRefs.current[item.id] = node;
                                }}
                                id={`event-tab-${item.id}`}
                                type="button"
                                role="tab"
                                aria-selected={selected}
                                aria-controls={`event-panel-${item.id}`}
                                tabIndex={selected ? 0 : -1}
                                onClick={() => selectTab(item.id)}
                                onKeyDown={(e) => handleTabKeyDown(e, item.id)}
                                className={cn(
                                    'flex min-h-10 cursor-pointer items-center justify-center gap-2 rounded-xl px-3 py-2 text-xs font-semibold transition-colors',
                                    'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60',
                                    selected
                                        ? 'bg-surface-elevated text-ink ring-1 ring-line-strong'
                                        : 'text-ink-muted hover:text-ink',
                                )}
                            >
                                <Icon aria-hidden="true" className="h-3.5 w-3.5 shrink-0" />
                                <span className="truncate">{item.label}</span>
                                {(item.showZero || item.badgeCount > 0) && (
                                    <Badge tone={item.badgeTone} mono>
                                        {item.badgeCount}
                                    </Badge>
                                )}
                            </button>
                        );
                    })}
            </div>

            {activeTab === 'operations' && (
                <div
                    role="tabpanel"
                    id="event-panel-operations"
                    aria-labelledby="event-tab-operations"
                    className="mt-6 space-y-6"
                >
                    <div className="grid gap-6 lg:grid-cols-3">
                        <div className="space-y-6">
                            <Card padding="md" className="p-5">
                                <div className="flex flex-wrap items-center justify-between gap-2">
                                    <SectionLabel>Ticket Tiers</SectionLabel>
                                    {capacitySummary?.maxCapacity != null && (
                                        <Badge tone={capacitySummary.sharedRemaining === 0 ? 'danger' : 'brand'} mono>
                                            Cap {capacitySummary.totalAllocated} / {capacitySummary.maxCapacity}
                                        </Badge>
                                    )}
                                </div>
                                <div className="mt-3 space-y-2.5">
                                    {tiers.map((tier) => {
                                        const inviteUrl = tier.access_code
                                            ? `${links.publicEventUrl}?code=${encodeURIComponent(tier.access_code)}`
                                            : null;

                                        return (
                                            <Card
                                                key={tier.id}
                                                variant="inset"
                                                padding="none"
                                                className="space-y-2 p-3"
                                            >
                                                <div className="flex items-start justify-between gap-3">
                                                    <div className="min-w-0">
                                                        <div className="flex flex-wrap items-center gap-1.5">
                                                            <span className="text-sm font-medium text-ink">
                                                                {tier.name}
                                                            </span>
                                                            {tier.is_hidden && (
                                                                <Badge tone="warning">
                                                                    <Lock className="mr-1 h-2.5 w-2.5" />
                                                                    Hidden
                                                                </Badge>
                                                            )}
                                                            {tier.sales_status === 'scheduled' && (
                                                                <Badge tone="info">Scheduled</Badge>
                                                            )}
                                                            {tier.sales_status === 'ended' && (
                                                                <Badge tone="neutral">Sales Ended</Badge>
                                                            )}
                                                            {tier.sales_status === 'sold_out' && (
                                                                <Badge tone="danger">Sold Out</Badge>
                                                            )}
                                                        </div>
                                                        <div className="mt-0.5 font-mono text-xs text-ink-subtle tabular-nums">
                                                            {tier.capacity - tier.remaining} / {tier.capacity} claimed
                                                        </div>
                                                    </div>
                                                    <div className="font-mono text-sm font-semibold text-brand-text tabular-nums">
                                                        {formatMoney(tier.price_sen, event.currency, locale)}
                                                    </div>
                                                </div>

                                                {(tier.sales_start_at || tier.sales_end_at) && (
                                                    <div className="flex items-center gap-1.5 text-[11px] text-ink-muted">
                                                        <CalendarClock className="h-3 w-3 shrink-0 text-ink-subtle" />
                                                        <span>
                                                            {tier.sales_start_at
                                                                ? `Opens ${formatEventDate(tier.sales_start_at, locale, event.timezone)}`
                                                                : 'Open now'}
                                                            {tier.sales_end_at
                                                                ? ` · Ends ${formatEventDate(tier.sales_end_at, locale, event.timezone)}`
                                                                : ''}
                                                        </span>
                                                    </div>
                                                )}

                                                {tier.is_hidden && tier.access_code && inviteUrl && (
                                                    <div className="flex flex-wrap items-center justify-between gap-2 border-t border-line/70 pt-2">
                                                        <span className="font-mono text-[11px] text-warning-soft">
                                                            Code: {tier.access_code}
                                                        </span>
                                                        <CopyButton
                                                            value={inviteUrl}
                                                            label="Copy Invite Link"
                                                            copiedLabel="Copied!"
                                                            ariaLabel={`Copy invite link for ${tier.name}`}
                                                            variant="secondary"
                                                            size="xs"
                                                        />
                                                    </div>
                                                )}
                                            </Card>
                                        );
                                    })}
                                </div>
                            </Card>

                            <CompTicketForm
                                event={event}
                                tiers={tiers}
                                sharedRemaining={capacitySummary?.sharedRemaining ?? null}
                            />
                        </div>

                        <div className="space-y-6 lg:col-span-2">
                            <Card padding="md" className="p-5">
                                <div className="flex flex-wrap items-center justify-between gap-3">
                                    <SectionLabel>Orders ({ordersPagination.total})</SectionLabel>
                                    <search>
                                        <form onSubmit={handleOrdersSearch} className="flex items-center gap-2">
                                            <label htmlFor="orders-search" className="sr-only">
                                                Search orders
                                            </label>
                                            <div className="relative">
                                                <Search
                                                    aria-hidden="true"
                                                    className="pointer-events-none absolute top-2 left-2.5 h-3.5 w-3.5 text-ink-subtle"
                                                />
                                                <Input
                                                    id="orders-search"
                                                    name="orders_q"
                                                    controlSize="sm"
                                                    type="search"
                                                    enterKeyHint="search"
                                                    spellCheck={false}
                                                    value={ordersSearch}
                                                    onChange={(e) => setOrdersSearch(e.target.value)}
                                                    placeholder="Search orders..."
                                                    className="w-44 pl-8 text-xs sm:w-56"
                                                />
                                            </div>
                                            <Button type="submit" variant="subtle" size="xs">
                                                Find
                                            </Button>
                                        </form>
                                    </search>
                                </div>

                                {orders.length === 0 ? (
                                    <p className="py-10 text-center text-xs text-ink-subtle">No orders yet.</p>
                                ) : (
                                    <div className="mt-3 divide-y divide-line/80">
                                        {orders.map((order) => (
                                            <div key={order.id} className="space-y-2.5 py-3 text-sm">
                                                <div className="flex flex-wrap items-center justify-between gap-2">
                                                    <div className="min-w-0">
                                                        <div className="flex flex-wrap items-center gap-2">
                                                            <span className="font-mono text-xs font-semibold text-brand-text">
                                                                {order.reference}
                                                            </span>
                                                            <span className="font-medium text-ink">
                                                                {order.buyer_name}
                                                            </span>
                                                            {order.is_comp && <Badge tone="info">Comp</Badge>}
                                                            {order.promo_code && order.discount_sen > 0 && (
                                                                <Badge tone="brand" mono>
                                                                    {order.promo_code} −
                                                                    {formatMoney(
                                                                        order.discount_sen,
                                                                        event.currency,
                                                                        locale,
                                                                    )}
                                                                </Badge>
                                                            )}
                                                        </div>
                                                        <div className="mt-0.5 font-mono text-xs text-ink-subtle tabular-nums">
                                                            {order.tier_name} × {order.quantity} ·{' '}
                                                            {formatMoney(order.total_sen, event.currency, locale)} ·{' '}
                                                            {order.buyer_email}
                                                        </div>
                                                        {order.receipt_note && (
                                                            <div className="mt-1 font-mono text-[11px] text-ink-muted">
                                                                Receipt note: {order.receipt_note}
                                                            </div>
                                                        )}
                                                        {order.void_reason && (
                                                            <div className="mt-1 text-xs text-danger-text">
                                                                Void reason: {order.void_reason}
                                                            </div>
                                                        )}
                                                        {order.answers.length > 0 && (
                                                            <div className="mt-1.5 flex flex-wrap gap-1.5">
                                                                {order.answers.map((answer) => (
                                                                    <span
                                                                        key={answer.id}
                                                                        className="rounded-lg border border-line bg-surface-inset px-2 py-0.5 text-[11px] text-ink-secondary"
                                                                    >
                                                                        <span className="text-ink-subtle">
                                                                            {answer.question_label}:
                                                                        </span>{' '}
                                                                        {answer.answer_value}
                                                                    </span>
                                                                ))}
                                                            </div>
                                                        )}
                                                        {order.addons && order.addons.length > 0 && (
                                                            <div className="mt-1.5 flex flex-wrap gap-1.5">
                                                                {order.addons.map((addon) => (
                                                                    <span
                                                                        key={addon.id}
                                                                        className="rounded-lg border border-brand/25 bg-brand/10 px-2 py-0.5 font-mono text-[11px] text-brand-text tabular-nums"
                                                                    >
                                                                        {addon.addon_name} × {addon.quantity}
                                                                    </span>
                                                                ))}
                                                            </div>
                                                        )}
                                                    </div>

                                                    <div className="flex flex-wrap items-center gap-2">
                                                        {order.receipt_image_url && (
                                                            <a
                                                                href={order.receipt_image_url}
                                                                target="_blank"
                                                                rel="noreferrer"
                                                                className="inline-flex items-center gap-1 rounded-lg border border-line-strong bg-surface-inset px-2 py-1 text-[11px] font-medium text-ink-secondary hover:text-ink"
                                                            >
                                                                <ExternalLink className="h-3 w-3" />
                                                                <span>Receipt</span>
                                                            </a>
                                                        )}
                                                        {order.status === 'paid' && order.invoice_url && (
                                                            <a
                                                                href={order.invoice_url}
                                                                target="_blank"
                                                                rel="noreferrer"
                                                                className="inline-flex items-center gap-1 rounded-lg border border-line-strong bg-surface-inset px-2 py-1 text-[11px] font-medium text-ink-secondary hover:text-ink"
                                                            >
                                                                <ExternalLink className="h-3 w-3" />
                                                                <span>Invoice PDF</span>
                                                            </a>
                                                        )}
                                                        <OrderStatusBadge status={order.status} />
                                                        {order.status === 'paid' && voidingRef !== order.reference && (
                                                            <Button
                                                                variant="danger-ghost"
                                                                size="xs"
                                                                onClick={() => {
                                                                    setVoidingRef(order.reference);
                                                                    setVoidReason('');
                                                                }}
                                                            >
                                                                <Ban className="h-3 w-3" />
                                                                <span>Void</span>
                                                            </Button>
                                                        )}
                                                    </div>
                                                </div>

                                                {voidingRef === order.reference && (
                                                    <div className="space-y-2 rounded-xl border border-danger/30 bg-danger/5 p-3">
                                                        {(order.payment_provider === 'stripe' ||
                                                            order.payment_provider === 'toyyibpay' ||
                                                            order.payment_provider === 'billplz' ||
                                                            order.payment_provider === 'hitpay') && (
                                                            <p className="text-xs text-warning-soft">
                                                                Voiding revokes QR passes and restores seats locally.
                                                                Issue the monetary refund separately in your{' '}
                                                                {order.payment_provider === 'stripe'
                                                                    ? 'Stripe'
                                                                    : order.payment_provider === 'toyyibpay'
                                                                      ? 'ToyyibPay'
                                                                      : order.payment_provider === 'billplz'
                                                                        ? 'Billplz'
                                                                        : 'HitPay'}{' '}
                                                                Dashboard.
                                                            </p>
                                                        )}
                                                        <div className="flex flex-wrap items-center gap-2">
                                                            <Input
                                                                controlSize="sm"
                                                                type="text"
                                                                maxLength={255}
                                                                value={voidReason}
                                                                onChange={(e) => setVoidReason(e.target.value)}
                                                                placeholder="Optional reason (e.g. Refund requested)"
                                                                className="min-w-52 flex-1 text-xs"
                                                            />
                                                            <Button
                                                                variant="danger"
                                                                size="xs"
                                                                disabled={voidSubmitting}
                                                                onClick={() => submitVoidOrder(order.reference)}
                                                            >
                                                                {voidSubmitting ? 'Voiding...' : 'Confirm Void'}
                                                            </Button>
                                                            <Button
                                                                variant="ghost"
                                                                size="xs"
                                                                disabled={voidSubmitting}
                                                                onClick={() => {
                                                                    setVoidingRef(null);
                                                                    setVoidReason('');
                                                                }}
                                                            >
                                                                Cancel
                                                            </Button>
                                                        </div>
                                                    </div>
                                                )}
                                            </div>
                                        ))}
                                    </div>
                                )}

                                {ordersPagination.last_page > 1 && (
                                    <PaginationControls meta={ordersPagination} label="orders" />
                                )}
                            </Card>

                            <Card padding="md" className="p-5">
                                <div className="flex flex-wrap items-center justify-between gap-3">
                                    <SectionLabel>Issued Attendees ({attendeesPagination.total})</SectionLabel>
                                    <search>
                                        <form onSubmit={handleAttendeesSearch} className="flex items-center gap-2">
                                            <label htmlFor="attendees-search" className="sr-only">
                                                Search attendees
                                            </label>
                                            <div className="relative">
                                                <Search
                                                    aria-hidden="true"
                                                    className="pointer-events-none absolute top-2 left-2.5 h-3.5 w-3.5 text-ink-subtle"
                                                />
                                                <Input
                                                    id="attendees-search"
                                                    name="attendees_q"
                                                    controlSize="sm"
                                                    type="search"
                                                    enterKeyHint="search"
                                                    spellCheck={false}
                                                    value={attendeesSearch}
                                                    onChange={(e) => setAttendeesSearch(e.target.value)}
                                                    placeholder="Search attendees..."
                                                    className="w-44 pl-8 text-xs sm:w-56"
                                                />
                                            </div>
                                            <Button type="submit" variant="subtle" size="xs">
                                                Find
                                            </Button>
                                        </form>
                                    </search>
                                </div>

                                {attendees.length === 0 ? (
                                    <p className="py-10 text-center text-xs text-ink-subtle">No tickets issued yet.</p>
                                ) : (
                                    <div className="mt-3 divide-y divide-line/80">
                                        {attendees.map((attendee) => (
                                            <div
                                                key={attendee.id}
                                                className="flex flex-wrap items-center justify-between gap-2 py-2.5 text-sm"
                                            >
                                                <div className="min-w-0 flex-1">
                                                    <div className="font-medium text-ink">{attendee.attendee_name}</div>
                                                    <div className="font-mono text-xs text-ink-subtle">
                                                        {attendee.code} · {attendee.tier_name} ·{' '}
                                                        {attendee.attendee_email}
                                                    </div>
                                                    {attendee.answers.length > 0 && (
                                                        <div className="mt-1.5 flex flex-wrap gap-1.5">
                                                            {attendee.answers.map((answer) => (
                                                                <span
                                                                    key={answer.id}
                                                                    className="rounded-lg border border-line bg-surface-inset px-2 py-0.5 text-[11px] text-ink-secondary"
                                                                >
                                                                    <span className="text-ink-subtle">
                                                                        {answer.question_label}:
                                                                    </span>{' '}
                                                                    {answer.answer_value}
                                                                </span>
                                                            ))}
                                                        </div>
                                                    )}
                                                    {sessions.length > 0 &&
                                                        attendee.session_check_ins &&
                                                        Object.keys(attendee.session_check_ins).length > 0 && (
                                                            <div className="mt-1.5 flex flex-wrap gap-1.5">
                                                                {sessions
                                                                    .filter(
                                                                        (s) =>
                                                                            attendee.session_check_ins?.[
                                                                                String(s.id)
                                                                            ] !== undefined,
                                                                    )
                                                                    .map((session) => (
                                                                        <span
                                                                            key={session.id}
                                                                            className="inline-flex items-center gap-1 rounded-lg border border-success/30 bg-success/15 px-2 py-0.5 text-[11px] text-success-soft"
                                                                        >
                                                                            <CheckCircle2 className="h-3 w-3 shrink-0" />
                                                                            <span>{session.name}</span>
                                                                            {!attendee.is_voided && (
                                                                                <button
                                                                                    type="button"
                                                                                    aria-label={`Undo ${session.name} check-in for ${attendee.attendee_name}`}
                                                                                    onClick={() => {
                                                                                        setUndoReason('');
                                                                                        setUndoTarget({
                                                                                            attendee,
                                                                                            sessionId: session.id,
                                                                                            sessionName: session.name,
                                                                                        });
                                                                                    }}
                                                                                    className="ml-0.5 cursor-pointer rounded p-0.5 hover:bg-surface-elevated"
                                                                                >
                                                                                    <RotateCcw className="h-2.5 w-2.5" />
                                                                                </button>
                                                                            )}
                                                                        </span>
                                                                    ))}
                                                            </div>
                                                        )}
                                                </div>
                                                {attendee.is_voided ? (
                                                    <Badge tone="danger">Voided</Badge>
                                                ) : attendee.checked_in_at ? (
                                                    <div className="flex shrink-0 items-center gap-2">
                                                        <Badge tone="success">Checked In</Badge>
                                                        <Button
                                                            type="button"
                                                            variant="ghost"
                                                            size="xs"
                                                            onClick={() => {
                                                                setUndoReason('');
                                                                setUndoTarget({
                                                                    attendee,
                                                                    sessionId: null,
                                                                    sessionName: null,
                                                                });
                                                            }}
                                                        >
                                                            <RotateCcw className="h-3 w-3" />
                                                            <span>Undo</span>
                                                        </Button>
                                                    </div>
                                                ) : (
                                                    <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                                                        <Badge tone="neutral" className="text-ink-muted">
                                                            Not Yet Scanned
                                                        </Badge>
                                                        {attendee.transfer_count > 0 && (
                                                            <Badge tone="info" mono>
                                                                {attendee.transfer_count}× moved
                                                            </Badge>
                                                        )}
                                                        {canManageEvent && (
                                                            <>
                                                                <Button
                                                                    type="button"
                                                                    variant="ghost"
                                                                    size="xs"
                                                                    onClick={() => openEditAttendee(attendee)}
                                                                >
                                                                    <Pencil className="h-3 w-3" />
                                                                    <span>Edit</span>
                                                                </Button>
                                                                <Button
                                                                    type="button"
                                                                    variant="ghost"
                                                                    size="xs"
                                                                    onClick={() => openTransferAttendee(attendee)}
                                                                >
                                                                    <ArrowRightLeft className="h-3 w-3" />
                                                                    <span>Transfer</span>
                                                                </Button>
                                                            </>
                                                        )}
                                                    </div>
                                                )}
                                            </div>
                                        ))}
                                    </div>
                                )}

                                {attendeesPagination.last_page > 1 && (
                                    <PaginationControls meta={attendeesPagination} label="attendees" />
                                )}
                            </Card>

                            {recentTicketTransfers.length > 0 && (
                                <Card padding="md" className="p-5">
                                    <SectionLabel>Ticket Transfer Audit ({recentTicketTransfers.length})</SectionLabel>
                                    <div className="mt-3 divide-y divide-line/80">
                                        {recentTicketTransfers.map((transfer) => (
                                            <div
                                                key={transfer.id}
                                                className="flex flex-wrap items-start justify-between gap-2 py-2.5 text-xs"
                                            >
                                                <div className="min-w-0 flex-1">
                                                    <div className="flex flex-wrap items-center gap-2">
                                                        <span className="font-mono text-ink-subtle line-through">
                                                            {transfer.previous_code}
                                                        </span>
                                                        <span className="text-ink-subtle">→</span>
                                                        <span className="font-mono font-semibold text-brand-text">
                                                            {transfer.new_code}
                                                        </span>
                                                        <span className="text-ink-muted">
                                                            by {transfer.actor_label}
                                                        </span>
                                                    </div>
                                                    <div className="mt-1 text-ink-secondary">
                                                        {transfer.from_name}{' '}
                                                        <span className="font-mono text-[11px] text-ink-subtle">
                                                            ({transfer.from_email})
                                                        </span>{' '}
                                                        → {transfer.to_name}{' '}
                                                        <span className="font-mono text-[11px] text-ink-subtle">
                                                            ({transfer.to_email})
                                                        </span>
                                                    </div>
                                                </div>
                                                <span className="shrink-0 font-mono text-[11px] text-ink-subtle tabular-nums">
                                                    {formatEventDate(transfer.transferred_at, locale, event.timezone)}
                                                </span>
                                            </div>
                                        ))}
                                    </div>
                                </Card>
                            )}

                            {recentUndoAudits.length > 0 && (
                                <Card padding="md" className="p-5">
                                    <SectionLabel>Check-In Reversal Audit ({recentUndoAudits.length})</SectionLabel>
                                    <div className="mt-3 divide-y divide-line/80">
                                        {recentUndoAudits.map((audit) => (
                                            <div
                                                key={audit.id}
                                                className="flex flex-wrap items-start justify-between gap-2 py-2.5 text-xs"
                                            >
                                                <div className="min-w-0 flex-1">
                                                    <div className="flex flex-wrap items-center gap-2">
                                                        <span className="font-mono font-semibold text-warning-soft">
                                                            {audit.ticket_code}
                                                        </span>
                                                        <span className="font-medium text-ink">
                                                            {audit.attendee_name}
                                                        </span>
                                                        {audit.session_name && (
                                                            <Badge tone="info" size="sm">
                                                                {audit.session_name}
                                                            </Badge>
                                                        )}
                                                        <span className="text-ink-muted">
                                                            undone by {audit.actor_label}
                                                        </span>
                                                    </div>
                                                    {audit.reason && (
                                                        <div className="mt-1 text-ink-secondary">
                                                            Reason: {audit.reason}
                                                        </div>
                                                    )}
                                                </div>
                                                <span className="shrink-0 font-mono text-[11px] text-ink-subtle tabular-nums">
                                                    {formatEventDate(audit.occurred_at, locale, event.timezone)}
                                                </span>
                                            </div>
                                        ))}
                                    </div>
                                </Card>
                            )}
                        </div>
                    </div>

                    {canManageEvent && (
                        <EventSessionsPanel event={event} tiers={tiers} sessions={sessions} locale={locale} />
                    )}
                    <BulkBatchesPanel event={event} tiers={tiers} batches={bulkBatches} locale={locale} />
                    {canManageTeam && <EventTeamPanel eventSlug={event.slug} members={members} />}
                </div>
            )}

            {canManageEvent && activeTab === 'checkout' && (
                <div role="tabpanel" id="event-panel-checkout" aria-labelledby="event-tab-checkout" className="mt-6">
                    <PromoCodesPanel event={event} tiers={tiers} promoCodes={promoCodes} locale={locale} />

                    <div className="mt-6">
                        <EventAddonsPanel event={event} addons={addons} locale={locale} />
                    </div>

                    <div className="mt-6">
                        <RegistrationQuestionsEditor eventSlug={event.slug} questions={questions} />
                    </div>

                    <div className="mt-6">
                        {(() => {
                            const fallbackEmbedUrl = `${typeof window !== 'undefined' ? window.location.origin : ''}/embed/events/${event.slug}`;
                            const embedUrl = links.embedUrl ?? fallbackEmbedUrl;
                            const safeTitle = event.title
                                .replace(/&/g, '&amp;')
                                .replace(/"/g, '&quot;')
                                .replace(/</g, '&lt;')
                                .replace(/>/g, '&gt;');
                            const embedSnippet = `<iframe src="${embedUrl}" title="${safeTitle}" width="100%" height="560" style="border:0;border-radius:16px" loading="lazy"></iframe>`;

                            return (
                                <Card padding="md" className="p-5">
                                    <div className="flex flex-wrap items-start justify-between gap-3">
                                        <div className="space-y-1">
                                            <SectionLabel>Embed Ticket Widget</SectionLabel>
                                            <p className="text-xs text-ink-muted">
                                                Paste this snippet on your club website or blog to show live ticket
                                                tiers and link directly to checkout.
                                            </p>
                                            {!event.published && (
                                                <p className="text-xs text-warning-soft">
                                                    This event is currently a draft — the widget returns 404 until
                                                    published.
                                                </p>
                                            )}
                                        </div>
                                        <div className="flex flex-wrap items-center gap-2">
                                            <CopyButton
                                                value={embedSnippet}
                                                label="Copy Embed Code"
                                                copiedLabel="Copied!"
                                                ariaLabel={`Copy embed iframe snippet for ${event.title}`}
                                                variant="secondary"
                                                size="sm"
                                            />
                                            <ButtonAnchor
                                                href={embedUrl}
                                                target="_blank"
                                                rel="noopener noreferrer"
                                                variant="subtle"
                                                size="sm"
                                            >
                                                <ExternalLink aria-hidden="true" className="h-3.5 w-3.5" />
                                                <span>Preview</span>
                                            </ButtonAnchor>
                                        </div>
                                    </div>
                                    <pre className="mt-3 overflow-x-auto rounded-xl border border-line bg-surface-inset p-3 font-mono text-[11px] leading-relaxed text-ink-secondary">
                                        <code>{embedSnippet}</code>
                                    </pre>
                                </Card>
                            );
                        })()}
                    </div>
                </div>
            )}

            {canManageEvent && activeTab === 'audience' && (
                <div role="tabpanel" id="event-panel-audience" aria-labelledby="event-tab-audience">
                    <WaitlistAndBroadcastPanel
                        event={event}
                        totalRemaining={totalRemaining}
                        waitlistEntries={waitlistEntries}
                        waitlistCount={waitlistCount}
                        unnotifiedWaitlistCount={unnotifiedWaitlistCount}
                        paidRecipientCount={paidRecipientCount}
                        broadcasts={broadcasts}
                        locale={locale}
                    />

                    <div className="mt-6">
                        <EventSeriesPanel
                            event={event}
                            eventSeries={eventSeries}
                            canPublishEvents={canPublishEvents}
                            locale={locale}
                        />
                    </div>
                </div>
            )}

            {activeTab === 'analytics' && (
                <div
                    role="tabpanel"
                    id="event-panel-analytics"
                    aria-labelledby="event-tab-analytics"
                    className="mt-6 space-y-6"
                >
                    {analytics && (
                        <EventAnalyticsPanel
                            event={event}
                            analytics={analytics}
                            ordersCsvUrl={links.ordersCsvUrl ?? `/dashboard/events/${event.slug}/orders.csv`}
                            checkInsCsvUrl={links.checkInsCsvUrl ?? `/dashboard/events/${event.slug}/check-ins.csv`}
                            locale={locale}
                        />
                    )}

                    {canManageEvent && (
                        <OrganizerWebhooksPanel
                            event={event}
                            endpoints={webhookEndpoints}
                            deliveries={webhookDeliveries}
                            locale={locale}
                        />
                    )}
                </div>
            )}

            <ConfirmDialog
                open={undoTarget !== null}
                onClose={() => {
                    if (!undoSubmitting) {
                        setUndoTarget(null);
                        setUndoReason('');
                    }
                }}
                onConfirm={submitUndoCheckIn}
                title={undoTarget?.sessionName ? `Undo ${undoTarget.sessionName} check-in?` : 'Undo check-in?'}
                description={
                    undoTarget
                        ? undoTarget.sessionName
                            ? `This resets ${undoTarget.sessionName} check-in for ${undoTarget.attendee.attendee_name} (${undoTarget.attendee.code}). Main entrance check-in is unaffected.`
                            : `This resets check-in for ${undoTarget.attendee.attendee_name} (${undoTarget.attendee.code}) so the pass can be scanned again. The reversal is recorded in the audit log.`
                        : ''
                }
                confirmLabel="Undo Check-In"
                processing={undoSubmitting}
            >
                <Field label="Reason (optional)" hint="Recorded in the check-in reversal audit log.">
                    <Input
                        name="undo_reason"
                        type="text"
                        maxLength={255}
                        value={undoReason}
                        onChange={(e) => setUndoReason(e.target.value)}
                        placeholder="e.g. Scanned wrong ticket in line"
                    />
                </Field>
            </ConfirmDialog>

            <ConfirmDialog
                open={editTicketTarget !== null}
                onClose={() => {
                    if (!editTicketForm.processing) {
                        setEditTicketTarget(null);
                    }
                }}
                onConfirm={submitEditAttendee}
                title="Edit attendee details"
                description={
                    editTicketTarget
                        ? `Update attendee name or email on pass ${editTicketTarget.code}. The QR code remains unchanged.`
                        : ''
                }
                confirmLabel="Save Changes"
                confirmVariant="primary"
                processing={editTicketForm.processing}
            >
                <div className="space-y-3">
                    <Field label="Attendee Name" error={editTicketForm.errors.attendee_name}>
                        <Input
                            name="attendee_name"
                            type="text"
                            maxLength={120}
                            value={editTicketForm.data.attendee_name}
                            invalid={Boolean(editTicketForm.errors.attendee_name)}
                            onChange={(e) => editTicketForm.setData('attendee_name', e.target.value)}
                        />
                    </Field>
                    <Field label="Attendee Email" error={editTicketForm.errors.attendee_email}>
                        <Input
                            name="attendee_email"
                            type="email"
                            maxLength={160}
                            value={editTicketForm.data.attendee_email}
                            invalid={Boolean(editTicketForm.errors.attendee_email)}
                            onChange={(e) => editTicketForm.setData('attendee_email', e.target.value)}
                        />
                    </Field>
                </div>
            </ConfirmDialog>

            <ConfirmDialog
                open={transferTicketTarget !== null}
                onClose={() => {
                    if (!transferTicketForm.processing) {
                        setTransferTicketTarget(null);
                    }
                }}
                onConfirm={submitTransferAttendee}
                title="Transfer ticket?"
                description={
                    transferTicketTarget
                        ? `This rotates pass ${transferTicketTarget.code} to a brand-new QR code, invalidates the old screenshot, and emails the new holder.`
                        : ''
                }
                confirmLabel="Transfer & Rotate QR"
                confirmVariant="danger"
                processing={transferTicketForm.processing}
            >
                <div className="space-y-3">
                    <Field label="Recipient Name" error={transferTicketForm.errors.to_name}>
                        <Input
                            name="to_name"
                            type="text"
                            maxLength={120}
                            value={transferTicketForm.data.to_name}
                            invalid={Boolean(transferTicketForm.errors.to_name)}
                            onChange={(e) => transferTicketForm.setData('to_name', e.target.value)}
                            placeholder="Full name"
                        />
                    </Field>
                    <Field
                        label="Recipient Email"
                        hint="Receives the fresh QR pass and calendar invite."
                        error={transferTicketForm.errors.to_email}
                    >
                        <Input
                            name="to_email"
                            type="email"
                            maxLength={160}
                            value={transferTicketForm.data.to_email}
                            invalid={Boolean(transferTicketForm.errors.to_email)}
                            onChange={(e) => transferTicketForm.setData('to_email', e.target.value)}
                            placeholder="attendee@example.com"
                        />
                    </Field>
                </div>
            </ConfirmDialog>
        </AppLayout>
    );
}

function PaginationControls({ meta, label }: { meta: PaginationMeta; label: string }) {
    const start = meta.total === 0 ? 0 : (meta.current_page - 1) * meta.per_page + 1;
    const end = Math.min(meta.total, meta.current_page * meta.per_page);

    return (
        <div className="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-line/80 pt-3 text-xs text-ink-muted">
            <span className="font-mono tabular-nums">
                Showing {start}–{end} of {meta.total} {label} (page {meta.current_page}/{meta.last_page})
            </span>
            <div className="flex items-center gap-2">
                {meta.previous_page_url ? (
                    <ButtonLink href={meta.previous_page_url} preserveScroll variant="subtle" size="xs">
                        <ChevronLeft className="h-3.5 w-3.5" />
                        <span>Previous</span>
                    </ButtonLink>
                ) : (
                    <Button variant="subtle" size="xs" disabled>
                        <ChevronLeft className="h-3.5 w-3.5" />
                        <span>Previous</span>
                    </Button>
                )}
                {meta.next_page_url ? (
                    <ButtonLink href={meta.next_page_url} preserveScroll variant="subtle" size="xs">
                        <span>Next</span>
                        <ChevronRight className="h-3.5 w-3.5" />
                    </ButtonLink>
                ) : (
                    <Button variant="subtle" size="xs" disabled>
                        <span>Next</span>
                        <ChevronRight className="h-3.5 w-3.5" />
                    </Button>
                )}
            </div>
        </div>
    );
}
