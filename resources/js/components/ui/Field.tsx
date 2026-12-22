import { AlertCircle, Eye, EyeOff } from 'lucide-react';
import {
    createContext,
    useContext,
    useId,
    useState,
    type InputHTMLAttributes,
    type ReactNode,
    type Ref,
    type SelectHTMLAttributes,
    type TextareaHTMLAttributes,
} from 'react';

import { cn } from './cn';

interface FieldContextValue {
    id: string;
    describedBy?: string;
    invalid: boolean;
}

const FieldContext = createContext<FieldContextValue | null>(null);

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

function mergeDescribedBy(contextValue?: string, propValue?: string): string | undefined {
    const merged = [contextValue, propValue].filter(Boolean).join(' ').trim();
    return merged.length > 0 ? merged : undefined;
}

export interface FieldProps {
    id?: string;
    label: ReactNode;
    labelMeta?: ReactNode;
    hint?: string;
    error?: string;
    className?: string;
    children: ReactNode;
}

export function Field({ id, label, labelMeta, hint, error, className, children }: FieldProps) {
    const autoId = useId();
    const inputId = id ?? autoId;
    const hintId = `${inputId}-hint`;
    const errorId = `${inputId}-error`;
    const describedBy = [hint && !error ? hintId : null, error ? errorId : null].filter(Boolean).join(' ') || undefined;

    return (
        <div className={cn('block', className)}>
            <div className="mb-1.5 flex items-center justify-between gap-2 text-xs font-medium text-ink-secondary">
                <label htmlFor={inputId}>{label}</label>
                {labelMeta}
            </div>
            <FieldContext.Provider value={{ id: inputId, describedBy, invalid: Boolean(error) }}>
                {children}
            </FieldContext.Provider>
            {hint && !error && (
                <p id={hintId} className="mt-1 text-xs text-ink-subtle">
                    {hint}
                </p>
            )}
            {error && (
                <p id={errorId} className="mt-1 flex items-start gap-1.5 text-xs text-danger-soft">
                    <AlertCircle aria-hidden="true" className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                    <span>{error}</span>
                </p>
            )}
        </div>
    );
}

export interface InputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'size'> {
    controlSize?: 'sm' | 'md';
    mono?: boolean;
    invalid?: boolean;
    ref?: Ref<HTMLInputElement>;
}

export function Input({
    controlSize = 'md',
    mono = false,
    invalid = false,
    className,
    id,
    'aria-describedby': ariaDescribedBy,
    'aria-invalid': ariaInvalid,
    ...props
}: InputProps) {
    const field = useContext(FieldContext);
    const isInvalid = invalid || Boolean(field?.invalid);
    const resolvedInvalid = ariaInvalid ?? (isInvalid ? true : false);

    return (
        <input
            id={id ?? field?.id}
            aria-invalid={resolvedInvalid}
            aria-describedby={mergeDescribedBy(field?.describedBy, ariaDescribedBy)}
            className={controlClasses({ size: controlSize, mono, invalid: isInvalid, className })}
            {...props}
        />
    );
}

export type PasswordInputProps = Omit<InputProps, 'type'>;

export function PasswordInput({ className, ...props }: PasswordInputProps) {
    const [visible, setVisible] = useState(false);
    const warningId = useId();

    return (
        <div className="relative">
            <Input type={visible ? 'text' : 'password'} className={cn('pr-10', className)} {...props} />
            <button
                type="button"
                aria-pressed={visible}
                aria-label={visible ? 'Hide password' : 'Show password'}
                aria-describedby={warningId}
                disabled={props.disabled}
                onClick={() => setVisible((current) => !current)}
                className="absolute top-1/2 right-1.5 flex h-7 w-7 -translate-y-1/2 cursor-pointer items-center justify-center rounded-lg text-ink-muted transition-colors hover:bg-surface-elevated hover:text-ink focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60 disabled:cursor-not-allowed disabled:opacity-50"
            >
                {visible ? (
                    <EyeOff aria-hidden="true" className="h-4 w-4" />
                ) : (
                    <Eye aria-hidden="true" className="h-4 w-4" />
                )}
            </button>
            <span id={warningId} className="sr-only">
                Warning: this will display your password on the screen.
            </span>
        </div>
    );
}

export interface FileInputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'type' | 'size'> {
    invalid?: boolean;
    ref?: Ref<HTMLInputElement>;
}

export function FileInput({
    invalid = false,
    className,
    id,
    'aria-describedby': ariaDescribedBy,
    'aria-invalid': ariaInvalid,
    ...props
}: FileInputProps) {
    const field = useContext(FieldContext);
    const isInvalid = invalid || Boolean(field?.invalid);
    const resolvedInvalid = ariaInvalid ?? (isInvalid ? true : false);

    return (
        <input
            type="file"
            id={id ?? field?.id}
            aria-invalid={resolvedInvalid}
            aria-describedby={mergeDescribedBy(field?.describedBy, ariaDescribedBy)}
            className={cn(
                'block w-full cursor-pointer rounded-xl border bg-surface-inset px-3 py-2 text-xs text-ink-secondary',
                'file:mr-3 file:cursor-pointer file:rounded-lg file:border file:border-line-strong file:bg-surface-elevated file:px-2.5 file:py-1 file:text-xs file:font-medium file:text-ink hover:file:border-ink-subtle',
                'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60',
                'disabled:cursor-not-allowed disabled:opacity-50',
                isInvalid ? 'border-danger/70' : 'border-line-strong',
                className,
            )}
            {...props}
        />
    );
}

export interface TextareaProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
    controlSize?: 'sm' | 'md';
    invalid?: boolean;
    ref?: Ref<HTMLTextAreaElement>;
}

export function Textarea({
    controlSize = 'md',
    invalid = false,
    className,
    id,
    'aria-describedby': ariaDescribedBy,
    'aria-invalid': ariaInvalid,
    ...props
}: TextareaProps) {
    const field = useContext(FieldContext);
    const isInvalid = invalid || Boolean(field?.invalid);
    const resolvedInvalid = ariaInvalid ?? (isInvalid ? true : false);

    return (
        <textarea
            id={id ?? field?.id}
            aria-invalid={resolvedInvalid}
            aria-describedby={mergeDescribedBy(field?.describedBy, ariaDescribedBy)}
            className={controlClasses({ size: controlSize, invalid: isInvalid, className })}
            {...props}
        />
    );
}

export interface SelectProps extends Omit<SelectHTMLAttributes<HTMLSelectElement>, 'size'> {
    controlSize?: 'sm' | 'md';
    invalid?: boolean;
    ref?: Ref<HTMLSelectElement>;
}

export function Select({
    controlSize = 'md',
    invalid = false,
    className,
    children,
    id,
    'aria-describedby': ariaDescribedBy,
    'aria-invalid': ariaInvalid,
    ...props
}: SelectProps) {
    const field = useContext(FieldContext);
    const isInvalid = invalid || Boolean(field?.invalid);
    const resolvedInvalid = ariaInvalid ?? (isInvalid ? true : false);

    return (
        <select
            id={id ?? field?.id}
            aria-invalid={resolvedInvalid}
            aria-describedby={mergeDescribedBy(field?.describedBy, ariaDescribedBy)}
            className={controlClasses({ size: controlSize, invalid: isInvalid, className })}
            {...props}
        >
            {children}
        </select>
    );
}
