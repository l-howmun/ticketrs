import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { UserPlus } from 'lucide-react';
import type { FormEvent } from 'react';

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
                <div className="rounded-3xl border border-zinc-800 bg-zinc-900/70 p-6 sm:p-8">
                    <div className="flex items-center gap-2 text-emerald-400">
                        <UserPlus className="h-5 w-5" />
                        <span className="text-xs font-semibold uppercase tracking-wider">Get Started</span>
                    </div>

                    <h1 className="mt-2 text-2xl font-semibold text-white">Create an organizer account</h1>
                    <p className="mt-1 text-sm text-zinc-400">
                        Host free RSVPs or paid ticketed events with zero platform commission.
                    </p>

                    {socialProviders.length > 0 && (
                        <div className="mt-6 space-y-2.5">
                            {socialProviders.map((provider) => (
                                <Link
                                    key={provider}
                                    href={`/auth/${provider}/redirect`}
                                    className="flex w-full items-center justify-center gap-2 rounded-xl border border-zinc-700 bg-zinc-950 px-4 py-2.5 text-sm font-medium text-white transition-colors hover:border-zinc-500 hover:bg-zinc-900"
                                >
                                    <span>Continue with {provider.charAt(0).toUpperCase() + provider.slice(1)}</span>
                                </Link>
                            ))}

                            <div className="relative py-2 text-center text-xs text-zinc-500">
                                <span className="bg-zinc-900 px-2">or register with email</span>
                            </div>
                        </div>
                    )}

                    <form onSubmit={handleSubmit} className="mt-5 space-y-4">
                        <label className="block">
                            <span className="mb-1.5 block text-xs font-medium text-zinc-300">
                                Your Name or Club Name
                            </span>
                            <input
                                type="text"
                                required
                                value={data.name}
                                onChange={(e) => setData('name', e.target.value)}
                                placeholder="e.g. KL Smash Collective"
                                className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
                            />
                            {errors.name && <span className="mt-1 block text-xs text-rose-400">{errors.name}</span>}
                        </label>

                        <label className="block">
                            <span className="mb-1.5 block text-xs font-medium text-zinc-300">Email</span>
                            <input
                                type="email"
                                required
                                value={data.email}
                                onChange={(e) => setData('email', e.target.value)}
                                placeholder="you@club.my"
                                className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
                            />
                            {errors.email && <span className="mt-1 block text-xs text-rose-400">{errors.email}</span>}
                        </label>

                        <label className="block">
                            <span className="mb-1.5 block text-xs font-medium text-zinc-300">Password</span>
                            <input
                                type="password"
                                required
                                value={data.password}
                                onChange={(e) => setData('password', e.target.value)}
                                className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white focus:border-emerald-500 focus:outline-none"
                            />
                            {errors.password && (
                                <span className="mt-1 block text-xs text-rose-400">{errors.password}</span>
                            )}
                        </label>

                        <label className="block">
                            <span className="mb-1.5 block text-xs font-medium text-zinc-300">Confirm Password</span>
                            <input
                                type="password"
                                required
                                value={data.password_confirmation}
                                onChange={(e) => setData('password_confirmation', e.target.value)}
                                className="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3.5 py-2.5 text-sm text-white focus:border-emerald-500 focus:outline-none"
                            />
                        </label>

                        <button
                            type="submit"
                            disabled={processing}
                            className="w-full rounded-xl bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-zinc-950 transition-colors hover:bg-emerald-400 disabled:opacity-50"
                        >
                            {processing ? 'Creating account...' : 'Create Organizer Account'}
                        </button>
                    </form>

                    <p className="mt-5 text-center text-xs text-zinc-400">
                        Already have an account?{' '}
                        <Link href="/login" className="font-medium text-emerald-400 hover:text-emerald-300">
                            Sign in
                        </Link>
                    </p>
                </div>
            </div>
        </AppLayout>
    );
}
