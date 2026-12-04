import { useForm } from '@inertiajs/react';
import { type FormEvent, type ReactNode, useState } from 'react';

import type { Field, FormSchema, LayoutKind, RecordData } from '../types';
import { Icon } from './Icon';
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

    const errors = form.errors as Record<string, string | undefined>;

    function submit(event: FormEvent) {
        event.preventDefault();
        form.submit(method, action, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="space-y-6">
            <Components
                fields={schema.fields}
                columns={schema.columns}
                card
                render={(field) => (
                    <FieldInput
                        field={field}
                        value={form.data[field.name]}
                        error={errors[field.name]}
                        onChange={(value) => form.setData(field.name, value as FieldValue)}
                    />
                )}
                errors={errors}
            />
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

const layouts: LayoutKind[] = ['section', 'grid', 'fieldset', 'tabs', 'tab'];

function isLayout(field: Field): boolean {
    return (layouts as string[]).includes(field.kind);
}

function leafNames(field: Field): string[] {
    return isLayout(field) ? (field.schema ?? []).flatMap(leafNames) : [field.name];
}

function spanClass(field: Field, columns: number): string {
    return field.columnSpan >= columns ? 'sm:col-span-full' : (spans[field.columnSpan] ?? '');
}

type ComponentsProps = {
    fields: Field[];
    columns: number;
    card?: boolean;
    errors: Record<string, string | undefined>;
    render: (field: Field) => ReactNode;
};

/** Lays out fields in a grid, wrapping runs of plain fields in a card at the top level. */
function Components({ fields, columns, card = false, errors, render }: ComponentsProps) {
    const groups: { layout: boolean; fields: Field[] }[] = [];
    for (const field of fields) {
        const layout = isLayout(field);
        const last = groups[groups.length - 1];
        if (card && last && !last.layout && !layout) last.fields.push(field);
        else groups.push({ layout, fields: [field] });
    }

    const grid = (items: Field[]) => (
        <div className={`grid grid-cols-1 gap-6 ${grids[columns] ?? grids[2]}`}>
            {items.map((field) => (
                <div key={field.name} className={spanClass(field, columns)}>
                    {isLayout(field) ? <Layout field={field} errors={errors} render={render} /> : render(field)}
                </div>
            ))}
        </div>
    );

    if (!card) return grid(fields);

    return (
        <div className={`grid grid-cols-1 items-start gap-6 ${grids[columns] ?? grids[2]}`}>
            {groups.map((group, index) =>
                group.layout ? (
                    <div key={group.fields[0].name} className={spanClass(group.fields[0], columns)}>
                        <Layout field={group.fields[0]} errors={errors} render={render} />
                    </div>
                ) : (
                    <div key={`fields-${index}`} className="rounded-xl bg-white p-6 shadow-sm ring-1 ring-gray-950/5 sm:col-span-full">
                        {grid(group.fields)}
                    </div>
                ),
            )}
        </div>
    );
}

function Layout({ field, errors, render }: { field: Field; errors: Record<string, string | undefined>; render: (field: Field) => ReactNode }) {
    const [collapsed, setCollapsed] = useState(field.collapsed);
    const [active, setActive] = useState(0);
    const children = field.schema ?? [];
    const columns = field.columns ?? 1;
    const inner = <Components fields={children} columns={columns} errors={errors} render={render} />;

    switch (field.kind) {
        case 'section':
            return (
                <section className="rounded-xl bg-white shadow-sm ring-1 ring-gray-950/5">
                    <header className={`flex items-start justify-between gap-4 px-6 py-4 ${collapsed ? '' : 'border-b border-gray-200'}`}>
                        <div>
                            <h2 className="text-base font-semibold text-gray-950">{field.label}</h2>
                            {field.description && <p className="mt-1 text-sm text-gray-500">{field.description}</p>}
                        </div>
                        {field.collapsible && (
                            <button type="button" onClick={() => setCollapsed(!collapsed)} className="rounded-lg p-1 text-gray-400 hover:bg-gray-100" aria-expanded={!collapsed}>
                                <span className="sr-only">{collapsed ? 'Expand' : 'Collapse'}</span>
                                <Icon name={collapsed ? 'chevron-down' : 'chevron-up'} className="size-5" />
                            </button>
                        )}
                    </header>
                    {!collapsed && <div className="p-6">{inner}</div>}
                </section>
            );
        case 'fieldset':
            return (
                <fieldset className="rounded-xl border border-gray-200 p-6">
                    <legend className="px-2 text-sm font-medium text-gray-950">{field.label}</legend>
                    {inner}
                </fieldset>
            );
        case 'tabs':
            return (
                <div className="rounded-xl bg-white shadow-sm ring-1 ring-gray-950/5">
                    <nav className="flex gap-1 overflow-x-auto border-b border-gray-200 px-4" role="tablist" aria-label={field.label}>
                        {children.map((tab, index) => {
                            const invalid = leafNames(tab).some((name) => errors[name]);
                            return (
                                <button
                                    key={tab.name}
                                    type="button"
                                    role="tab"
                                    aria-selected={index === active}
                                    onClick={() => setActive(index)}
                                    className={`-mb-px flex items-center gap-2 border-b-2 px-3 py-3 text-sm font-medium whitespace-nowrap ${
                                        index === active ? 'border-(--frs-primary-600) text-(--frs-primary-600)' : 'border-transparent text-gray-500 hover:text-gray-700'
                                    }`}
                                >
                                    {tab.label}
                                    {invalid && <span className="size-2 rounded-full bg-rose-500" aria-label="Has errors" />}
                                </button>
                            );
                        })}
                    </nav>
                    {children.map((tab, index) => (
                        <div key={tab.name} role="tabpanel" hidden={index !== active} className="p-6">
                            <Components fields={tab.schema ?? []} columns={tab.columns ?? 1} errors={errors} render={render} />
                        </div>
                    ))}
                </div>
            );
        default:
            return inner;
    }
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
            const inputTypes: Partial<Record<string, string>> = { email: 'email', password: 'password', number: 'number', date: 'date', date_time: 'datetime-local' };
            const type = inputTypes[field.kind] ?? 'text';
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
