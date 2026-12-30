import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, Lock } from 'lucide-react';
import type { FormEvent } from 'react';

import { Banner, Button, Card, Field, PasswordInput } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

interface Props {
    hasPassword?: boolean;
}

export default function ConfirmPassword({ hasPassword = true }: Props) {
    const { props } = usePage<SharedPageProps>();
    const siteName = props.site?.name ?? 'TicketRS';

    const { data, setData, post, processing, errors, reset } = useForm({
        password: '',
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        post('/confirm-password', {
            onError: () => reset('password'),
        });
    }

    return (
        <AppLayout>
            <Head title={`Confirm Password — ${siteName}`} />

            <div className="mx-auto max-w-md py-6">
                <div className="mb-4">
                    <Link
                        href="/dashboard/account"
                        className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                    >
                        <ArrowLeft aria-hidden="true" className="h-4 w-4" />
                        <span>Back to Account Settings</span>
                    </Link>
                </div>

                <Card variant="elevated" padding="lg">
                    <div className="flex items-center gap-2 text-brand-text">
                        <Lock aria-hidden="true" className="h-5 w-5" />
                        <span className="text-xs font-semibold uppercase tracking-wider">Sensitive Action</span>
                    </div>

                    <h1 className="mt-2 text-2xl font-semibold tracking-tight text-ink">Confirm your password</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        Please re-enter your account password before accessing two-factor security settings.
                    </p>

                    {!hasPassword && (
                        <Banner tone="warning" className="mt-4">
                            You signed in with an external provider and don&apos;t have a password yet.{' '}
                            <Link href="/dashboard/account" className="font-medium underline">
                                Set a password in Account Settings
                            </Link>{' '}
                            first to manage two-factor authentication.
                        </Banner>
                    )}

                    <form onSubmit={handleSubmit} className="mt-5 space-y-4">
                        <Field id="confirm-password-input" label="Current Password" error={errors.password}>
                            <PasswordInput
                                name="password"
                                required
                                autoFocus
                                autoComplete="current-password"
                                enterKeyHint="done"
                                disabled={!hasPassword}
                                value={data.password}
                                invalid={Boolean(errors.password)}
                                onChange={(e) => setData('password', e.target.value)}
                                placeholder="••••••••••••"
                            />
                        </Field>

                        <Button type="submit" disabled={processing || !hasPassword} fullWidth>
                            {processing ? 'Confirming...' : 'Confirm Password'}
                        </Button>
                    </form>
                </Card>
            </div>
        </AppLayout>
    );
}
