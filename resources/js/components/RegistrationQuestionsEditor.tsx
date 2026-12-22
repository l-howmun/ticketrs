import { router, useForm } from '@inertiajs/react';
import { Pencil, Plus, Trash2, X } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import type { EventQuestion, QuestionFieldType } from '../types/ticketing';
import { Badge, Button, Card, Field, Input, SectionLabel, Select } from './ui';

const MAX_QUESTIONS = 15;
const MIN_SELECT_OPTIONS = 2;
const MAX_SELECT_OPTIONS = 20;

interface Props {
    eventSlug: string;
    questions: EventQuestion[];
}

interface QuestionFormData {
    label: string;
    field_type: QuestionFieldType;
    options: string[];
    is_required: boolean;
    sort_order: string;
}

const FIELD_TYPE_LABELS: Record<QuestionFieldType, string> = {
    text: 'Short Text',
    select: 'Dropdown',
    checkbox: 'Checkbox',
};

function makeEmptyForm(nextSortOrder: number): QuestionFormData {
    return {
        label: '',
        field_type: 'text',
        options: ['', ''],
        is_required: false,
        sort_order: String(nextSortOrder),
    };
}

export default function RegistrationQuestionsEditor({ eventSlug, questions }: Props) {
    const [editingId, setEditingId] = useState<number | null>(null);
    const [confirmDeleteId, setConfirmDeleteId] = useState<number | null>(null);
    const [deletingId, setDeletingId] = useState<number | null>(null);

    const nextSortOrder = questions.length > 0 ? Math.max(...questions.map((question) => question.sort_order)) + 1 : 0;

    const { data, setData, transform, post, put, processing, errors, clearErrors } = useForm<QuestionFormData>(
        makeEmptyForm(nextSortOrder),
    );
    const formErrors = errors as Record<string, string | undefined>;
    const isEditing = editingId !== null;
    const atLimit = questions.length >= MAX_QUESTIONS;

    function startEdit(question: EventQuestion) {
        clearErrors();
        setConfirmDeleteId(null);
        setEditingId(question.id);
        setData({
            label: question.label,
            field_type: question.field_type,
            options: question.options.length >= MIN_SELECT_OPTIONS ? [...question.options] : ['', ''],
            is_required: question.is_required,
            sort_order: String(question.sort_order),
        });
    }

    function resetForm(sortOrder = nextSortOrder) {
        clearErrors();
        setEditingId(null);
        setData(makeEmptyForm(sortOrder));
    }

    function handleOptionChange(index: number, value: string) {
        const updated = [...data.options];
        updated[index] = value;
        setData('options', updated);
    }

    function addOption() {
        if (data.options.length >= MAX_SELECT_OPTIONS) {
            return;
        }
        setData('options', [...data.options, '']);
    }

    function removeOption(index: number) {
        if (data.options.length <= MIN_SELECT_OPTIONS) {
            return;
        }
        setData(
            'options',
            data.options.filter((_, idx) => idx !== index),
        );
    }

    function handleSubmit(e: FormEvent) {
        e.preventDefault();

        transform((current) => {
            const parsedSort = Number.parseInt(current.sort_order, 10);
            return {
                label: current.label,
                field_type: current.field_type,
                options: current.field_type === 'select' ? current.options : [],
                is_required: current.is_required,
                sort_order: Number.isNaN(parsedSort) ? null : parsedSort,
            };
        });

        if (isEditing && editingId !== null) {
            put(`/dashboard/events/${eventSlug}/questions/${editingId}`, {
                preserveScroll: true,
                onSuccess: () => resetForm(nextSortOrder),
            });
            return;
        }

        post(`/dashboard/events/${eventSlug}/questions`, {
            preserveScroll: true,
            onSuccess: () => resetForm(nextSortOrder + 1),
        });
    }

    function deleteQuestion(questionId: number) {
        setDeletingId(questionId);
        router.delete(`/dashboard/events/${eventSlug}/questions/${questionId}`, {
            preserveScroll: true,
            onFinish: () => {
                setDeletingId(null);
                setConfirmDeleteId(null);
                if (editingId === questionId) {
                    resetForm(nextSortOrder);
                }
            },
        });
    }

    return (
        <Card padding="md" className="p-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                    <SectionLabel>Registration Questions</SectionLabel>
                    <p className="mt-1 text-xs text-ink-muted">
                        Collect dietary notes, t-shirt sizes, or confirmations during checkout. Answers export as CSV
                        columns.
                    </p>
                </div>
                <Badge tone={atLimit ? 'warning' : 'neutral'} mono>
                    {questions.length}/{MAX_QUESTIONS}
                </Badge>
            </div>

            {questions.length > 0 ? (
                <div className="mt-4 divide-y divide-line/80 rounded-xl border border-line bg-surface-inset">
                    {questions.map((question) => {
                        const isConfirming = confirmDeleteId === question.id;
                        const isCurrentEdit = editingId === question.id;

                        return (
                            <div
                                key={question.id}
                                className="flex flex-wrap items-start justify-between gap-3 px-4 py-3"
                            >
                                <div className="min-w-0 flex-1 space-y-1.5">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="text-sm font-medium text-ink">{question.label}</span>
                                        <Badge tone="neutral">{FIELD_TYPE_LABELS[question.field_type]}</Badge>
                                        {question.is_required && <Badge tone="warning">Required</Badge>}
                                        <Badge tone="neutral" mono>
                                            #{question.sort_order}
                                        </Badge>
                                        {isCurrentEdit && <Badge tone="brand">Editing</Badge>}
                                    </div>

                                    {question.field_type === 'select' && question.options.length > 0 && (
                                        <div className="flex flex-wrap gap-1.5">
                                            {question.options.map((option) => (
                                                <span
                                                    key={option}
                                                    className="rounded-lg border border-line bg-surface px-2 py-0.5 text-[11px] text-ink-secondary"
                                                >
                                                    {option}
                                                </span>
                                            ))}
                                        </div>
                                    )}
                                </div>

                                <div className="flex shrink-0 items-center gap-1.5">
                                    <Button
                                        variant="subtle"
                                        size="xs"
                                        onClick={() => startEdit(question)}
                                        aria-label={`Edit question ${question.label}`}
                                    >
                                        <Pencil className="h-3 w-3" />
                                        <span>Edit</span>
                                    </Button>

                                    {isConfirming ? (
                                        <>
                                            <Button
                                                variant="danger"
                                                size="xs"
                                                disabled={deletingId === question.id}
                                                onClick={() => deleteQuestion(question.id)}
                                            >
                                                <span>{deletingId === question.id ? 'Removing...' : 'Confirm'}</span>
                                            </Button>
                                            <Button variant="ghost" size="xs" onClick={() => setConfirmDeleteId(null)}>
                                                <span>Cancel</span>
                                            </Button>
                                        </>
                                    ) : (
                                        <Button
                                            variant="danger-ghost"
                                            size="xs"
                                            onClick={() => setConfirmDeleteId(question.id)}
                                            aria-label={`Delete question ${question.label}`}
                                        >
                                            <Trash2 className="h-3 w-3" />
                                            <span>Delete</span>
                                        </Button>
                                    )}
                                </div>
                            </div>
                        );
                    })}
                </div>
            ) : (
                <div className="mt-4 rounded-xl border border-dashed border-line bg-surface-inset px-4 py-5 text-center text-xs text-ink-subtle">
                    No custom questions yet. Add up to {MAX_QUESTIONS} fields below to appear on the public checkout
                    form.
                </div>
            )}

            <form onSubmit={handleSubmit} className="mt-5 space-y-4 border-t border-line pt-4">
                <div className="flex items-center justify-between gap-2">
                    <h3 className="text-xs font-semibold text-ink-secondary">
                        {isEditing ? 'Edit Question' : 'Add Registration Question'}
                    </h3>
                    {isEditing && (
                        <Button variant="ghost" size="xs" onClick={() => resetForm(nextSortOrder)}>
                            <X className="h-3 w-3" />
                            <span>Cancel Edit</span>
                        </Button>
                    )}
                </div>

                <div className="grid gap-3 sm:grid-cols-6">
                    <div className="sm:col-span-3">
                        <Field label="Question Label" error={formErrors.label}>
                            <Input
                                controlSize="sm"
                                type="text"
                                maxLength={160}
                                required
                                value={data.label}
                                invalid={Boolean(formErrors.label)}
                                onChange={(e) => setData('label', e.target.value)}
                                placeholder="e.g. Dietary preference"
                            />
                        </Field>
                    </div>

                    <div className="sm:col-span-2">
                        <Field label="Field Type" error={formErrors.field_type}>
                            <Select
                                controlSize="sm"
                                value={data.field_type}
                                invalid={Boolean(formErrors.field_type)}
                                onChange={(e) => {
                                    const nextType = e.target.value as QuestionFieldType;
                                    setData((current) => ({
                                        ...current,
                                        field_type: nextType,
                                        options:
                                            nextType === 'select' && current.options.length < MIN_SELECT_OPTIONS
                                                ? ['', '']
                                                : current.options,
                                    }));
                                }}
                            >
                                <option value="text">Short Text</option>
                                <option value="select">Dropdown Select</option>
                                <option value="checkbox">Checkbox</option>
                            </Select>
                        </Field>
                    </div>

                    <div className="sm:col-span-1">
                        <Field label="Order" error={formErrors.sort_order}>
                            <Input
                                controlSize="sm"
                                mono
                                type="number"
                                value={data.sort_order}
                                invalid={Boolean(formErrors.sort_order)}
                                onChange={(e) => setData('sort_order', e.target.value)}
                            />
                        </Field>
                    </div>
                </div>

                {data.field_type === 'select' && (
                    <div className="space-y-2.5 rounded-xl border border-line bg-surface-inset p-3.5">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <span className="text-xs font-medium text-ink-secondary">
                                Dropdown Options ({MIN_SELECT_OPTIONS}–{MAX_SELECT_OPTIONS} unique)
                            </span>
                            <Button
                                variant="secondary"
                                size="xs"
                                disabled={data.options.length >= MAX_SELECT_OPTIONS}
                                onClick={addOption}
                            >
                                <Plus className="h-3 w-3" />
                                <span>Add Option</span>
                            </Button>
                        </div>

                        <div className="space-y-2">
                            {data.options.map((option, index) => {
                                const optionError = formErrors[`options.${index}`];
                                return (
                                    <div key={index}>
                                        <div className="flex items-center gap-2">
                                            <Input
                                                controlSize="sm"
                                                type="text"
                                                maxLength={100}
                                                value={option}
                                                invalid={Boolean(formErrors.options || optionError)}
                                                onChange={(e) => handleOptionChange(index, e.target.value)}
                                                placeholder={`Option ${index + 1}`}
                                            />
                                            <Button
                                                variant="danger-ghost"
                                                size="icon"
                                                disabled={data.options.length <= MIN_SELECT_OPTIONS}
                                                onClick={() => removeOption(index)}
                                                aria-label={`Remove option ${index + 1}`}
                                            >
                                                <X className="h-3.5 w-3.5" />
                                            </Button>
                                        </div>
                                        {optionError && <p className="mt-1 text-xs text-danger-soft">{optionError}</p>}
                                    </div>
                                );
                            })}
                        </div>

                        {formErrors.options && <p className="text-xs text-danger-soft">{formErrors.options}</p>}
                    </div>
                )}

                <div className="flex flex-wrap items-center justify-between gap-3">
                    <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-ink-secondary">
                        <input
                            type="checkbox"
                            checked={data.is_required}
                            onChange={(e) => setData('is_required', e.target.checked)}
                            className="h-4 w-4 rounded border-line-strong bg-surface-inset accent-brand focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                        />
                        <span>Required before checkout</span>
                    </label>

                    <Button type="submit" variant="primary" size="sm" disabled={processing || (!isEditing && atLimit)}>
                        {!isEditing && <Plus className="h-3.5 w-3.5" />}
                        <span>
                            {processing
                                ? isEditing
                                    ? 'Saving...'
                                    : 'Adding...'
                                : isEditing
                                  ? 'Save Question'
                                  : atLimit
                                    ? 'Question Limit Reached'
                                    : 'Add Question'}
                        </span>
                    </Button>
                </div>
            </form>
        </Card>
    );
}
