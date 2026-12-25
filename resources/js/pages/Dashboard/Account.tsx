import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, ExternalLink, KeyRound, ShieldCheck, UserCog } from 'lucide-react';
import type { FormEvent } from 'react';

import { Badge, Button, Card, Field, Input, PasswordInput, SectionLabel, Textarea } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

interface Props {
    profile: {
        name: string;
        email: string;
        hasPassword: boolean;
        provider: string | null;
        isAdmin: boolean;
        organizerHandle?: string | null;
        organizerBio?: string | null;
        organizerWebsite?: string | null;
        isApprovedOrganizer?: boolean;
        canPublishEvents?: boolean;
    };
}

export default function Account({ profile }: Props) {
    const { props } = usePage<SharedPageProps>();
    const siteName = props.site?.name ?? 'TicketRS';
    const canPublish = profile.canPublishEvents ?? true;

    const profileForm = useForm({
        name: profile.name,
        email: profile.email,
        organizer_handle: profile.organizerHandle ?? '',
        organizer_bio: profile.organizerBio ?? '',
        organizer_website: profile.organizerWebsite ?? '',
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
                        <p className="mt-1 text-sm text-ink-muted">
                            Update your organizer profile, public page, and password.
                        </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                        {profile.isAdmin && (
                            <Badge tone="brand">
                                <ShieldCheck aria-hidden="true" className="h-3.5 w-3.5" />
                                Admin
                            </Badge>
                        )}
                        <Badge tone={canPublish ? 'success' : 'warning'}>
                            {canPublish ? 'Approved Organizer' : 'Pending Approval'}
                        </Badge>
                        {profile.provider && <Badge tone="info">OAuth: {profile.provider}</Badge>}
                    </div>
                </div>

                <div className="mt-6 space-y-6">
                    <Card padding="md">
                        <div className="flex items-center gap-2">
                            <UserCog aria-hidden="true" className="h-4 w-4 text-brand-text" />
                            <SectionLabel>Profile &amp; Public Organizer Page</SectionLabel>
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

                            <div className="space-y-4 border-t border-line pt-4">
                                <Field
                                    id="account-organizer-handle"
                                    label="Public Organizer Handle"
                                    hint="Lowercase letters, numbers, and hyphens (3–40 chars). Published at /o/{handle}."
                                    error={profileForm.errors.organizer_handle}
                                    labelMeta={
                                        profile.organizerHandle && canPublish ? (
                                            <Link
                                                href={`/o/${profile.organizerHandle}`}
                                                className="inline-flex items-center gap-1 text-[11px] font-medium text-brand-text hover:underline"
                                            >
                                                <span>/o/{profile.organizerHandle}</span>
                                                <ExternalLink aria-hidden="true" className="h-3 w-3" />
                                            </Link>
                                        ) : null
                                    }
                                >
                                    <Input
                                        name="organizer_handle"
                                        type="text"
                                        mono
                                        maxLength={40}
                                        autoCapitalize="none"
                                        spellCheck={false}
                                        value={profileForm.data.organizer_handle}
                                        invalid={Boolean(profileForm.errors.organizer_handle)}
                                        onChange={(e) =>
                                            profileForm.setData('organizer_handle', e.target.value.toLowerCase())
                                        }
                                        placeholder="e.g. penang-rust"
                                    />
                                </Field>

                                <Field
                                    id="account-organizer-bio"
                                    label="Organizer Bio (Optional)"
                                    hint="Short summary shown on your public organizer profile page."
                                    error={profileForm.errors.organizer_bio}
                                >
                                    <Textarea
                                        name="organizer_bio"
                                        rows={3}
                                        maxLength={500}
                                        value={profileForm.data.organizer_bio}
                                        invalid={Boolean(profileForm.errors.organizer_bio)}
                                        onChange={(e) => profileForm.setData('organizer_bio', e.target.value)}
                                        placeholder="Community meetup organizers hosting monthly talks and workshops."
                                    />
                                </Field>

                                <Field
                                    id="account-organizer-website"
                                    label="Website URL (Optional)"
                                    hint="Must use HTTPS."
                                    error={profileForm.errors.organizer_website}
                                >
                                    <Input
                                        name="organizer_website"
                                        type="url"
                                        maxLength={255}
                                        spellCheck={false}
                                        value={profileForm.data.organizer_website}
                                        invalid={Boolean(profileForm.errors.organizer_website)}
                                        onChange={(e) => profileForm.setData('organizer_website', e.target.value)}
                                        placeholder="https://community.example.org"
                                    />
                                </Field>
                            </div>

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
