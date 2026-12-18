import type { ReactNode } from 'react';

import { cn } from './cn';

export type BannerTone = 'brand' | 'success' | 'warning' | 'danger' | 'neutral';

const SUBTLE_TONES: Record<BannerTone, string> = {
    brand: 'border-brand/30 bg-brand/10 text-success-text',
    success: 'border-success/30 bg-success/10 text-success-text',
    warning: 'border-warning/30 bg-warning/10 text-warning-text',
    danger: 'border-danger/30 bg-danger/10 text-danger-text',
    neutral: 'border-line bg-surface-inset text-ink-secondary',
};

const STRONG_TONES: Record<BannerTone, string> = {
    brand: 'border-2 border-brand bg-brand/20 text-success-text shadow-lg',
    success: 'border-2 border-success bg-success/20 text-success-text shadow-lg',
    warning: 'border-2 border-warning bg-warning/20 text-warning-text shadow-lg',
    danger: 'border-2 border-danger bg-danger/20 text-danger-text shadow-lg',
    neutral: 'border-2 border-line-strong bg-surface-elevated text-ink shadow-lg',
};

export interface BannerProps {
    tone?: BannerTone;
    emphasis?: 'subtle' | 'strong';
    role?: 'status' | 'alert';
    className?: string;
    children: ReactNode;
}

export function Banner({ tone = 'neutral', emphasis = 'subtle', role, className, children }: BannerProps) {
    return (
        <div
            role={role}
            className={cn(
                'rounded-2xl border px-4 py-3 text-sm',
                emphasis === 'strong' ? STRONG_TONES[tone] : SUBTLE_TONES[tone],
                className,
            )}
        >
            {children}
        </div>
    );
}
