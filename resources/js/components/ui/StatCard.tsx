import { cn } from './cn';

export interface StatCardProps {
    label: string;
    value: string;
    accent?: boolean;
    variant?: 'default' | 'inset';
    className?: string;
}

export function StatCard({ label, value, accent = false, variant = 'default', className }: StatCardProps) {
    return (
        <div
            className={cn(
                variant === 'inset'
                    ? 'rounded-xl border border-line bg-surface-inset px-4 py-3'
                    : 'rounded-2xl border border-line bg-surface p-4',
                className,
            )}
        >
            <div className="text-[11px] font-medium uppercase tracking-wider text-ink-subtle">{label}</div>
            <div
                className={cn(
                    'mt-1 font-mono text-2xl font-semibold tabular-nums',
                    accent ? 'text-brand-text' : 'text-ink',
                )}
            >
                {value}
            </div>
        </div>
    );
}
