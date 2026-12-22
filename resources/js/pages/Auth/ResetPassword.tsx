import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, KeyRound } from 'lucide-react';
import type { FormEvent } from 'react';

import { Banner, Button, ButtonLink, Card, Field, Input, PasswordInput } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

interface Props {
    token: string;
    email: string;
    tokenValid: boolean;
}

export default function ResetPassword({ token, email, tokenValid }: Props) {
    const { props } = usePage<SharedPageProps>();
    const siteName = props.site?.name ?? 'TicketRS';

    const { data, setData, post, processing, errors } = useForm({
        token,
        email,
        password: '',
        password_confirmation: '',
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        post('/reset-password');
    }

    return (
        <AppLayout>
            <Head title={`Reset Password — ${siteName}`} />

            <div className="mx-auto max-w-md py-6">
                <div className="mb-4">
                    <Link
                        href="/login"
                        className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                    >
                        <ArrowLeft aria-hidden="true" className="h-4 w-4" />
                        <span>Back to Sign In</span>
                    </Link>
                </div>

                <Card variant="elevated" padding="lg">
                    <div className="flex items-center gap-2 text-brand-text">
                        <KeyRound aria-hidden="true" className="h-5 w-5" />
                        <span className="text-xs font-semibold uppercase tracking-wider">Set New Password</span>
                    </div>

                    <h1 className="mt-2 text-2xl font-semibold tracking-tight text-ink">Reset your password</h1>

                    {!tokenValid ? (
                        <div className="mt-5 space-y-4">
                            <Banner tone="danger">
                                This password reset link is invalid or has expired. Reset links work once and expire
                                after 60 minutes.
                            </Banner>
                            <ButtonLink href="/forgot-password" variant="primary" fullWidth>
                                Request a New Reset Link
                            </ButtonLink>
                        </div>
                    ) : (
                        <>
                            <p className="mt-1 text-sm text-ink-muted">
                                Choose a strong new password for your organizer account.
                            </p>

                            <form onSubmit={handleSubmit} className="mt-5 space-y-4">
                                <Field id="reset-email" label="Email" error={errors.email}>
                                    <Input
                                        name="email"
                                        type="email"
                                        required
                                        readOnly
                                        autoComplete="username"
                                        spellCheck={false}
                                        value={data.email}
                                        invalid={Boolean(errors.email)}
                                        className="text-ink-muted"
                                    />
                                </Field>

                                <Field
                                    id="reset-password"
                                    label="New Password"
                                    hint="At least 12 characters with upper, lower, number, and symbol."
                                    error={errors.password}
                                >
                                    <PasswordInput
                                        name="password"
                                        required
                                        minLength={12}
                                        autoComplete="new-password"
                                        enterKeyHint="next"
                                        value={data.password}
                                        invalid={Boolean(errors.password)}
                                        onChange={(e) => setData('password', e.target.value)}
                                    />
                                </Field>

                                <Field id="reset-password-confirmation" label="Confirm New Password">
                                    <PasswordInput
                                        name="password_confirmation"
                                        required
                                        minLength={12}
                                        autoComplete="new-password"
                                        enterKeyHint="done"
                                        value={data.password_confirmation}
                                        onChange={(e) => setData('password_confirmation', e.target.value)}
                                    />
                                </Field>

                                <Button type="submit" disabled={processing} fullWidth>
                                    {processing ? 'Updating password...' : 'Reset Password'}
                                </Button>
                            </form>
                        </>
                    )}
                </Card>
            </div>
        </AppLayout>
    );
}
