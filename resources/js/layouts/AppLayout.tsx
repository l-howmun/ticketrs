import { Link, usePage } from '@inertiajs/react';
import { CheckCircle2, LayoutDashboard, LogIn, LogOut, Plus, Ticket } from 'lucide-react';
import type { ReactNode } from 'react';

import type { SharedPageProps } from '../types/ticketing';

interface AppLayoutProps {
    children: ReactNode;
}

export default function AppLayout({ children }: AppLayoutProps) {
    const page = usePage<SharedPageProps>();
    const toast = page.flash?.toast;
    const status = page.props.status;
    const user = page.props.auth?.user ?? null;
    const siteName = page.props.site?.name ?? page.props.name ?? 'TicketRS';

    return (
        <div className="min-h-screen bg-zinc-950 text-zinc-100 selection:bg-emerald-500/30 selection:text-emerald-200">
            <header className="sticky top-0 z-30 border-b border-zinc-800/80 bg-zinc-950/85 backdrop-blur-md">
                <div className="mx-auto flex max-w-6xl items-center justify-between gap-3 px-4 py-3.5 sm:px-6">
                    <div className="flex items-center gap-3">
                        <Link
                            href="/"
                            className="flex items-center gap-2.5 font-semibold tracking-tight text-white transition-colors hover:text-emerald-400"
                        >
                            <span className="flex h-8 w-8 items-center justify-center rounded-lg bg-emerald-500/15 text-emerald-400 ring-1 ring-emerald-500/30">
                                <Ticket className="h-4 w-4" />
                            </span>
                            <span className="text-lg">{siteName}</span>
                        </Link>
                        <span className="hidden rounded-full border border-zinc-800 bg-zinc-900 px-2.5 py-0.5 text-[11px] font-medium text-zinc-400 md:inline-flex">
                            Laravel Rust · Open Source
                        </span>
                    </div>

                    <nav className="flex items-center gap-2 sm:gap-3">
                        <Link
                            href="/"
                            prefetch
                            className="rounded-lg px-2.5 py-1.5 text-sm text-zinc-300 transition-colors hover:bg-zinc-900 hover:text-white"
                        >
                            Events
                        </Link>

                        {user ? (
                            <>
                                <Link
                                    href="/dashboard"
                                    prefetch
                                    className="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-sm text-zinc-300 transition-colors hover:bg-zinc-900 hover:text-white"
                                >
                                    <LayoutDashboard className="h-4 w-4 text-emerald-400" />
                                    <span className="hidden sm:inline">Organizer</span>
                                </Link>

                                <Link
                                    href="/events/create"
                                    className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-3 py-1.5 text-sm font-medium text-zinc-950 transition-colors hover:bg-emerald-400"
                                >
                                    <Plus className="h-4 w-4" />
                                    <span className="hidden sm:inline">Host Event</span>
                                </Link>

                                <Link
                                    href="/logout"
                                    method="post"
                                    as="button"
                                    title={`Sign out (${user.email})`}
                                    className="inline-flex items-center gap-1 rounded-lg border border-zinc-800 bg-zinc-900 px-2.5 py-1.5 text-xs font-medium text-zinc-400 transition-colors hover:border-zinc-700 hover:text-white"
                                >
                                    <LogOut className="h-3.5 w-3.5" />
                                    <span className="hidden md:inline">Sign Out</span>
                                </Link>
                            </>
                        ) : (
                            <>
                                <Link
                                    href="/login"
                                    className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-900 px-3 py-1.5 text-sm text-zinc-200 transition-colors hover:border-zinc-700 hover:text-white"
                                >
                                    <LogIn className="h-4 w-4" />
                                    <span>Sign In</span>
                                </Link>
                                <Link
                                    href="/events/create"
                                    className="hidden items-center gap-1.5 rounded-lg bg-emerald-500 px-3.5 py-1.5 text-sm font-medium text-zinc-950 transition-colors hover:bg-emerald-400 sm:inline-flex"
                                >
                                    <Plus className="h-4 w-4" />
                                    <span>Host Event</span>
                                </Link>
                            </>
                        )}
                    </nav>
                </div>
            </header>

            {typeof toast === 'string' && (
                <div className="mx-auto max-w-6xl px-4 pt-4 sm:px-6">
                    <div
                        role="status"
                        className="flex items-center gap-2.5 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-sm text-emerald-200"
                    >
                        <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
                        <span>{toast}</span>
                    </div>
                </div>
            )}

            {typeof status === 'string' && status.length > 0 && (
                <div className="mx-auto max-w-6xl px-4 pt-4 sm:px-6">
                    <div
                        role="status"
                        className="rounded-xl border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-sm text-amber-200"
                    >
                        {status}
                    </div>
                </div>
            )}

            <main className="mx-auto max-w-6xl px-4 py-8 sm:px-6">{children}</main>

            <footer className="mt-16 border-t border-zinc-900 py-8 text-center text-xs text-zinc-500">
                <div className="mx-auto flex max-w-6xl flex-col items-center justify-between gap-2 px-4 sm:flex-row sm:px-6">
                    <p>{siteName} — Self-hosted, single-binary event ticketing built with Laravel Rust.</p>
                    <p className="font-mono text-zinc-600">Atomic Locks · Durable Hold Workflows · Signed QR Passes</p>
                </div>
            </footer>
        </div>
    );
}
