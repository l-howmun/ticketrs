import { AlertTriangle, CheckCircle2, XCircle } from 'lucide-react';

import { useI18n } from '../lib/i18n';
import type { OrderStatus } from '../types/ticketing';
import { Badge } from './ui';

export default function OrderStatusBadge({ status }: { status: OrderStatus }) {
    const { t } = useI18n();

    if (status === 'paid') {
        return (
            <Badge tone="success" size="md" className="font-semibold">
                <CheckCircle2 className="h-3.5 w-3.5" />
                {t('Paid & Issued')}
            </Badge>
        );
    }

    if (status === 'pending') {
        return (
            <Badge tone="warning" size="md" className="font-semibold">
                <AlertTriangle className="h-3.5 w-3.5" />
                {t('Hold Active')}
            </Badge>
        );
    }

    if (status === 'voided') {
        return (
            <Badge tone="danger" size="md" className="font-semibold">
                <XCircle className="h-3.5 w-3.5" />
                {t('Voided')}
            </Badge>
        );
    }

    return (
        <Badge tone="danger" size="md" className="font-semibold">
            <XCircle className="h-3.5 w-3.5" />
            {status.toUpperCase()}
        </Badge>
    );
}
