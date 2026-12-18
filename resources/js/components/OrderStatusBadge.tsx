import { AlertTriangle, CheckCircle2, XCircle } from 'lucide-react';

import type { OrderStatus } from '../types/ticketing';
import { Badge } from './ui';

export default function OrderStatusBadge({ status }: { status: OrderStatus }) {
    if (status === 'paid') {
        return (
            <Badge tone="success" size="md" className="font-semibold">
                <CheckCircle2 className="h-3.5 w-3.5" />
                Paid &amp; Issued
            </Badge>
        );
    }

    if (status === 'pending') {
        return (
            <Badge tone="warning" size="md" className="font-semibold">
                <AlertTriangle className="h-3.5 w-3.5" />
                Hold Active
            </Badge>
        );
    }

    if (status === 'voided') {
        return (
            <Badge tone="danger" size="md" className="font-semibold">
                <XCircle className="h-3.5 w-3.5" />
                Voided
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
