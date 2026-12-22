import type { HTMLAttributes, ReactNode } from 'react';

import { cn } from './cn';

export type CardVariant = 'default' | 'elevated' | 'inset' | 'hero' | 'dashed';
export type CardPadding = 'none' | 'sm' | 'md' | 'lg';

const VARIANTS: Record<CardVariant, string> = {
    default: 'rounded-2xl border border-line bg-surface',
    elevated: 'rounded-3xl border border-line bg-surface-elevated shadow-xl',
    inset: 'rounded-xl border border-line bg-surface-inset',
    hero: 'relative overflow-hidden rounded-3xl border border-line bg-gradient-to-br from-surface-elevated via-canvas to-brand/10',
    dashed: 'rounded-2xl border border-dashed border-line bg-surface/60',
};

const PADDINGS: Record<CardPadding, string> = {
    none: '',
    sm: 'p-4',
    md: 'p-5 sm:p-6',
    lg: 'p-6 sm:p-8',
};

export interface CardProps extends HTMLAttributes<HTMLDivElement> {
    variant?: CardVariant;
    padding?: CardPadding;
    interactive?: boolean;
}

export function Card({
    variant = 'default',
    padding = 'md',
    interactive = false,
    className,
    children,
    ...props
}: CardProps) {
    return (
        <div
            className={cn(
                VARIANTS[variant],
                PADDINGS[padding],
                interactive && 'transition-colors hover:border-line-strong',
                className,
            )}
            {...props}
        >
            {children}
        </div>
    );
}

export function SectionLabel({ id, children, className }: { id?: string; children: ReactNode; className?: string }) {
    return (
        <h2 id={id} className={cn('text-xs font-semibold uppercase tracking-wider text-ink-muted', className)}>
            {children}
        </h2>
    );
}
