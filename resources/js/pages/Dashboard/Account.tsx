import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, KeyRound, ShieldCheck, UserCog } from 'lucide-react';
import type { FormEvent } from 'react';

import { Badge, Button, Card, Field, Input, PasswordInput, SectionLabel } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

interface Props {
    profile: {
        name: string;
        email: string;
        hasPassword: boolean;
        provider: string | null;
        isAdmin: boolean;
    };
}

export default function Account({ profile }: Props) {
    const { props } = usePage<SharedPageProps>();
    const siteName = props.site?.name ?? 'TicketRS';

    const profileForm = useForm({
        name: profile.name,
        email: profile.email,
        current_password: '',
    });

    const emailChanged = profileForm.data.email.trim().toLowerCase() !== profile.email.toLowerCase();

    const passwordForm = useForm({
        current_password: '',
        password: '',
        password_confirmation: '',
    });

    function saveProfile(e: FormEvent) {
        e.preventDefault();
        profileForm.put('/dashboard/account/profile', {
            preserveScroll: true,
            onSuccess: () => profileForm.setData('current_password', ''),
        });
    }

    function savePassword(e: FormEvent) {
        e.preventDefault();
        passwordForm.put('/dashboard/account/password', {
            preserveScroll: true,
            onSuccess: () => passwordForm.reset(),
        });
    }

    return (
        <AppLayout>
            <Head title={`Account Settings — ${siteName}`} />

            <div className="mx-auto max-w-2xl">
                <Link
                    href="/dashboard"
                    className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                >
                    <ArrowLeft aria-hidden="true" className="h-4 w-4" />
                    <span>Back to Organizer Dashboard</span>
                </Link>

                <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
                    <div>
                        <h1 className="text-2xl font-semibold tracking-tight text-ink">Account Settings</h1>
                        <p className="mt-1 text-sm text-ink-muted">Update your organizer profile and password.</p>
                    </div>
                    <div className="flex items-center gap-2">
                        {profile.isAdmin && (
                            <Badge tone="brand">
                                <ShieldCheck aria-hidden="true" className="h-3.5 w-3.5" />
                                Admin
                            </Badge>
                        )}
                        {profile.provider && <Badge tone="info">OAuth: {profile.provider}</Badge>}
                    </div>
                </div>

                <div className="mt-6 space-y-6">
                    <Card padding="md">
                        <div className="flex items-center gap-2">
                            <UserCog aria-hidden="true" className="h-4 w-4 text-brand-text" />
                            <SectionLabel>Profile</SectionLabel>
                        </div>

                        <form onSubmit={saveProfile} className="mt-4 space-y-4">
                            <Field id="account-name" label="Display Name" error={profileForm.errors.name}>
                                <Input
                                    name="name"
                                    type="text"
                                    autoComplete="name"
                                    required
                                    value={profileForm.data.name}
                                    invalid={Boolean(profileForm.errors.name)}
                                    onChange={(e) => profileForm.setData('name', e.target.value)}
                                />
                            </Field>

                            <Field
                                id="account-email"
                                label="Email Address"
                                hint={
                                    profile.hasPassword
                                        ? 'Changing your email unlinks any OAuth login and requires your current password.'
                                        : 'Set a password below before changing your email address.'
                                }
                                error={profileForm.errors.email}
                            >
                                <Input
                                    name="email"
                                    type="email"
                                    inputMode="email"
                                    required
                                    disabled={!profile.hasPassword}
                                    autoComplete="email"
                                    spellCheck={false}
                                    value={profileForm.data.email}
                                    invalid={Boolean(profileForm.errors.email)}
                                    onChange={(e) => profileForm.setData('email', e.target.value)}
                                />
                            </Field>

                            {emailChanged && profile.hasPassword && (
                                <Field
                                    id="account-profile-current-password"
                                    label="Current Password (required to change email)"
                                    error={profileForm.errors.current_password}
                                >
                                    <PasswordInput
                                        name="current_password"
                                        required
                                        autoComplete="current-password"
                                        value={profileForm.data.current_password}
                                        invalid={Boolean(profileForm.errors.current_password)}
                                        onChange={(e) => profileForm.setData('current_password', e.target.value)}
                                    />
                                </Field>
                            )}

                            <div className="flex justify-end">
                                <Button type="submit" disabled={profileForm.processing}>
                                    {profileForm.processing ? 'Saving...' : 'Save Profile'}
                                </Button>
                            </div>
                        </form>
                    </Card>

                    <Card padding="md">
                        <div className="flex items-center gap-2">
                            <KeyRound aria-hidden="true" className="h-4 w-4 text-brand-text" />
                            <SectionLabel>{profile.hasPassword ? 'Change Password' : 'Set Password'}</SectionLabel>
                        </div>
                        {!profile.hasPassword && (
                            <p className="mt-1 text-xs text-ink-muted">
                                You signed up with {profile.provider ?? 'OAuth'}. Setting a password lets you also sign
                                in with your email address.
                            </p>
                        )}

                        <form onSubmit={savePassword} className="mt-4 space-y-4">
                            {profile.hasPassword && (
                                <Field
                                    id="account-current-password"
                                    label="Current Password"
                                    error={passwordForm.errors.current_password}
                                >
                                    <PasswordInput
                                        name="current_password"
                                        required
                                        autoComplete="current-password"
                                        value={passwordForm.data.current_password}
                                        invalid={Boolean(passwordForm.errors.current_password)}
                                        onChange={(e) => passwordForm.setData('current_password', e.target.value)}
                                    />
                                </Field>
                            )}

                            <Field
                                id="account-new-password"
                                label="New Password"
                                hint="At least 12 characters with upper, lower, number, and symbol."
                                error={passwordForm.errors.password}
                            >
                                <PasswordInput
                                    name="password"
                                    required
                                    minLength={12}
                                    autoComplete="new-password"
                                    value={passwordForm.data.password}
                                    invalid={Boolean(passwordForm.errors.password)}
                                    onChange={(e) => passwordForm.setData('password', e.target.value)}
                                />
                            </Field>

                            <Field id="account-new-password-confirmation" label="Confirm New Password">
                                <PasswordInput
                                    name="password_confirmation"
                                    required
                                    minLength={12}
                                    autoComplete="new-password"
                                    value={passwordForm.data.password_confirmation}
                                    onChange={(e) => passwordForm.setData('password_confirmation', e.target.value)}
                                />
                            </Field>

                            <div className="flex justify-end">
                                <Button type="submit" variant="secondary" disabled={passwordForm.processing}>
                                    {passwordForm.processing
                                        ? 'Updating...'
                                        : profile.hasPassword
                                          ? 'Update Password'
                                          : 'Set Password'}
                                </Button>
                            </div>
                        </form>
                    </Card>
                </div>
            </div>
        </AppLayout>
    );
}
