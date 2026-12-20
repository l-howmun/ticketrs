import { Link, usePage } from '@inertiajs/react';
import { CheckCircle2, LayoutDashboard, LogIn, LogOut, Plus, UserCog } from 'lucide-react';
import { useEffect, type ReactNode } from 'react';

import BrandMark from '../components/BrandMark';
import { Banner, ButtonLink } from '../components/ui';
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
    const brandColor = page.props.site?.brandColor ?? null;
    const showPoweredBy = page.props.site?.showPoweredBy ?? true;

    useEffect(() => {
        const root = document.documentElement;
        if (brandColor && /^#[0-9a-f]{6}$/i.test(brandColor)) {
            root.style.setProperty('--color-brand', brandColor);
            root.style.setProperty('--color-brand-hover', `color-mix(in srgb, ${brandColor} 82%, white)`);
            root.style.setProperty('--color-brand-text', `color-mix(in srgb, ${brandColor} 82%, white)`);
            root.style.setProperty('--color-brand-soft', `color-mix(in srgb, ${brandColor} 62%, white)`);
        } else {
            root.style.removeProperty('--color-brand');
            root.style.removeProperty('--color-brand-hover');
            root.style.removeProperty('--color-brand-text');
            root.style.removeProperty('--color-brand-soft');
        }
    }, [brandColor]);

    return (
        <div className="min-h-screen bg-canvas text-ink">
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
