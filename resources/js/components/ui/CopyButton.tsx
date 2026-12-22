import { AlertCircle, Check, Copy } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { Button, type ButtonSize, type ButtonVariant } from './Button';
import { cn } from './cn';

type CopyStatus = 'idle' | 'copied' | 'failed';

function legacyCopy(text: string): boolean {
    if (typeof document === 'undefined') {
        return false;
    }

    const previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const field = document.createElement('textarea');
    field.value = text;
    field.setAttribute('readonly', '');
    field.style.cssText = 'position:fixed;inset-block-start:0;opacity:0';
    document.body.append(field);
    field.select();

    try {
        return document.execCommand('copy');
    } catch {
        return false;
    } finally {
        field.remove();
        previousFocus?.focus({ preventScroll: true });
    }
}

export interface CopyButtonProps {
    value: string;
    label: string;
    copiedLabel?: string;
    failedLabel?: string;
    ariaLabel?: string;
    variant?: ButtonVariant;
    size?: ButtonSize;
    fullWidth?: boolean;
    className?: string;
}

export function CopyButton({
    value,
    label,
    copiedLabel = 'Copied',
    failedLabel = 'Copy failed',
    ariaLabel,
    variant = 'subtle',
    size = 'xs',
    fullWidth = false,
    className,
}: CopyButtonProps) {
    const [status, setStatus] = useState<CopyStatus>('idle');
    const [announcement, setAnnouncement] = useState('');
    const timerRef = useRef<number | null>(null);
    const lastMessageRef = useRef('');

    useEffect(() => {
        return () => {
            if (timerRef.current !== null) {
                window.clearTimeout(timerRef.current);
            }
        };
    }, []);

    function report(ok: boolean) {
        if (timerRef.current !== null) {
            window.clearTimeout(timerRef.current);
        }

        const baseMessage = ok ? copiedLabel : failedLabel;
        const nextMessage = baseMessage === lastMessageRef.current ? `${baseMessage}\u00A0` : baseMessage;
        lastMessageRef.current = nextMessage;

        setStatus(ok ? 'copied' : 'failed');
        setAnnouncement('');
        window.requestAnimationFrame(() => setAnnouncement(nextMessage));

        timerRef.current = window.setTimeout(() => {
            setStatus('idle');
            setAnnouncement('');
            timerRef.current = null;
        }, 2000);
    }

    async function handleCopy() {
        if (!value) {
            return;
        }

        try {
            if (navigator.clipboard?.writeText) {
                await navigator.clipboard.writeText(value);
                report(true);
                return;
            }
        } catch {
            // Fall through to legacy execCommand fallback.
        }

        report(legacyCopy(value));
    }

    return (
        <span className={cn('inline-flex', fullWidth && 'w-full')}>
            <Button
                type="button"
                variant={variant}
                size={size}
                fullWidth={fullWidth}
                aria-label={ariaLabel}
                className={className}
                onClick={() => void handleCopy()}
            >
                {status === 'copied' ? (
                    <>
                        <Check aria-hidden="true" className="h-3.5 w-3.5 text-brand-text" />
                        <span>{copiedLabel}</span>
                    </>
                ) : status === 'failed' ? (
                    <>
                        <AlertCircle aria-hidden="true" className="h-3.5 w-3.5 text-danger-soft" />
                        <span>{failedLabel}</span>
                    </>
                ) : (
                    <>
                        <Copy aria-hidden="true" className="h-3.5 w-3.5" />
                        <span>{label}</span>
                    </>
                )}
            </Button>
            <span role="status" aria-live="polite" className="sr-only">
                {announcement}
            </span>
        </span>
    );
}
