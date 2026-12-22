import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, KeyRound } from 'lucide-react';
import type { FormEvent } from 'react';

import { Button, Card, Field, Input } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

export default function ForgotPassword() {
    const { props } = usePage<SharedPageProps>();
    const siteName = props.site?.name ?? 'TicketRS';

    const { data, setData, post, processing, errors, reset } = useForm({
        email: '',
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        post('/forgot-password', {
            onSuccess: () => reset(),
        });
    }

    return (
        <AppLayout>
            <Head title={`Forgot Password — ${siteName}`} />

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
                        <span className="text-xs font-semibold uppercase tracking-wider">Password Reset</span>
                    </div>

                    <h1 className="mt-2 text-2xl font-semibold tracking-tight text-ink">Forgot your password?</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        Enter your organizer account email and we&apos;ll send a single-use link to choose a new
                        password.
                    </p>

                    <form onSubmit={handleSubmit} className="mt-5 space-y-4">
                        <Field id="forgot-email" label="Email" error={errors.email}>
                            <Input
                                name="email"
                                type="email"
                                inputMode="email"
                                required
                                autoComplete="email"
                                spellCheck={false}
                                enterKeyHint="done"
                                value={data.email}
                                invalid={Boolean(errors.email)}
                                onChange={(e) => setData('email', e.target.value)}
                                placeholder="organizer@ticketrs.my"
                            />
                        </Field>

                        <Button type="submit" disabled={processing} fullWidth>
                            {processing ? 'Sending reset link...' : 'Email Password Reset Link'}
                        </Button>
                    </form>
                </Card>
            </div>
        </AppLayout>
    );
}
