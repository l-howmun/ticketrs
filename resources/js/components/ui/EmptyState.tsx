import type { ReactNode } from 'react';

import { Card } from './Card';
import { cn } from './cn';

export interface EmptyStateProps {
    icon?: ReactNode;
    title: string;
    description?: string;
    action?: ReactNode;
    className?: string;
}

export function EmptyState({ icon, title, description, action, className }: EmptyStateProps) {
    return (
        <Card variant="dashed" padding="lg" className={cn('text-center', className)}>
            {icon && <div className="mx-auto mb-3 flex justify-center text-ink-subtle">{icon}</div>}
            <h3 className="text-base font-medium text-ink">{title}</h3>
            {description && <p className="mt-1 text-sm text-ink-muted">{description}</p>}
            {action && <div className="mt-4 flex justify-center">{action}</div>}
        </Card>
    );
}
