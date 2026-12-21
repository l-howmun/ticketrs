import { Link, usePage } from '@inertiajs/react';
import { CheckCircle2, FlaskConical, LayoutDashboard, LogIn, LogOut, Plus, UserCog } from 'lucide-react';
import { useEffect, type ReactNode } from 'react';

import BrandMark from '../components/BrandMark';
import { Banner, ButtonLink } from '../components/ui';
import { applyBrandColor, type SharedPageProps } from '../types/ticketing';

interface AppLayoutProps {
    children: ReactNode;
}

export default function AppLayout({ children }: AppLayoutProps) {
    const page = usePage<SharedPageProps>();
    const toast = page.flash?.toast;
    const status = page.props.status;
    const user = page.props.auth?.user ?? null;
    const siteName = page.props.site?.name ?? page.props.name ?? 'TicketRS';
    const brandColor = page.props.site?.brandColor ?? null;
    const showPoweredBy = page.props.site?.showPoweredBy ?? true;
    const sandboxEnabled = page.props.site?.sandboxEnabled ?? false;

    useEffect(() => {
        applyBrandColor(brandColor);
    }, [brandColor]);

    return (
        <div className="min-h-screen bg-canvas text-ink">
            {sandboxEnabled && (
                <div className="print-hide border-b border-warning/25 bg-warning/10 text-xs text-warning-text">
                    <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-x-4 gap-y-1.5 px-4 py-2 sm:px-6">
                        <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5">
                            <FlaskConical className="h-3.5 w-3.5 shrink-0" />
                            <strong className="font-semibold text-ink">Live Sandbox Demo</strong>
                            <span className="text-warning-text/90">Simulated payments · data resets on idle.</span>
                        </div>
                        {user ? (
                            <Link
                                href="/dashboard"
                                className="font-medium text-ink underline-offset-4 transition-colors hover:text-warning-text hover:underline"
                            >
                                Organizer Dashboard →
                            </Link>
                        ) : (
                            <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5">
                                <span>
                                    Demo organizer: <code className="font-mono text-ink">organizer@ticketrs.my</code> /{' '}
                                    <code className="font-mono text-ink">password</code>
                                </span>
                                <Link
                                    href="/login"
                                    className="font-medium text-ink underline-offset-4 transition-colors hover:text-warning-text hover:underline"
                                >
                                    Sign in →
                                </Link>
                            </div>
                        )}
                    </div>
                </div>
            )}

            <header className="print-hide sticky top-0 z-30 border-b border-line/80 bg-canvas/85 backdrop-blur-md">
                <div className="mx-auto flex max-w-6xl items-center justify-between gap-3 px-4 py-3.5 sm:px-6">
                    <div className="flex items-center gap-3">
                        <Link
                            href="/"
                            className="flex items-center gap-2.5 rounded-lg font-semibold tracking-tight text-ink transition-colors hover:text-brand-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                        >
                            <span className="flex h-8 w-8 items-center justify-center rounded-lg bg-brand/15 text-brand-text ring-1 ring-brand/30">
                                <BrandMark className="h-5 w-5" />
                            </span>
                            <span className="text-lg">{siteName}</span>
                        </Link>
                    </div>

                    <nav className="flex items-center gap-2 sm:gap-2.5">
                        <ButtonLink href="/" prefetch variant="ghost" size="sm" className="text-sm text-ink-secondary">
                            Events
                        </ButtonLink>
                        <ButtonLink
                            href="/tickets/recover"
                            prefetch
                            variant="ghost"
                            size="sm"
                            className="text-sm text-ink-secondary"
                        >
                            Find my ticket
                        </ButtonLink>

                        {user ? (
                            <>
                                <ButtonLink
                                    href="/dashboard"
                                    prefetch
                                    variant="ghost"
                                    size="sm"
                                    className="text-sm text-ink-secondary"
                                >
                                    <LayoutDashboard className="h-4 w-4 text-brand-text" />
                                    <span className="hidden sm:inline">Organizer</span>
                                </ButtonLink>

                                <ButtonLink
                                    href="/dashboard/account"
                                    prefetch
                                    variant="ghost"
                                    size="sm"
                                    title={`Account settings (${user.email})`}
                                    className="hidden text-sm text-ink-secondary md:inline-flex"
                                >
                                    <UserCog className="h-4 w-4 text-ink-muted" />
                                    <span>Account</span>
                                </ButtonLink>

                                <ButtonLink href="/events/create" variant="primary" size="sm" className="text-sm">
                                    <Plus className="h-4 w-4" />
                                    <span className="hidden sm:inline">Host Event</span>
                                </ButtonLink>

                                <ButtonLink
                                    href="/logout"
                                    method="post"
                                    as="button"
                                    title={`Sign out (${user.email})`}
                                    variant="subtle"
                                    size="sm"
                                >
                                    <LogOut className="h-3.5 w-3.5" />
                                    <span className="hidden md:inline">Sign Out</span>
                                </ButtonLink>
                            </>
                        ) : (
                            <>
                                <ButtonLink href="/login" variant="secondary" size="sm" className="text-sm">
                                    <LogIn className="h-4 w-4" />
                                    <span>Sign In</span>
                                </ButtonLink>
                                <ButtonLink
                                    href="/events/create"
                                    variant="primary"
                                    size="sm"
                                    className="hidden text-sm sm:inline-flex"
                                >
                                    <Plus className="h-4 w-4" />
                                    <span>Host Event</span>
                                </ButtonLink>
                            </>
                        )}
                    </nav>
                </div>
            </header>

            {typeof toast === 'string' && (
                <div className="print-hide mx-auto max-w-6xl px-4 pt-4 sm:px-6">
                    <Banner tone="success" role="status" className="flex items-center gap-2.5">
                        <CheckCircle2 className="h-4 w-4 shrink-0 text-brand-text" />
                        <span>{toast}</span>
                    </Banner>
                </div>
            )}

            {typeof status === 'string' && status.length > 0 && (
                <div className="print-hide mx-auto max-w-6xl px-4 pt-4 sm:px-6">
                    <Banner tone="warning" role="status">
                        {status}
                    </Banner>
                </div>
            )}

            <main className="mx-auto max-w-6xl px-4 py-8 sm:px-6">{children}</main>

            <footer className="print-hide mt-16 border-t border-line/60 py-8 text-center text-xs text-ink-subtle">
                <div className="mx-auto flex max-w-6xl flex-col items-center justify-between gap-2 px-4 sm:flex-row sm:px-6">
                    <p>{siteName}</p>
                    <div className="flex flex-wrap items-center justify-center gap-4">
                        <Link href="/tickets/recover" className="text-ink-muted transition-colors hover:text-ink">
                            Find my ticket
                        </Link>
                        {showPoweredBy && <span className="text-ink-subtle/80">Powered by TicketRS</span>}
                    </div>
                </div>
            </footer>
        </div>
    );
}
