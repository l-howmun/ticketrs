import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { Lock } from 'lucide-react';
import type { FormEvent } from 'react';

import { Banner, Button, ButtonLink, Card, Field, Input, PasswordInput } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

export default function Login() {
    const { props } = usePage<SharedPageProps>();
    const site = props.site;
    const socialProviders = site?.socialProviders ?? [];

    const { data, setData, post, processing, errors } = useForm({
        email: '',
        password: '',
        remember: true,
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        post('/login');
    }

    return (
        <AppLayout>
            <Head title={`Organizer Sign In — ${site?.name ?? 'TicketRS'}`} />

            <div className="mx-auto max-w-md py-6">
                <Card variant="elevated" padding="lg">
                    <div className="flex items-center gap-2 text-brand-text">
                        <Lock aria-hidden="true" className="h-5 w-5" />
                        <span className="text-xs font-semibold uppercase tracking-wider">Organizer Console</span>
                    </div>

                    <h1 className="mt-2 text-2xl font-semibold tracking-tight text-ink">Sign in to manage events</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        Create events, approve manual QR transfers, export attendees, and share volunteer door-scanner
                        links.
                    </p>

                    {props.status && (
                        <Banner tone="warning" role="status" className="mt-4">
                            {props.status}
                        </Banner>
                    )}

                    {socialProviders.length > 0 && (
                        <div className="mt-6 space-y-2.5">
                            {socialProviders.map((provider) => (
                                <ButtonLink
                                    key={provider}
                                    href={`/auth/${provider}/redirect`}
                                    variant="secondary"
                                    fullWidth
                                >
                                    <span>Continue with {capitalize(provider)}</span>
                                </ButtonLink>
                            ))}

                            <div className="relative flex items-center py-2 text-xs text-ink-subtle">
                                <div className="grow border-t border-line" />
                                <span className="px-3">or sign in with email</span>
                                <div className="grow border-t border-line" />
                            </div>
                        </div>
                    )}

                    <form onSubmit={handleSubmit} className="mt-5 space-y-4">
                        <Field id="login-email" label="Email" error={errors.email}>
                            <Input
                                name="email"
                                type="email"
                                inputMode="email"
                                required
                                autoComplete="username"
                                spellCheck={false}
                                enterKeyHint="next"
                                value={data.email}
                                invalid={Boolean(errors.email)}
                                onChange={(e) => setData('email', e.target.value)}
                                placeholder="organizer@ticketrs.my"
                            />
                        </Field>

                        <Field
                            id="login-password"
                            label="Password"
                            error={errors.password}
                            labelMeta={
                                <Link
                                    href="/forgot-password"
                                    className="text-xs font-medium text-ink-muted transition-colors hover:text-brand-text"
                                >
                                    Forgot password?
                                </Link>
                            }
                        >
                            <PasswordInput
                                name="password"
                                required
                                autoComplete="current-password"
                                enterKeyHint="done"
                                value={data.password}
                                invalid={Boolean(errors.password)}
                                onChange={(e) => setData('password', e.target.value)}
                                placeholder="••••••••"
                            />
                        </Field>

                        <label className="flex items-center gap-2 text-xs text-ink-muted">
                            <input
                                type="checkbox"
                                checked={data.remember}
                                onChange={(e) => setData('remember', e.target.checked)}
                                className="h-4 w-4 rounded border-line-strong bg-surface-inset accent-brand"
                            />
                            <span>Keep me signed in</span>
                        </label>

                        <Button type="submit" disabled={processing} fullWidth>
                            {processing ? 'Signing in...' : 'Sign In'}
                        </Button>
                    </form>

                    {site?.sandboxEnabled && (
                        <Card
                            variant="inset"
                            padding="sm"
                            className="mt-5 flex flex-wrap items-center justify-between gap-2 text-xs text-ink-muted"
                        >
                            <div>
                                <strong className="text-ink-secondary">Demo Seeded Organizer:</strong>{' '}
                                <code className="font-mono text-brand-text">organizer@ticketrs.my</code> /{' '}
                                <code className="font-mono text-brand-text">password</code>
                            </div>
                            <Button
                                type="button"
                                variant="subtle"
                                size="xs"
                                onClick={() =>
                                    setData((current) => ({
                                        ...current,
                                        email: 'organizer@ticketrs.my',
                                        password: 'password',
                                    }))
                                }
                            >
                                Fill Demo Login
                            </Button>
                        </Card>
                    )}

                    {site?.allowRegistration && (
                        <p className="mt-5 text-center text-xs text-ink-muted">
                            New organizer?{' '}
                            <Link href="/register" className="font-medium text-brand-text hover:text-brand-soft">
                                Create an account
                            </Link>
                        </p>
                    )}
                </Card>
            </div>
        </AppLayout>
    );
}

function capitalize(value: string): string {
    return value.charAt(0).toUpperCase() + value.slice(1);
}
