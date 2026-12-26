import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, Mail } from 'lucide-react';
import type { FormEvent } from 'react';

import { Button, Card, Field, Input } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { useI18n } from '../../lib/i18n';
import type { SharedPageProps } from '../../types/ticketing';

export default function Recover() {
    const { props } = usePage<SharedPageProps>();
    const { t } = useI18n();
    const siteName = props.site?.name ?? props.name ?? 'TicketRS';

    const { data, setData, post, processing, errors, reset } = useForm({
        email: '',
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        post('/tickets/recover', {
            onSuccess: () => reset(),
        });
    }

    return (
        <AppLayout>
            <Head title={t('Find My Ticket — :site', { site: siteName })} />

            <div className="mx-auto max-w-md py-6">
                <div className="mb-4">
                    <Link
                        href="/"
                        className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                    >
                        <ArrowLeft aria-hidden="true" className="h-4 w-4" />
                        <span>{t('Back to Events')}</span>
                    </Link>
                </div>

                <Card variant="elevated" padding="lg">
                    <div className="flex items-center gap-2 text-brand-text">
                        <Mail aria-hidden="true" className="h-5 w-5" />
                        <span className="text-xs font-semibold uppercase tracking-wider">{t('Ticket Recovery')}</span>
                    </div>

                    <h1 className="mt-2 text-2xl font-semibold tracking-tight text-ink">{t('Find your tickets')}</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        {t(
                            "Enter the email address you used at checkout and we'll send direct links to your confirmed QR passes.",
                        )}
                    </p>

                    <form onSubmit={handleSubmit} className="mt-5 space-y-4">
                        <Field
                            id="recover-email"
                            label={t('Checkout Email')}
                            error={errors.email}
                            hint={t('We only email links for confirmed, paid orders.')}
                        >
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
                                placeholder="you@example.com"
                            />
                        </Field>

                        <Button type="submit" disabled={processing} fullWidth>
                            {processing ? t('Sending pass links...') : t('Send My Ticket Links')}
                        </Button>
                    </form>

                    <Card variant="inset" padding="sm" className="mt-5 text-xs text-ink-muted">
                        {t(
                            'Paid by manual bank QR? Your passes are automatically emailed as soon as the event organizer approves your transfer.',
                        )}
                    </Card>
                </Card>
            </div>
        </AppLayout>
    );
}
