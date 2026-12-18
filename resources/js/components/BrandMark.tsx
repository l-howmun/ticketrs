import { cn } from './ui/cn';

interface BrandMarkProps {
    className?: string;
}

export default function BrandMark({ className }: BrandMarkProps) {
    return (
        <svg viewBox="0 0 32 32" fill="none" aria-hidden="true" className={cn('h-5 w-5 shrink-0', className)}>
            <path
                d="M6.5 7h19A3.5 3.5 0 0 1 29 10.5v3a2.5 2.5 0 0 0 0 5v3A3.5 3.5 0 0 1 25.5 25h-19A3.5 3.5 0 0 1 3 21.5v-3a2.5 2.5 0 0 0 0-5v-3A3.5 3.5 0 0 1 6.5 7Z"
                fill="currentColor"
                fillOpacity="0.14"
                stroke="currentColor"
                strokeWidth="1.9"
                strokeLinejoin="round"
            />
            <rect x="7.75" y="11.75" width="8" height="8" rx="1.6" stroke="currentColor" strokeWidth="1.8" />
            <rect x="10.5" y="14.5" width="2.5" height="2.5" rx="0.6" fill="currentColor" />
            <path
                d="M19.5 10.5v2M19.5 15v2M19.5 19.5v2"
                stroke="currentColor"
                strokeOpacity="0.55"
                strokeWidth="1.65"
                strokeLinecap="round"
            />
            <path
                d="M22.2 16.1l1.55 1.6 2.85-3.4"
                stroke="currentColor"
                strokeWidth="1.9"
                strokeLinecap="round"
                strokeLinejoin="round"
            />
        </svg>
    );
}
