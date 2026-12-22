import type { EventQuestion } from '../types/ticketing';
import { Field, Input, Select } from './ui';

interface Props {
    questions: EventQuestion[];
    answers: Record<string, string>;
    errors: Record<string, string | undefined>;
    onChange: (questionId: number, value: string) => void;
}

export default function RegistrationQuestionsFields({ questions, answers, errors, onChange }: Props) {
    if (questions.length === 0) {
        return null;
    }

    return (
        <div className="space-y-4 border-t border-line pt-4">
            <p className="text-[11px] font-semibold uppercase tracking-wider text-ink-muted">Attendee Questions</p>

            {questions.map((question) => {
                const key = String(question.id);
                const value = answers[key] ?? '';
                const error = errors[`answers.${question.id}`];
                const label = (
                    <>
                        {question.label}
                        {question.is_required ? (
                            <span className="ml-1 text-danger-soft">*</span>
                        ) : (
                            <span className="ml-1.5 font-normal text-ink-subtle">(optional)</span>
                        )}
                    </>
                );

                if (question.field_type === 'select') {
                    return (
                        <Field key={question.id} label={label} error={error}>
                            <Select
                                required={question.is_required}
                                value={value}
                                invalid={Boolean(error)}
                                onChange={(e) => onChange(question.id, e.target.value)}
                            >
                                <option value="">Select an option...</option>
                                {question.options.map((option) => (
                                    <option key={option} value={option}>
                                        {option}
                                    </option>
                                ))}
                            </Select>
                        </Field>
                    );
                }

                if (question.field_type === 'checkbox') {
                    const checked = value === 'true' || value === '1' || value.toLowerCase() === 'yes';

                    return (
                        <div key={question.id}>
                            <label className="flex cursor-pointer items-start gap-2.5 rounded-xl border border-line-strong bg-surface-inset px-3.5 py-2.5 text-sm text-ink-secondary transition-colors hover:border-ink-subtle">
                                <input
                                    type="checkbox"
                                    required={question.is_required}
                                    checked={checked}
                                    onChange={(e) => onChange(question.id, e.target.checked ? 'true' : 'false')}
                                    className="mt-0.5 h-4 w-4 shrink-0 rounded border-line-strong bg-surface-inset accent-brand focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                                />
                                <span>
                                    {question.label}
                                    {question.is_required && <span className="ml-1 text-danger-soft">*</span>}
                                </span>
                            </label>
                            {error && <span className="mt-1 block text-xs text-danger-soft">{error}</span>}
                        </div>
                    );
                }

                return (
                    <Field key={question.id} label={label} error={error}>
                        <Input
                            type="text"
                            maxLength={500}
                            required={question.is_required}
                            value={value}
                            invalid={Boolean(error)}
                            onChange={(e) => onChange(question.id, e.target.value)}
                            placeholder="Your answer"
                        />
                    </Field>
                );
            })}
        </div>
    );
}
