import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, ShieldCheck } from 'lucide-react';
import type { FormEvent } from 'react';

import { Button, Card, Field, Input } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

export default function TwoFactorChallenge() {
    const { props } = usePage<SharedPageProps>();
    const siteName = props.site?.name ?? 'TicketRS';

    const { data, setData, post, processing, errors, reset } = useForm({
        code: '',
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        post('/two-factor-challenge', {
            onError: () => reset('code'),
        });
    }

    return (
        <AppLayout>
            <Head title={`Two-Factor Challenge — ${siteName}`} />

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
                        <ShieldCheck aria-hidden="true" className="h-5 w-5" />
                        <span className="text-xs font-semibold uppercase tracking-wider">Two-Factor Security</span>
                    </div>

                    <h1 className="mt-2 text-2xl font-semibold tracking-tight text-ink">Verify your sign-in</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        Enter the 6-digit code from your authenticator app, or paste one of your unused recovery codes.
                    </p>

                    <form onSubmit={handleSubmit} className="mt-5 space-y-4">
                        <Field id="two-factor-code" label="Authentication or Recovery Code" error={errors.code}>
                            <Input
                                name="code"
                                type="text"
                                mono
                                required
                                autoFocus
                                autoComplete="one-time-code"
                                autoCapitalize="none"
                                spellCheck={false}
                                enterKeyHint="done"
                                value={data.code}
                                invalid={Boolean(errors.code)}
                                onChange={(e) => setData('code', e.target.value)}
                                placeholder="123456"
                            />
                        </Field>

                        <Button type="submit" disabled={processing} fullWidth>
                            {processing ? 'Verifying...' : 'Verify & Sign In'}
                        </Button>
                    </form>
                </Card>
            </div>
        </AppLayout>
    );
}
