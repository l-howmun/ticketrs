import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, MailCheck } from 'lucide-react';
import type { FormEvent } from 'react';

import { Banner, Button, Card } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedPageProps } from '../../types/ticketing';

interface Props {
    email: string;
}

export default function VerifyEmail({ email }: Props) {
    const { props } = usePage<SharedPageProps>();
    const siteName = props.site?.name ?? 'TicketRS';
    const status = props.status;

    const { post, processing } = useForm({});

    function handleResend(e: FormEvent) {
        e.preventDefault();
        post('/verify-email');
    }

    return (
        <AppLayout>
            <Head title={`Verify Email — ${siteName}`} />

            <div className="mx-auto max-w-md py-6">
                <div className="mb-4">
                    <Link
                        href="/dashboard"
                        className="inline-flex items-center gap-1.5 text-sm text-ink-muted transition-colors hover:text-ink"
                    >
                        <ArrowLeft aria-hidden="true" className="h-4 w-4" />
                        <span>Back to Dashboard</span>
                    </Link>
                </div>

                <Card variant="elevated" padding="lg">
                    <div className="flex items-center gap-2 text-brand-text">
                        <MailCheck aria-hidden="true" className="h-5 w-5" />
                        <span className="text-xs font-semibold uppercase tracking-wider">Email Verification</span>
                    </div>

                    <h1 className="mt-2 text-2xl font-semibold tracking-tight text-ink">Verify your email address</h1>
                    <p className="mt-1 text-sm text-ink-muted">
                        We sent a verification link to <strong className="font-mono text-ink">{email}</strong>. Open the
                        link to confirm your account email address.
                    </p>

                    {status && (
                        <Banner tone="success" role="status" className="mt-4">
                            {status}
                        </Banner>
                    )}

                    <form onSubmit={handleResend} className="mt-5">
                        <Button type="submit" disabled={processing} fullWidth>
                            {processing ? 'Sending...' : 'Resend Verification Email'}
                        </Button>
                    </form>

                    <p className="mt-4 text-center text-xs text-ink-muted">
                        Wrong address?{' '}
                        <Link href="/dashboard/account" className="font-medium text-brand-text hover:text-brand-soft">
                            Update it in Account Settings
                        </Link>
                    </p>
                </Card>
            </div>
        </AppLayout>
    );
}
