import type { ReactNode } from 'react';

import { cn } from './cn';

export type BadgeTone = 'neutral' | 'brand' | 'success' | 'warning' | 'danger' | 'info';
export type BadgeSize = 'sm' | 'md';

const TONES: Record<BadgeTone, string> = {
    neutral: 'border border-line bg-surface-elevated text-ink-secondary',
    brand: 'bg-brand/15 text-brand-soft ring-1 ring-brand/30',
    success: 'bg-success/15 text-success-soft ring-1 ring-success/30',
    warning: 'bg-warning/15 text-warning-soft ring-1 ring-warning/30',
    danger: 'bg-danger/15 text-danger-soft ring-1 ring-danger/30',
    info: 'bg-info/15 text-info-soft ring-1 ring-info/30',
};

const SIZES: Record<BadgeSize, string> = {
    sm: 'px-2.5 py-0.5 text-[11px]',
    md: 'px-3 py-1 text-xs',
};

export interface BadgeProps {
    tone?: BadgeTone;
    size?: BadgeSize;
    mono?: boolean;
    className?: string;
    children: ReactNode;
}

export function Badge({ tone = 'neutral', size = 'sm', mono = false, className, children }: BadgeProps) {
    return (
        <span
            className={cn(
                'inline-flex items-center gap-1.5 rounded-full font-medium',
                TONES[tone],
                SIZES[size],
                mono && 'font-mono tabular-nums',
                className,
            )}
        >
            {children}
        </span>
    );
}
