import { Head } from '@inertiajs/react';
import { ArrowLeft, ShieldAlert } from 'lucide-react';

import { ButtonLink, Card } from '../components/ui';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-screen items-center justify-center bg-canvas px-4 text-ink">
            <Head title={`${error.status} — ${error.message}`} />

            <Card variant="elevated" padding="lg" className="w-full max-w-md text-center">
                <div className="mx-auto flex h-12 w-12 items-center justify-center rounded-2xl bg-danger/15 text-danger-soft ring-1 ring-danger/30">
                    <ShieldAlert className="h-6 w-6" />
                </div>

                <div className="mt-4 font-mono text-3xl font-semibold tracking-tight text-ink tabular-nums">
                    {error.status}
                </div>
                <p className="mt-2 text-sm text-ink-muted">{error.message}</p>

                <div className="mt-6 flex justify-center">
                    <ButtonLink href="/" variant="secondary" size="md">
                        <ArrowLeft className="h-4 w-4" />
                        <span>Back to Events</span>
                    </ButtonLink>
                </div>
            </Card>
        </div>
    );
}
