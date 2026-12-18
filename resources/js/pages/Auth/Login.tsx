import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { Lock } from 'lucide-react';
import type { FormEvent } from 'react';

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
                <div className="rounded-3xl border border-zinc-800 bg-zinc-900/70 p-6 sm:p-8">
                    <div className="flex items-center gap-2 text-emerald-400">
                        <Lock className="h-5 w-5" />
                        <span className="text-xs font-semibold uppercase tracking-wider">Organizer Console</span>
                    </div>

                    <h1 className="mt-2 text-2xl font-semibold text-white">Sign in to manage events</h1>
                    <p className="mt-1 text-sm text-zinc-400">
                        Create events, approve manual QR transfers, export attendees, and share volunteer door-scanner
                        links.
                    </p>

                    {socialProviders.length > 0 && (
                        <div className="mt-6 space-y-2.5">
                            {socialProviders.map((provider) => (
                                <Link
                                    key={provider}
                                    href={`/auth/${provider}/redirect`}
                                    className="flex w-full items-center justify-center gap-2 rounded-xl border border-zinc-700 bg-zinc-950 px-4 py-2.5 text-sm font-medium text-white transition-colors hover:border-zinc-500 hover:bg-zinc-900"
                                >
                                    <span>Continue with {capitalize(provider)}</span>
                                </Link>
                            ))}

                            <div className="relative py-2 text-center text-xs text-zinc-500">
                                <span className="bg-zinc-900 px-2">or sign in with email</span>
                            </div>
                        </div>
                    )}

                    <form onSubmit={handleSubmit} className="mt-5 space-y-4">
                        <label className="block">
                            <span className="mb-1.5 block text-xs font-medium text-zinc-300">Email</span>
                            <input
                                type="email"
                                required
                                autoComplete="email"
                                value={data.email}
                                onChange={(e) => setData('email', e.target.value)}
                                placeholder="organizer@ticketrs.my"
                                className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
                            />
                            {errors.email && <span className="mt-1 block text-xs text-rose-400">{errors.email}</span>}
                        </label>

                        <label className="block">
                            <span className="mb-1.5 block text-xs font-medium text-zinc-300">Password</span>
                            <input
                                type="password"
                                required
                                autoComplete="current-password"
                                value={data.password}
                                onChange={(e) => setData('password', e.target.value)}
                                placeholder="••••••••"
                                className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
                            />
                            {errors.password && (
                                <span className="mt-1 block text-xs text-rose-400">{errors.password}</span>
                            )}
                        </label>

                        <label className="flex items-center gap-2 text-xs text-zinc-400">
                            <input
                                type="checkbox"
                                checked={data.remember}
                                onChange={(e) => setData('remember', e.target.checked)}
                                className="rounded border-zinc-700 bg-zinc-950 text-emerald-500"
                            />
                            <span>Keep me signed in</span>
                        </label>

                        <button
                            type="submit"
                            disabled={processing}
                            className="w-full rounded-xl bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-zinc-950 transition-colors hover:bg-emerald-400 disabled:opacity-50"
                        >
                            {processing ? 'Signing in...' : 'Sign In'}
                        </button>
                    </form>

                    {site?.sandboxEnabled && (
                        <div className="mt-5 rounded-xl border border-zinc-800 bg-zinc-950/70 p-3 text-xs text-zinc-400">
                            <strong className="text-zinc-300">Demo Seeded Organizer:</strong>{' '}
                            <code className="text-emerald-400">organizer@ticketrs.my</code> /{' '}
                            <code className="text-emerald-400">password</code>
                        </div>
                    )}

                    {site?.allowRegistration && (
                        <p className="mt-5 text-center text-xs text-zinc-400">
                            New organizer?{' '}
                            <Link href="/register" className="font-medium text-emerald-400 hover:text-emerald-300">
                                Create an account
                            </Link>
                        </p>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}

function capitalize(value: string): string {
    return value.charAt(0).toUpperCase() + value.slice(1);
}
