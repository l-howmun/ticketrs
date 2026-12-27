import { Link, router, usePage } from '@inertiajs/react';
import { CheckCircle2, FlaskConical, Globe, LayoutDashboard, LogIn, LogOut, Plus, UserCog } from 'lucide-react';
import { useEffect, type ReactNode } from 'react';

import BrandMark from '../components/BrandMark';
import { Banner, ButtonLink } from '../components/ui';
import { useI18n } from '../lib/i18n';
import { applyBrandColor, type SharedPageProps } from '../types/ticketing';

interface AppLayoutProps {
    children: ReactNode;
    brandColor?: string | null;
}

export default function AppLayout({ children, brandColor: brandColorOverride = null }: AppLayoutProps) {
    const page = usePage<SharedPageProps>();
    const { t, locale, htmlLang, availableLocales } = useI18n();
    const toast = page.flash?.toast;
    const status = page.props.status;
    const user = page.props.auth?.user ?? null;
    const customDomain = page.props.site?.customDomain ?? null;
    const siteName = customDomain?.organizerName ?? page.props.site?.name ?? page.props.name ?? 'TicketRS';
    const brandColor = brandColorOverride ?? customDomain?.brandColor ?? page.props.site?.brandColor ?? null;
    const showPoweredBy = page.props.site?.showPoweredBy ?? true;
    const sandboxEnabled = page.props.site?.sandboxEnabled ?? false;
    const currentPath = page.url.split('?')[0] || '/';
    const activeNavClass = 'bg-surface-elevated text-ink ring-1 ring-line-strong';

    useEffect(() => {
        applyBrandColor(brandColor);
    }, [brandColor]);

    useEffect(() => {
        if (typeof document !== 'undefined') {
            document.documentElement.lang = htmlLang;
        }
    }, [htmlLang]);

    function handleLocaleChange(nextLocale: string) {
        if (!nextLocale || nextLocale === locale) {
            return;
        }
        router.post('/locale', { locale: nextLocale }, { preserveScroll: true });
    }

    return (
        <div className="min-h-screen bg-canvas text-ink">
            <a
                href="#main-content"
                className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-xl focus:bg-brand focus:px-4 focus:py-2 focus:text-sm focus:font-semibold focus:text-brand-ink focus:shadow-lg focus:outline-none focus:ring-2 focus:ring-brand/60 focus:ring-offset-2 focus:ring-offset-canvas"
            >
                {t('Skip to main content')}
            </a>

            {sandboxEnabled && (
                <div className="print-hide border-b border-warning/25 bg-warning/10 text-xs text-warning-text">
                    <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-x-4 gap-y-1.5 px-4 py-2 sm:px-6">
                        <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5">
                            <FlaskConical aria-hidden="true" className="h-3.5 w-3.5 shrink-0" />
                            <strong className="font-semibold text-ink">{t('Live Sandbox Demo')}</strong>
                            <span className="text-warning-text/90">
                                {t('Simulated payments · data resets on idle.')}
                            </span>
                        </div>
                        {user ? (
                            <Link
                                href="/dashboard"
                                className="font-medium text-ink underline-offset-4 transition-colors hover:text-warning-text hover:underline"
                            >
                                {t('Organizer Dashboard →')}
                            </Link>
                        ) : (
                            <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5">
                                <span>
                                    {t('Demo organizer:')}{' '}
                                    <code className="font-mono text-ink">organizer@ticketrs.my</code> /{' '}
                                    <code className="font-mono text-ink">password</code>
                                </span>
                                <Link
                                    href="/login"
                                    className="font-medium text-ink underline-offset-4 transition-colors hover:text-warning-text hover:underline"
                                >
                                    {t('Sign in →')}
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

                    <nav aria-label="Primary" className="flex items-center gap-2 sm:gap-2.5">
                        <ButtonLink
                            href="/"
                            prefetch
                            variant="ghost"
                            size="sm"
                            aria-current={currentPath === '/' ? 'page' : undefined}
                            className={currentPath === '/' ? `text-sm ${activeNavClass}` : 'text-sm text-ink-secondary'}
                        >
                            {t('Events')}
                        </ButtonLink>
                        <ButtonLink
                            href="/tickets/recover"
                            prefetch
                            variant="ghost"
                            size="sm"
                            aria-current={currentPath === '/tickets/recover' ? 'page' : undefined}
                            className={
                                currentPath === '/tickets/recover'
                                    ? `text-sm ${activeNavClass}`
                                    : 'text-sm text-ink-secondary'
                            }
                        >
                            {t('Find my ticket')}
                        </ButtonLink>

                        {availableLocales.length > 1 && (
                            <label className="relative inline-flex items-center">
                                <Globe
                                    aria-hidden="true"
                                    className="pointer-events-none absolute left-2 h-3.5 w-3.5 text-ink-subtle"
                                />
                                <select
                                    aria-label={t('Language')}
                                    value={locale}
                                    onChange={(e) => handleLocaleChange(e.target.value)}
                                    className="h-8 cursor-pointer rounded-lg border border-line bg-surface pl-7 pr-2 text-xs font-medium text-ink-secondary transition-colors hover:border-line-strong hover:text-ink focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                                >
                                    {availableLocales.map((option) => (
                                        <option key={option.code} value={option.code}>
                                            {option.label}
                                        </option>
                                    ))}
                                </select>
                            </label>
                        )}

                        {user ? (
                            <>
                                <ButtonLink
                                    href="/dashboard"
                                    prefetch
                                    variant="ghost"
                                    size="sm"
                                    aria-current={currentPath === '/dashboard' ? 'page' : undefined}
                                    className={
                                        currentPath === '/dashboard'
                                            ? `text-sm ${activeNavClass}`
                                            : 'text-sm text-ink-secondary'
                                    }
                                >
                                    <LayoutDashboard aria-hidden="true" className="h-4 w-4 text-brand-text" />
                                    <span className="sr-only sm:not-sr-only">{t('Organizer')}</span>
                                </ButtonLink>

                                <ButtonLink
                                    href="/dashboard/account"
                                    prefetch
                                    variant="ghost"
                                    size="sm"
                                    aria-current={currentPath === '/dashboard/account' ? 'page' : undefined}
                                    className={
                                        currentPath === '/dashboard/account'
                                            ? `hidden text-sm md:inline-flex ${activeNavClass}`
                                            : 'hidden text-sm text-ink-secondary md:inline-flex'
                                    }
                                >
                                    <UserCog aria-hidden="true" className="h-4 w-4 text-ink-muted" />
                                    <span>{t('Account')}</span>
                                </ButtonLink>

                                <ButtonLink
                                    href="/events/create"
                                    variant="primary"
                                    size="sm"
                                    aria-current={currentPath === '/events/create' ? 'page' : undefined}
                                    className="text-sm"
                                >
                                    <Plus aria-hidden="true" className="h-4 w-4" />
                                    <span className="sr-only sm:not-sr-only">{t('Host Event')}</span>
                                </ButtonLink>

                                <ButtonLink href="/logout" method="post" as="button" variant="subtle" size="sm">
                                    <LogOut aria-hidden="true" className="h-3.5 w-3.5" />
                                    <span className="sr-only md:not-sr-only">{t('Sign Out')}</span>
                                </ButtonLink>
                            </>
                        ) : (
                            <>
                                <ButtonLink
                                    href="/login"
                                    variant="secondary"
                                    size="sm"
                                    aria-current={currentPath === '/login' ? 'page' : undefined}
                                    className="text-sm"
                                >
                                    <LogIn aria-hidden="true" className="h-4 w-4" />
                                    <span>{t('Sign In')}</span>
                                </ButtonLink>
                                <ButtonLink
                                    href="/events/create"
                                    variant="primary"
                                    size="sm"
                                    aria-current={currentPath === '/events/create' ? 'page' : undefined}
                                    className="hidden text-sm sm:inline-flex"
                                >
                                    <Plus aria-hidden="true" className="h-4 w-4" />
                                    <span>{t('Host Event')}</span>
                                </ButtonLink>
                            </>
                        )}
                    </nav>
                </div>
            </header>

            {typeof toast === 'string' && (
                <div className="print-hide mx-auto max-w-6xl px-4 pt-4 sm:px-6">
                    <Banner tone="success" role="status" className="flex items-center gap-2.5">
                        <CheckCircle2 aria-hidden="true" className="h-4 w-4 shrink-0 text-brand-text" />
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

            <main id="main-content" tabIndex={-1} className="mx-auto max-w-6xl px-4 py-8 focus:outline-none sm:px-6">
                {children}
            </main>

            <footer className="print-hide mt-16 border-t border-line/60 py-8 text-center text-xs text-ink-subtle">
                <div className="mx-auto flex max-w-6xl flex-col items-center justify-between gap-2 px-4 sm:flex-row sm:px-6">
                    <p>{siteName}</p>
                    <div className="flex flex-wrap items-center justify-center gap-4">
                        <Link href="/tickets/recover" className="text-ink-muted transition-colors hover:text-ink">
                            {t('Find my ticket')}
                        </Link>
                        {showPoweredBy && (
                            <span className="text-ink-subtle/80">{t('Powered by :brand', { brand: 'TicketRS' })}</span>
                        )}
                    </div>
                </div>
            </footer>
        </div>
    );
}
