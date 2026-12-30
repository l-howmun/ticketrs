import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, KeyRound, RefreshCw, ShieldCheck, ShieldOff } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import {
    Badge,
    Banner,
    Button,
    Card,
    ConfirmDialog,
    CopyButton,
    Field,
    Input,
    SectionLabel,
} from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

interface Props {
    enabled: boolean;
    hasPassword: boolean;
    setup: {
        qrCode: string;
        key: string;
    } | null;
    recoveryCodes: string[] | null;
}

export default function TwoFactor({ enabled, hasPassword, setup, recoveryCodes }: Props) {
    const { props } = usePage<SharedPageProps>();
    const siteName = props.site?.name ?? 'TicketRS';

    const [enabling, setEnabling] = useState(false);
    const [regenerating, setRegenerating] = useState(false);
    const [disabling, setDisabling] = useState(false);
    const [confirmDisableOpen, setConfirmDisableOpen] = useState(false);

    const confirmForm = useForm({
        code: '',
    });

    function handleEnable() {
        router.post(
            '/dashboard/account/two-factor',
            {},
            {
                preserveScroll: true,
                onStart: () => setEnabling(true),
                onFinish: () => setEnabling(false),
            },
        );
    }

    function handleConfirm(e: FormEvent) {
        e.preventDefault();
        confirmForm.post('/dashboard/account/two-factor/confirm', {
            preserveScroll: true,
            onSuccess: () => confirmForm.reset(),
        });
    }

    function handleRegenerate() {
        router.post(
            '/dashboard/account/two-factor/recovery-codes',
            {},
            {
                preserveScroll: true,
                onStart: () => setRegenerating(true),
                onFinish: () => setRegenerating(false),
            },
        );
    }

    function handleDisable() {
        router.delete('/dashboard/account/two-factor', {
            preserveScroll: true,
            onStart: () => setDisabling(true),
            onFinish: () => {
                setDisabling(false);
                setConfirmDisableOpen(false);
            },
        });
    }

    const qrDataUri = setup ? `data:image/svg+xml;charset=utf-8,${encodeURIComponent(setup.qrCode)}` : null;

    return (
        <AppLayout>
            <Head title={`Two-Factor Authentication — ${siteName}`} />

            <div className="mx-auto max-w-2xl">
                <Link
                    href="/dashboard/account"
                    className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                >
                    <ArrowLeft aria-hidden="true" className="h-4 w-4" />
                    <span>Back to Account Settings</span>
                </Link>

                <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
                    <div>
                        <h1 className="text-2xl font-semibold tracking-tight text-ink">Two-Factor Authentication</h1>
                        <p className="mt-1 text-sm text-ink-muted">
                            Require a 6-digit authenticator code whenever you sign in to your organizer account.
                        </p>
                    </div>
                    <Badge tone={enabled ? 'success' : 'neutral'}>
                        {enabled ? (
                            <ShieldCheck aria-hidden="true" className="h-3.5 w-3.5" />
                        ) : (
                            <ShieldOff aria-hidden="true" className="h-3.5 w-3.5" />
                        )}
                        {enabled ? 'Enabled' : 'Disabled'}
                    </Badge>
                </div>

                {!hasPassword && !enabled && (
                    <Banner tone="warning" className="mt-6">
                        Set a password in{' '}
                        <Link href="/dashboard/account" className="font-medium underline">
                            Account Settings
                        </Link>{' '}
                        so you can confirm changes to two-factor authentication.
                    </Banner>
                )}

                <div className="mt-6 space-y-6">
                    {!enabled && !setup && (
                        <Card padding="md">
                            <div className="flex items-center gap-2">
                                <ShieldCheck aria-hidden="true" className="h-4 w-4 text-brand-text" />
                                <SectionLabel>Authenticator App</SectionLabel>
                            </div>
                            <p className="mt-2 text-sm text-ink-muted">
                                Protect attendee data, manual payment approvals, and payout controls with an
                                authenticator app such as 1Password, Apple Passwords, Authy, or Google Authenticator.
                            </p>
                            <div className="mt-5">
                                <Button type="button" onClick={handleEnable} disabled={enabling}>
                                    {enabling ? 'Starting setup...' : 'Enable Two-Factor Authentication'}
                                </Button>
                            </div>
                        </Card>
                    )}

                    {!enabled && setup && qrDataUri && (
                        <Card padding="md">
                            <div className="flex items-center gap-2">
                                <KeyRound aria-hidden="true" className="h-4 w-4 text-brand-text" />
                                <SectionLabel>Finish Authenticator Setup</SectionLabel>
                            </div>
                            <p className="mt-2 text-sm text-ink-muted">
                                Scan this QR code with your authenticator app, or copy the setup key manually, then
                                enter the 6-digit code to activate two-factor authentication.
                            </p>

                            <div className="mt-5 flex flex-col gap-5 sm:flex-row sm:items-start">
                                <div className="inline-flex shrink-0 self-start rounded-xl border border-line bg-white p-3">
                                    <img
                                        src={qrDataUri}
                                        alt="Two-factor authenticator setup QR code"
                                        className="h-44 w-44"
                                    />
                                </div>

                                <div className="min-w-0 flex-1 space-y-4">
                                    <Card variant="inset" padding="sm">
                                        <div className="flex flex-wrap items-center justify-between gap-2">
                                            <span className="text-xs font-medium uppercase tracking-wider text-ink-muted">
                                                Setup Key
                                            </span>
                                            <CopyButton value={setup.key} label="Copy Key" copiedLabel="Copied" />
                                        </div>
                                        <p className="mt-2 break-all font-mono text-sm text-ink tabular-nums">
                                            {setup.key}
                                        </p>
                                    </Card>

                                    <form onSubmit={handleConfirm} className="space-y-3">
                                        <Field
                                            id="two-factor-confirm-code"
                                            label="6-Digit Verification Code"
                                            error={confirmForm.errors.code}
                                        >
                                            <Input
                                                name="code"
                                                type="text"
                                                mono
                                                required
                                                inputMode="numeric"
                                                autoComplete="one-time-code"
                                                autoCapitalize="none"
                                                spellCheck={false}
                                                value={confirmForm.data.code}
                                                invalid={Boolean(confirmForm.errors.code)}
                                                onChange={(e) => confirmForm.setData('code', e.target.value)}
                                                placeholder="123456"
                                            />
                                        </Field>

                                        <div className="flex flex-wrap items-center gap-2">
                                            <Button type="submit" disabled={confirmForm.processing}>
                                                {confirmForm.processing ? 'Confirming...' : 'Confirm & Enable'}
                                            </Button>
                                            <Button
                                                type="button"
                                                variant="subtle"
                                                disabled={disabling}
                                                onClick={handleDisable}
                                            >
                                                Cancel Setup
                                            </Button>
                                        </div>
                                    </form>
                                </div>
                            </div>
                        </Card>
                    )}

                    {enabled && (
                        <>
                            <Banner tone="success">
                                Two-factor authentication is active. You will be asked for a code from your
                                authenticator app or a recovery code when signing in.
                            </Banner>

                            <Card padding="md">
                                <div className="flex flex-wrap items-center justify-between gap-2">
                                    <div className="flex items-center gap-2">
                                        <KeyRound aria-hidden="true" className="h-4 w-4 text-brand-text" />
                                        <SectionLabel>Recovery Codes</SectionLabel>
                                    </div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        {recoveryCodes && recoveryCodes.length > 0 && (
                                            <CopyButton
                                                value={recoveryCodes.join('\n')}
                                                label="Copy All Codes"
                                                copiedLabel="Copied"
                                            />
                                        )}
                                        <Button
                                            type="button"
                                            variant="secondary"
                                            size="xs"
                                            disabled={regenerating}
                                            onClick={handleRegenerate}
                                        >
                                            <RefreshCw aria-hidden="true" className="h-3.5 w-3.5" />
                                            <span>{regenerating ? 'Regenerating...' : 'Regenerate Codes'}</span>
                                        </Button>
                                    </div>
                                </div>

                                <p className="mt-2 text-sm text-ink-muted">
                                    Store these single-use recovery codes in a password manager so you can still access
                                    your account if you lose your authenticator device.
                                </p>

                                {recoveryCodes && recoveryCodes.length > 0 ? (
                                    <div className="mt-4 grid grid-cols-2 gap-2 rounded-xl border border-line bg-surface-inset p-4 font-mono text-sm text-ink tabular-nums">
                                        {recoveryCodes.map((code) => (
                                            <div key={code} className="select-all">
                                                {code}
                                            </div>
                                        ))}
                                    </div>
                                ) : (
                                    <Banner tone="warning" className="mt-4">
                                        You have no recovery codes remaining. Regenerate a new set right away.
                                    </Banner>
                                )}
                            </Card>

                            <Card padding="md">
                                <div className="flex flex-wrap items-center justify-between gap-4">
                                    <div>
                                        <SectionLabel>Disable Two-Factor Authentication</SectionLabel>
                                        <p className="mt-1 text-sm text-ink-muted">
                                            Removes your authenticator secret and recovery codes and signs out other
                                            browser sessions.
                                        </p>
                                    </div>
                                    <Button
                                        type="button"
                                        variant="danger"
                                        size="sm"
                                        disabled={disabling}
                                        onClick={() => setConfirmDisableOpen(true)}
                                    >
                                        Disable 2FA
                                    </Button>
                                </div>
                            </Card>
                        </>
                    )}
                </div>
            </div>

            <ConfirmDialog
                open={confirmDisableOpen}
                onClose={() => setConfirmDisableOpen(false)}
                onConfirm={handleDisable}
                title="Disable two-factor authentication?"
                description="Your account will only require your password to sign in, and all unused recovery codes will be deleted. Other browser sessions will be signed out."
                confirmLabel="Disable 2FA"
                processing={disabling}
            />
        </AppLayout>
    );
}
