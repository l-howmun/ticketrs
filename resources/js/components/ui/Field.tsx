import type { InputHTMLAttributes, ReactNode, SelectHTMLAttributes, TextareaHTMLAttributes } from 'react';

import { cn } from './cn';

export function controlClasses({
    size = 'md',
    mono = false,
    invalid = false,
    className,
}: {
    size?: 'sm' | 'md';
    mono?: boolean;
    invalid?: boolean;
    className?: string;
} = {}): string {
    return cn(
        'w-full rounded-xl border bg-surface-inset text-ink placeholder-ink-subtle transition-colors',
        'focus:border-brand focus:outline-none focus:ring-2 focus:ring-brand/30',
        'disabled:cursor-not-allowed disabled:opacity-50',
        invalid ? 'border-danger/70 focus:border-danger focus:ring-danger/30' : 'border-line-strong',
        size === 'sm' ? 'px-3 py-2 text-xs' : 'px-3.5 py-2.5 text-sm',
        mono && 'font-mono tabular-nums',
        className,
    );
}

export interface FieldProps {
    label: ReactNode;
    labelMeta?: ReactNode;
    hint?: string;
    error?: string;
    className?: string;
    children: ReactNode;
}

export function Field({ label, labelMeta, hint, error, className, children }: FieldProps) {
    return (
        <label className={cn('block', className)}>
            <span className="mb-1.5 flex items-center justify-between gap-2 text-xs font-medium text-ink-secondary">
                <span>{label}</span>
                {labelMeta}
            </span>
            {children}
            {hint && !error && <span className="mt-1 block text-xs text-ink-subtle">{hint}</span>}
            {error && <span className="mt-1 block text-xs text-danger-soft">{error}</span>}
        </label>
    );
}

export interface InputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'size'> {
    controlSize?: 'sm' | 'md';
    mono?: boolean;
    invalid?: boolean;
}

export function Input({ controlSize = 'md', mono = false, invalid = false, className, ...props }: InputProps) {
    return <input className={controlClasses({ size: controlSize, mono, invalid, className })} {...props} />;
}

export interface TextareaProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
    controlSize?: 'sm' | 'md';
    invalid?: boolean;
}

export function Textarea({ controlSize = 'md', invalid = false, className, ...props }: TextareaProps) {
    return <textarea className={controlClasses({ size: controlSize, invalid, className })} {...props} />;
}

export interface SelectProps extends Omit<SelectHTMLAttributes<HTMLSelectElement>, 'size'> {
    controlSize?: 'sm' | 'md';
    invalid?: boolean;
}

export function Select({ controlSize = 'md', invalid = false, className, children, ...props }: SelectProps) {
    return (
        <select className={controlClasses({ size: controlSize, invalid, className })} {...props}>
            {children}
        </select>
    );
}
