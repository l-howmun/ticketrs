import { useEffect, useId, useRef, type ReactNode } from 'react';

import { Button } from './Button';

export interface ConfirmDialogProps {
    open: boolean;
    onClose: () => void;
    onConfirm: () => void;
    title: string;
    description: string;
    confirmLabel: string;
    cancelLabel?: string;
    confirmVariant?: 'danger' | 'primary';
    processing?: boolean;
    children?: ReactNode;
}

const closedByAttr = { closedby: 'any' } as Record<string, string>;

function isOutsideDialog(event: PointerEvent, dialog: HTMLDialogElement): boolean {
    const rect = dialog.getBoundingClientRect();
    return (
        event.clientX < rect.left ||
        event.clientX > rect.right ||
        event.clientY < rect.top ||
        event.clientY > rect.bottom
    );
}

export function ConfirmDialog({
    open,
    onClose,
    onConfirm,
    title,
    description,
    confirmLabel,
    cancelLabel = 'Cancel',
    confirmVariant = 'danger',
    processing = false,
    children,
}: ConfirmDialogProps) {
    const dialogRef = useRef<HTMLDialogElement | null>(null);
    const titleId = useId();
    const descId = useId();

    useEffect(() => {
        const dialog = dialogRef.current;
        if (!dialog) {
            return;
        }

        if (open && !dialog.open) {
            dialog.showModal();
        } else if (!open && dialog.open) {
            dialog.close();
        }
    }, [open]);

    useEffect(() => {
        const dialog = dialogRef.current;
        if (!dialog || 'closedBy' in HTMLDialogElement.prototype) {
            return;
        }

        let pressedOutside = false;

        const handlePointerDown = (event: PointerEvent) => {
            pressedOutside = isOutsideDialog(event, dialog);
        };

        const handlePointerUp = (event: PointerEvent) => {
            if (pressedOutside && isOutsideDialog(event, dialog)) {
                dialog.close();
            }
            pressedOutside = false;
        };

        dialog.addEventListener('pointerdown', handlePointerDown);
        dialog.addEventListener('pointerup', handlePointerUp);

        return () => {
            dialog.removeEventListener('pointerdown', handlePointerDown);
            dialog.removeEventListener('pointerup', handlePointerUp);
        };
    }, []);

    return (
        <dialog
            ref={dialogRef}
            aria-labelledby={titleId}
            aria-describedby={descId}
            {...closedByAttr}
            onClose={() => {
                if (dialogRef.current) {
                    dialogRef.current.returnValue = '';
                }
                onClose();
            }}
            className="m-auto w-[min(100%-2rem,28rem)] rounded-2xl border border-line-strong bg-surface-elevated p-6 text-left text-ink shadow-2xl"
        >
            <h1 id={titleId} className="text-lg font-semibold tracking-tight text-ink">
                {title}
            </h1>
            <p id={descId} className="mt-2 text-sm leading-relaxed text-ink-muted">
                {description}
            </p>
            {children && <div className="mt-4">{children}</div>}
            <div className="mt-6 flex flex-wrap items-center justify-end gap-2.5">
                <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    autoFocus
                    disabled={processing}
                    onClick={() => dialogRef.current?.close()}
                >
                    {cancelLabel}
                </Button>
                <Button type="button" variant={confirmVariant} size="sm" disabled={processing} onClick={onConfirm}>
                    {processing ? 'Working...' : confirmLabel}
                </Button>
            </div>
        </dialog>
    );
}
