import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { UserPlus } from 'lucide-react';
import type { FormEvent } from 'react';

import { Button, ButtonLink, Card, Field, Input, PasswordInput } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

export default function Register() {
    const { props } = usePage<SharedPageProps>();
    const site = props.site;
    const socialProviders = site?.socialProviders ?? [];

    const { data, setData, post, processing, errors } = useForm({
        name: '',
        email: '',
        password: '',
        password_confirmation: '',
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        post('/register');
    }

    return (
        <AppLayout>
            <Head title={`Create Organizer Account — ${site?.name ?? 'TicketRS'}`} />

            <div className="mx-auto max-w-md py-6">
                <Card variant="elevated" padding="lg">
                    <div className="flex items-center gap-2 text-brand-text">
                        <UserPlus aria-hidden="true" className="h-5 w-5" />
                        <span className="text-xs font-semibold uppercase tracking-wider">Get Started</span>
                    </div>

                    <h1 className="mt-2 text-2xl font-semibold tracking-tight text-ink">Create an organizer account</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        Host free RSVPs or paid ticketed events with zero platform commission.
                    </p>

                    {socialProviders.length > 0 && (
                        <div className="mt-6 space-y-2.5">
                            {socialProviders.map((provider) => (
                                <ButtonLink
                                    key={provider}
                                    href={`/auth/${provider}/redirect`}
                                    variant="secondary"
                                    fullWidth
                                >
                                    <span>Continue with {provider.charAt(0).toUpperCase() + provider.slice(1)}</span>
                                </ButtonLink>
                            ))}

                            <div className="relative flex items-center py-2 text-xs text-ink-subtle">
                                <div className="grow border-t border-line" />
                                <span className="px-3">or register with email</span>
                                <div className="grow border-t border-line" />
                            </div>
                        </div>
                    )}

                    <form onSubmit={handleSubmit} className="mt-5 space-y-4">
                        <Field id="register-name" label="Your Name or Club Name" error={errors.name}>
                            <Input
                                name="name"
                                type="text"
                                autoComplete="name"
                                enterKeyHint="next"
                                required
                                value={data.name}
                                invalid={Boolean(errors.name)}
                                onChange={(e) => setData('name', e.target.value)}
                                placeholder="e.g. KL Smash Collective"
                            />
                        </Field>

                        <Field id="register-email" label="Email" error={errors.email}>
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
                                placeholder="you@club.my"
                            />
                        </Field>

                        <Field
                            id="register-password"
                            label="Password"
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

                        <Field id="register-password-confirmation" label="Confirm Password">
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
                            {processing ? 'Creating account...' : 'Create Organizer Account'}
                        </Button>
                    </form>

                    <p className="mt-5 text-center text-xs text-ink-muted">
                        Already have an account?{' '}
                        <Link href="/login" className="font-medium text-brand-text hover:text-brand-soft">
                            Sign in
                        </Link>
                    </p>
                </Card>
            </div>
        </AppLayout>
    );
}
