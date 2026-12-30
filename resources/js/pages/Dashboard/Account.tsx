import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, ExternalLink, KeyRound, MailCheck, Palette, RotateCcw, ShieldCheck, UserCog } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import {
    Badge,
    Button,
    ButtonLink,
    Card,
    Field,
    Input,
    PasswordInput,
    SectionLabel,
    Textarea,
} from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { BRAND_COLOR_PRESETS, getBrandInkColor, normalizeHexColor, type SharedPageProps } from '../../types/ticketing';

interface Props {
    profile: {
        name: string;
        email: string;
        emailVerified?: boolean;
        twoFactorEnabled?: boolean;
        hasPassword: boolean;
        provider: string | null;
        isAdmin: boolean;
        organizerHandle?: string | null;
        organizerBio?: string | null;
        organizerWebsite?: string | null;
        organizerBrandColor?: string | null;
        organizerCustomDomain?: string | null;
        billingEntityName?: string | null;
        billingTaxId?: string | null;
        billingAddress?: string | null;
        invoicePrefix?: string | null;
        isApprovedOrganizer?: boolean;
        canPublishEvents?: boolean;
    };
    primaryHost?: string;
}

export default function Account({ profile, primaryHost = '' }: Props) {
    const { props } = usePage<SharedPageProps>();
    const siteName = props.site?.name ?? 'TicketRS';
    const siteBrandColor = normalizeHexColor(props.site?.brandColor) ?? '#10b981';
    const canPublish = profile.canPublishEvents ?? true;
    const emailVerified = profile.emailVerified ?? false;
    const twoFactorEnabled = profile.twoFactorEnabled ?? false;
    const [resendingVerification, setResendingVerification] = useState(false);

    function resendVerification() {
        router.post(
            '/verify-email',
            {},
            {
                preserveScroll: true,
                onStart: () => setResendingVerification(true),
                onFinish: () => setResendingVerification(false),
            },
        );
    }

    const profileForm = useForm({
        name: profile.name,
        email: profile.email,
        organizer_handle: profile.organizerHandle ?? '',
        organizer_bio: profile.organizerBio ?? '',
        organizer_website: profile.organizerWebsite ?? '',
        organizer_brand_color: profile.organizerBrandColor ?? '',
        organizer_custom_domain: profile.organizerCustomDomain ?? '',
        billing_entity_name: profile.billingEntityName ?? '',
        billing_tax_id: profile.billingTaxId ?? '',
        billing_address: profile.billingAddress ?? '',
        invoice_prefix: profile.invoicePrefix ?? '',
        current_password: '',
    });

    const normalizedInputColor = normalizeHexColor(profileForm.data.organizer_brand_color);
    const hasCustomBrandColor = profileForm.data.organizer_brand_color.trim().length > 0;
    const effectivePreviewColor = normalizedInputColor ?? siteBrandColor;
    const previewInk = getBrandInkColor(effectivePreviewColor);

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

                                <Field
                                    id="account-organizer-custom-domain"
                                    label="Custom Domain (Optional)"
                                    hint={
                                        primaryHost
                                            ? `Point a CNAME record to ${primaryHost} and terminate TLS at your reverse proxy or CDN. Requires a public handle.`
                                            : 'Hostname only (no https:// or path). Requires a public handle.'
                                    }
                                    error={profileForm.errors.organizer_custom_domain}
                                    labelMeta={
                                        profile.organizerCustomDomain && canPublish ? (
                                            <a
                                                href={`https://${profile.organizerCustomDomain}`}
                                                target="_blank"
                                                rel="noopener noreferrer"
                                                className="inline-flex items-center gap-1 font-mono text-[11px] font-medium text-brand-text hover:underline"
                                            >
                                                <span>{profile.organizerCustomDomain}</span>
                                                <ExternalLink aria-hidden="true" className="h-3 w-3" />
                                            </a>
                                        ) : null
                                    }
                                >
                                    <Input
                                        name="organizer_custom_domain"
                                        type="text"
                                        mono
                                        maxLength={253}
                                        autoCapitalize="none"
                                        spellCheck={false}
                                        value={profileForm.data.organizer_custom_domain}
                                        invalid={Boolean(profileForm.errors.organizer_custom_domain)}
                                        onChange={(e) =>
                                            profileForm.setData('organizer_custom_domain', e.target.value.toLowerCase())
                                        }
                                        placeholder="tickets.community.example.org"
                                    />
                                </Field>

                                <Field
                                    id="account-organizer-brand-color"
                                    label="Brand Accent Color (Optional)"
                                    hint="Applied to your /o/{handle} page, event pages, checkout, QR passes, and door scanner. Leave blank to inherit the site default."
                                    error={profileForm.errors.organizer_brand_color}
                                    labelMeta={
                                        <span className="inline-flex items-center gap-1 font-mono text-[11px] text-ink-muted tabular-nums">
                                            <Palette aria-hidden="true" className="h-3 w-3" />
                                            <span>{effectivePreviewColor}</span>
                                        </span>
                                    }
                                >
                                    <div className="space-y-3">
                                        <div className="flex flex-wrap items-center gap-2">
                                            {BRAND_COLOR_PRESETS.map((preset) => {
                                                const active = normalizedInputColor === preset.hex;
                                                return (
                                                    <button
                                                        key={preset.hex}
                                                        type="button"
                                                        aria-label={`${preset.name} (${preset.hex})`}
                                                        aria-pressed={active}
                                                        title={`${preset.name} (${preset.hex})`}
                                                        onClick={() =>
                                                            profileForm.setData('organizer_brand_color', preset.hex)
                                                        }
                                                        style={{ backgroundColor: preset.hex }}
                                                        className={`h-7 w-7 cursor-pointer rounded-full border border-line-strong transition-transform hover:scale-105 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ink focus-visible:ring-offset-2 focus-visible:ring-offset-surface ${
                                                            active
                                                                ? 'ring-2 ring-ink ring-offset-2 ring-offset-surface'
                                                                : ''
                                                        }`}
                                                    />
                                                );
                                            })}
                                        </div>

                                        <div className="flex items-center gap-2">
                                            <input
                                                type="color"
                                                aria-label="Pick brand accent color"
                                                value={effectivePreviewColor}
                                                onChange={(e) =>
                                                    profileForm.setData(
                                                        'organizer_brand_color',
                                                        e.target.value.toLowerCase(),
                                                    )
                                                }
                                                className="h-10 w-12 shrink-0 cursor-pointer rounded-xl border border-line-strong bg-surface-inset p-1"
                                            />
                                            <Input
                                                name="organizer_brand_color"
                                                type="text"
                                                mono
                                                maxLength={7}
                                                spellCheck={false}
                                                autoCapitalize="none"
                                                value={profileForm.data.organizer_brand_color}
                                                invalid={Boolean(profileForm.errors.organizer_brand_color)}
                                                onChange={(e) =>
                                                    profileForm.setData('organizer_brand_color', e.target.value)
                                                }
                                                placeholder={siteBrandColor}
                                            />
                                            {hasCustomBrandColor && (
                                                <Button
                                                    type="button"
                                                    variant="subtle"
                                                    size="sm"
                                                    onClick={() => profileForm.setData('organizer_brand_color', '')}
                                                >
                                                    <RotateCcw aria-hidden="true" className="h-3.5 w-3.5" />
                                                    <span>Reset</span>
                                                </Button>
                                            )}
                                        </div>

                                        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-line bg-surface-inset p-3">
                                            <div className="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
                                                <span className="font-mono text-ink tabular-nums">
                                                    {effectivePreviewColor}
                                                </span>
                                                <span>{hasCustomBrandColor ? '(Custom)' : '(Default)'}</span>
                                                <Badge tone="neutral">
                                                    {previewInk === '#09090b' ? 'Dark ink' : 'Light ink'}
                                                </Badge>
                                            </div>
                                            <div className="flex items-center gap-2">
                                                <span
                                                    className="inline-flex items-center rounded-lg border px-2 py-0.5 font-mono text-xs font-medium"
                                                    style={{
                                                        backgroundColor: `color-mix(in oklab, ${effectivePreviewColor} 15%, transparent)`,
                                                        borderColor: `color-mix(in oklab, ${effectivePreviewColor} 35%, transparent)`,
                                                        color: `color-mix(in oklab, ${effectivePreviewColor} 82%, white)`,
                                                    }}
                                                >
                                                    @{profileForm.data.organizer_handle || 'your-handle'}
                                                </span>
                                                <span
                                                    className="inline-flex items-center rounded-lg px-2.5 py-1 text-xs font-semibold"
                                                    style={{
                                                        backgroundColor: effectivePreviewColor,
                                                        color: previewInk,
                                                    }}
                                                >
                                                    Get Tickets
                                                </span>
                                            </div>
                                        </div>
                                    </div>
                                </Field>
                            </div>

                            <div className="space-y-4 border-t border-line pt-4">
                                <SectionLabel>Tax Invoice &amp; Receipt Issuer Details</SectionLabel>
                                <p className="text-xs text-ink-muted">
                                    Shown on downloadable PDF receipts and tax invoices for paid orders.
                                </p>

                                <div className="grid gap-4 sm:grid-cols-2">
                                    <Field
                                        id="account-billing-entity-name"
                                        label="Legal / Entity Name (Optional)"
                                        hint="Defaults to your event organizer name if blank."
                                        error={profileForm.errors.billing_entity_name}
                                    >
                                        <Input
                                            name="billing_entity_name"
                                            type="text"
                                            maxLength={160}
                                            value={profileForm.data.billing_entity_name}
                                            invalid={Boolean(profileForm.errors.billing_entity_name)}
                                            onChange={(e) => profileForm.setData('billing_entity_name', e.target.value)}
                                            placeholder="e.g. Penang Rust Sdn. Bhd."
                                        />
                                    </Field>

                                    <Field
                                        id="account-invoice-prefix"
                                        label="Invoice Prefix (Optional)"
                                        hint="2–12 letters, numbers, or hyphens. Defaults to INV."
                                        error={profileForm.errors.invoice_prefix}
                                    >
                                        <Input
                                            name="invoice_prefix"
                                            type="text"
                                            mono
                                            maxLength={12}
                                            autoCapitalize="characters"
                                            spellCheck={false}
                                            value={profileForm.data.invoice_prefix}
                                            invalid={Boolean(profileForm.errors.invoice_prefix)}
                                            onChange={(e) =>
                                                profileForm.setData('invoice_prefix', e.target.value.toUpperCase())
                                            }
                                            placeholder="INV"
                                        />
                                    </Field>
                                </div>

                                <Field
                                    id="account-billing-tax-id"
                                    label="Tax / Registration ID (Optional)"
                                    hint="When set, receipts are titled TAX INVOICE / RECEIPT."
                                    error={profileForm.errors.billing_tax_id}
                                >
                                    <Input
                                        name="billing_tax_id"
                                        type="text"
                                        mono
                                        maxLength={80}
                                        value={profileForm.data.billing_tax_id}
                                        invalid={Boolean(profileForm.errors.billing_tax_id)}
                                        onChange={(e) => profileForm.setData('billing_tax_id', e.target.value)}
                                        placeholder="e.g. SST W10-2026-000123 / UEN 202612345K"
                                    />
                                </Field>

                                <Field
                                    id="account-billing-address"
                                    label="Billing Address (Optional)"
                                    error={profileForm.errors.billing_address}
                                >
                                    <Textarea
                                        name="billing_address"
                                        rows={2}
                                        maxLength={500}
                                        value={profileForm.data.billing_address}
                                        invalid={Boolean(profileForm.errors.billing_address)}
                                        onChange={(e) => profileForm.setData('billing_address', e.target.value)}
                                        placeholder="Suite 12, Beach Street, 10300 George Town, Penang"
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
                            <ShieldCheck aria-hidden="true" className="h-4 w-4 text-brand-text" />
                            <SectionLabel>Security &amp; Verification</SectionLabel>
                        </div>

                        <div className="mt-4 divide-y divide-line">
                            <div className="flex flex-wrap items-center justify-between gap-3 pb-4">
                                <div className="min-w-0">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="text-sm font-medium text-ink">Email Verification</span>
                                        <Badge tone={emailVerified ? 'success' : 'warning'}>
                                            <MailCheck aria-hidden="true" className="h-3.5 w-3.5" />
                                            {emailVerified ? 'Verified' : 'Unverified'}
                                        </Badge>
                                    </div>
                                    <p className="mt-1 text-xs text-ink-muted">
                                        {emailVerified
                                            ? 'Your account email address is confirmed.'
                                            : 'Verify your email address so attendees and security notices reach you.'}
                                    </p>
                                </div>
                                {!emailVerified && (
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        size="sm"
                                        disabled={resendingVerification}
                                        onClick={resendVerification}
                                    >
                                        {resendingVerification ? 'Sending...' : 'Resend Link'}
                                    </Button>
                                )}
                            </div>

                            <div className="flex flex-wrap items-center justify-between gap-3 pt-4">
                                <div className="min-w-0">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="text-sm font-medium text-ink">Two-Factor Authentication</span>
                                        <Badge tone={twoFactorEnabled ? 'success' : 'neutral'}>
                                            {twoFactorEnabled ? 'Enabled' : 'Disabled'}
                                        </Badge>
                                    </div>
                                    <p className="mt-1 text-xs text-ink-muted">
                                        {profile.hasPassword
                                            ? 'Protect your organizer console with an authenticator app and recovery codes.'
                                            : 'Set a password below first to confirm changes to two-factor authentication.'}
                                    </p>
                                </div>
                                <ButtonLink href="/dashboard/account/two-factor" variant="secondary" size="sm">
                                    {twoFactorEnabled ? 'Manage 2FA' : 'Set Up 2FA'}
                                </ButtonLink>
                            </div>
                        </div>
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
