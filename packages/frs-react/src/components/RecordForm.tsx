import { useForm } from '@inertiajs/react';
import type { FormEvent, ReactNode } from 'react';

import type { Field, FormSchema, RecordData } from '../types';
import { Button, ButtonLink } from './Button';

type FieldValue = string | number | boolean | null;

const spans: Record<number, string> = { 1: 'sm:col-span-1', 2: 'sm:col-span-2', 3: 'sm:col-span-3', 4: 'sm:col-span-4' };
const grids: Record<number, string> = { 1: 'sm:grid-cols-1', 2: 'sm:grid-cols-2', 3: 'sm:grid-cols-3', 4: 'sm:grid-cols-4' };

const inputClasses =
    'block w-full rounded-lg border-0 px-3 py-2 text-sm text-gray-950 shadow-sm ring-1 ring-gray-300 ring-inset placeholder:text-gray-400 focus:ring-2 focus:ring-(--frs-primary-600) disabled:bg-gray-50 disabled:text-gray-500';

type Props = {
    schema: FormSchema;
    record: RecordData;
    action: string;
    method: 'post' | 'put';
    submitLabel: string;
    cancelUrl: string;
    extraActions?: ReactNode;
};

export function RecordForm({ schema, record, action, method, submitLabel, cancelUrl, extraActions }: Props) {
    const form = useForm<Record<string, FieldValue>>(record as Record<string, FieldValue>);

    function submit(event: FormEvent) {
        event.preventDefault();
        form.submit(method, action, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="space-y-6">
            <div className={`grid grid-cols-1 gap-6 rounded-xl bg-white p-6 shadow-sm ring-1 ring-gray-950/5 ${grids[schema.columns] ?? grids[2]}`}>
                {schema.fields.map((field) => (
                    <div key={field.name} className={field.columnSpan >= schema.columns ? 'sm:col-span-full' : (spans[field.columnSpan] ?? '')}>
                        <FieldInput
                            field={field}
                            value={form.data[field.name]}
                            error={(form.errors as Record<string, string | undefined>)[field.name]}
                            onChange={(value) => form.setData(field.name, value as FieldValue)}
                        />
                    </div>
                ))}
            </div>
            <div className="flex flex-wrap items-center gap-3">
                <Button type="submit" disabled={form.processing}>
                    {form.processing ? 'Saving…' : submitLabel}
                </Button>
                {extraActions}
                <ButtonLink href={cancelUrl} variant="secondary">
                    Cancel
                </ButtonLink>
            </div>
        </form>
    );
}

type FieldProps = { field: Field; value: unknown; error?: string; onChange: (value: unknown) => void };

function FieldInput({ field, value, error, onChange }: FieldProps) {
    const id = `field-${field.name}`;
    const describedBy = error ? `${id}-error` : field.helperText ? `${id}-help` : undefined;
    const invalid = error ? 'ring-rose-500 focus:ring-rose-500' : '';

    if (field.kind === 'toggle') {
        const checked = Boolean(value);
        return (
            <div className="flex items-start gap-3">
                <button
                    id={id}
                    type="button"
                    role="switch"
                    aria-checked={checked}
                    aria-describedby={describedBy}
                    disabled={field.disabled}
                    onClick={() => onChange(!checked)}
                    className={`relative mt-0.5 inline-flex h-6 w-11 shrink-0 rounded-full transition-colors ${checked ? 'bg-(--frs-primary-600)' : 'bg-gray-200'}`}
                >
                    <span className={`inline-block size-5 translate-y-0.5 rounded-full bg-white shadow transition-transform ${checked ? 'translate-x-5.5' : 'translate-x-0.5'}`} />
                </button>
                <div>
                    <label htmlFor={id} className="text-sm font-medium text-gray-950">
                        {field.label}
                    </label>
                    <Hint id={id} field={field} error={error} />
                </div>
            </div>
        );
    }

    const text = value === null || value === undefined ? '' : String(value);
    const common = {
        id,
        name: field.name,
        required: field.required,
        disabled: field.disabled,
        placeholder: field.placeholder,
        'aria-invalid': Boolean(error),
        'aria-describedby': describedBy,
    };

    let control: ReactNode;
    switch (field.kind) {
        case 'textarea':
            control = (
                <textarea {...common} rows={field.rows ?? 4} maxLength={field.maxLength} value={text} onChange={(event) => onChange(event.target.value)} className={`${inputClasses} ${invalid}`} />
            );
            break;
        case 'select':
            control = (
                <select {...common} value={text} onChange={(event) => onChange(event.target.value === '' ? null : field.numericOptions ? Number(event.target.value) : event.target.value)} className={`${inputClasses} ${invalid}`}>
                    <option value="">Select an option</option>
                    {field.options?.map((option) => (
                        <option key={option.value} value={option.value}>
                            {option.label}
                        </option>
                    ))}
                </select>
            );
            break;
        default: {
            const type = { text: 'text', email: 'email', password: 'password', number: 'number', date: 'date', date_time: 'datetime-local' }[field.kind] ?? 'text';
            control = (
                <div className={`flex rounded-lg ${field.prefix || field.suffix ? 'shadow-sm' : ''}`}>
                    {field.prefix && <span className="inline-flex items-center rounded-l-lg bg-gray-50 px-3 text-sm text-gray-500 ring-1 ring-gray-300 ring-inset">{field.prefix}</span>}
                    <input
                        {...common}
                        type={type}
                        value={field.kind === 'date' ? text.slice(0, 10) : text}
                        min={field.min}
                        max={field.max}
                        step={field.step ?? (field.kind === 'number' ? 'any' : undefined)}
                        minLength={field.minLength}
                        maxLength={field.maxLength}
                        autoComplete={field.kind === 'password' ? 'new-password' : undefined}
                        onChange={(event) => onChange(field.kind === 'number' && event.target.value !== '' ? Number(event.target.value) : event.target.value)}
                        className={`${inputClasses} ${invalid} ${field.prefix ? 'rounded-l-none' : ''} ${field.suffix ? 'rounded-r-none' : ''}`}
                    />
                    {field.suffix && <span className="inline-flex items-center rounded-r-lg bg-gray-50 px-3 text-sm text-gray-500 ring-1 ring-gray-300 ring-inset">{field.suffix}</span>}
                </div>
            );
        }
    }

    return (
        <div>
            <label htmlFor={id} className="mb-2 block text-sm font-medium text-gray-950">
                {field.label}
                {field.required && <span className="ml-0.5 text-rose-600">*</span>}
            </label>
            {control}
            <Hint id={id} field={field} error={error} />
        </div>
    );
}

function Hint({ id, field, error }: { id: string; field: Field; error?: string }) {
    if (error) {
        return (
            <p id={`${id}-error`} className="mt-2 text-sm text-rose-600">
                {error}
            </p>
        );
    }
    return field.helperText ? (
        <p id={`${id}-help`} className="mt-2 text-sm text-gray-500">
            {field.helperText}
        </p>
    ) : null;
}
