import { Link, type InertiaLinkProps } from '@inertiajs/react';
import type { AnchorHTMLAttributes, ButtonHTMLAttributes } from 'react';

import { cn } from './cn';

export type ButtonVariant = 'primary' | 'secondary' | 'subtle' | 'brand-outline' | 'ghost' | 'danger' | 'danger-ghost';
export type ButtonSize = 'xs' | 'sm' | 'md' | 'lg' | 'icon';

const BASE =
    'inline-flex items-center justify-center gap-1.5 font-medium transition-colors cursor-pointer ' +
    'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas ' +
    'disabled:cursor-not-allowed disabled:opacity-50';

const VARIANTS: Record<ButtonVariant, string> = {
    primary: 'bg-brand font-semibold text-brand-ink hover:bg-brand-hover',
    secondary: 'border border-line-strong bg-surface-elevated text-ink hover:border-ink-subtle hover:bg-line/70',
    subtle: 'border border-line bg-surface-inset text-ink-secondary hover:border-line-strong hover:text-ink',
    'brand-outline': 'border border-brand/40 bg-brand/10 text-brand-soft hover:bg-brand/20',
    ghost: 'text-ink-muted hover:bg-surface-elevated hover:text-ink',
    danger: 'border border-danger/40 bg-danger/10 font-semibold text-danger-soft hover:bg-danger/20',
    'danger-ghost': 'text-danger-soft hover:bg-danger/10',
};

const SIZES: Record<ButtonSize, string> = {
    xs: 'rounded-lg px-2.5 py-1 text-xs',
    sm: 'rounded-lg px-3 py-1.5 text-xs',
    md: 'rounded-xl px-4 py-2.5 text-sm',
    lg: 'rounded-xl px-5 py-3 text-sm',
    icon: 'min-h-7 min-w-7 rounded-lg p-1.5',
};

export function buttonClasses({
    variant = 'primary',
    size = 'md',
    fullWidth = false,
    className,
}: {
    variant?: ButtonVariant;
    size?: ButtonSize;
    fullWidth?: boolean;
    className?: string;
}): string {
    return cn(BASE, VARIANTS[variant], SIZES[size], fullWidth && 'w-full', className);
}

interface SharedButtonProps {
    variant?: ButtonVariant;
    size?: ButtonSize;
    fullWidth?: boolean;
}

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement>, SharedButtonProps {}

export function Button({
    variant = 'primary',
    size = 'md',
    fullWidth = false,
    className,
    type = 'button',
    ...props
}: ButtonProps) {
    return <button type={type} className={buttonClasses({ variant, size, fullWidth, className })} {...props} />;
}

export type ButtonLinkProps = Omit<InertiaLinkProps, 'size'> & SharedButtonProps;

export function ButtonLink({
    variant = 'primary',
    size = 'md',
    fullWidth = false,
    className,
    ...props
}: ButtonLinkProps) {
    return <Link className={buttonClasses({ variant, size, fullWidth, className })} {...props} />;
}

export interface ButtonAnchorProps extends AnchorHTMLAttributes<HTMLAnchorElement>, SharedButtonProps {}

export function ButtonAnchor({
    variant = 'secondary',
    size = 'md',
    fullWidth = false,
    className,
    ...props
}: ButtonAnchorProps) {
    return <a className={buttonClasses({ variant, size, fullWidth, className })} {...props} />;
}
