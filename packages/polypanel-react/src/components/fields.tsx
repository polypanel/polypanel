import { type ChangeEvent, type ReactNode, useContext, useRef, useState } from 'react';

import { registry } from '../registry';
import type { Field, SelectOption } from '../types';
import { shows } from './conditions';
import { useT } from './i18n';
import { Icon } from './Icon';
import { PasswordInput } from './password';
import { Combobox } from './combobox';
import { CreateOption } from './createOption';
import { RichEditor } from './richEditor';
import { LiveContext, typedKinds } from './live';
import { FileUpload } from './upload';
import { CodeEditor, MorphToSelect, OneTimeCode, Slider, TableSelect, ToggleButtons } from './moreFields';

export type FieldValue = string | number | boolean | null | FieldValue[] | { [key: string]: FieldValue };

export const inputClasses =
    'block w-full rounded-lg border-0 px-3 py-2 text-sm text-gray-950 shadow-sm ring-1 ring-gray-300 ring-inset placeholder:text-gray-400 focus:ring-2 focus:ring-(--polypanel-primary-600) disabled:bg-gray-50 disabled:text-gray-500 read-only:bg-gray-50';

/**
 * `input` shaped by `mask`: `9` takes a digit, `a` a letter, `*` either, and any other character of
 * the mask is typed for the user. Characters that don't fit are dropped.
 */
export function applyMask(mask: string, input: string): string {
    const accepts: Record<string, RegExp> = { '9': /[0-9]/, a: /[A-Za-z]/, '*': /[A-Za-z0-9]/ };
    // Eastern Arabic and Persian digits count as the digits they are.
    const typed = [...input.replace(/[٠-٩]/g, (digit) => String(digit.charCodeAt(0) - 0x660)).replace(/[۰-۹]/g, (digit) => String(digit.charCodeAt(0) - 0x6f0))];
    let result = '';
    let at = 0;
    for (const token of mask) {
        if (at >= typed.length) break;
        const accept = accepts[token];
        if (!accept) {
            result += token;
            if (typed[at] === token) at++;
            continue;
        }
        while (at < typed.length && !accept.test(typed[at])) at++;
        if (at >= typed.length) break;
        result += typed[at++];
    }
    return result;
}

/** `template` with each `:name` replaced by `values[name]`, longest names first. */
function fill(template: string, values: Record<string, unknown>): string {
    return Object.keys(values)
        .sort((a, b) => b.length - a.length)
        .reduce((text, name) => text.split(`:${name}`).join(values[name] === null || values[name] === undefined ? '' : String(values[name])), template)
        .trim();
}

const readOnlyKinds = ['text', 'email', 'password', 'number', 'date', 'date_time', 'time', 'textarea', 'color_picker', 'code_editor'];

const checkClasses = 'size-4 rounded border-gray-300 text-(--polypanel-primary-600) focus:ring-(--polypanel-primary-600)';

type Errors = Record<string, string | undefined>;

/** Whether a field, or anything nested under it (such as a repeater item), has an error. */
export function hasError(errors: Errors, name: string): boolean {
    return Object.keys(errors).some((key) => errors[key] && (key === name || key.startsWith(`${name}.`)));
}

/** The value a new field (or repeater item) starts with. */
export function emptyValue(field: Field): FieldValue {
    if (field.default !== undefined && field.default !== null) return field.default as FieldValue;
    switch (field.kind) {
        case 'checkbox_list':
        case 'tags_input':
        case 'repeater':
        case 'builder':
            return [];
        case 'key_value':
            return {};
        case 'file_upload':
            return field.upload?.multiple ? [] : null;
        case 'select':
        case 'toggle_buttons':
            return field.multiple ? [] : null;
        case 'toggle':
        case 'checkbox':
            return false;
        default:
            return null;
    }
}

/** The value fields inside `fields`, through layouts; with `row`, only those that show for it. */
function leaves(fields: Field[], row?: Record<string, FieldValue>): Field[] {
    return fields
        .filter((field) => !row || shows(field, row))
        .flatMap((field) => (field.schema && field.kind !== 'repeater' ? leaves(field.schema, row) : [field]));
}

type FieldProps = {
    field: Field;
    value: unknown;
    error?: string;
    errors?: Errors;
    /** Prefixes the name used for element ids, to keep repeater items apart. */
    path?: string;
    /** Starts element ids, to keep a second form on the page (such as in a modal) apart from the first. */
    idPrefix?: string;
    /** The field's place in the form's schema, such as `variants.photo` in a repeater: what uploads and selects ask the server about. */
    schemaPath?: string;
    /** Keep the label for screen readers only, as in a repeater's table. */
    hideLabel?: boolean;
    onChange: (value: FieldValue) => void;
};

/**
 * A form field. A live field also tells the form's `LiveContext` when it changes (or, with
 * `live: 'blur'`, when focus leaves it with a new value), wherever it is: at the top level, in a
 * repeater item or in a builder block.
 */
export function FieldInput(props: FieldProps) {
    const live = useContext(LiveContext);
    const focused = useRef<unknown>(undefined);
    const { field, value, path, onChange } = props;
    if (!live || !field.live) return <FieldControl {...props} />;
    const at = path ?? field.name;

    if (field.live === 'change') {
        return (
            <FieldControl
                {...props}
                onChange={(next) => {
                    onChange(next);
                    live.update(at, field, value, typedKinds.includes(field.kind));
                }}
            />
        );
    }
    return (
        <div
            onFocus={() => {
                if (focused.current === undefined) focused.current = value;
            }}
            onBlur={(event) => {
                // Only when focus leaves the field, not when it moves inside it.
                if (event.currentTarget.contains(event.relatedTarget as Node | null)) return;
                const old = focused.current;
                focused.current = undefined;
                if (JSON.stringify(old) !== JSON.stringify(value)) live.update(at, field, old, false);
            }}
        >
            <FieldControl {...props} />
        </div>
    );
}

function FieldControl({ field: given, value, error, errors = {}, path, idPrefix = 'field', schemaPath, hideLabel = false, onChange }: FieldProps) {
    const t = useT();
    // Options this select's create option form added.
    const [created, setCreated] = useState<SelectOption[]>([]);
    const withCreated = created.length && given.options ? { ...given, options: [...given.options, ...created] } : given;
    // Only text inputs have a read-only state; other read-only fields show as disabled.
    const field = withCreated.readOnly && !readOnlyKinds.includes(withCreated.kind) ? { ...withCreated, disabled: true } : withCreated;
    const id = `${idPrefix}-${(path ?? field.name).replace(/\./g, '-')}`;
    const describedBy = error ? `${id}-error` : field.helperText ? `${id}-help` : undefined;
    const invalid = error ? 'ring-rose-500 focus:ring-rose-500' : '';

    if (field.kind === 'hidden') return null;

    if (field.kind === 'placeholder') {
        return (
            <div>
                <p className="text-sm font-medium text-gray-950">{t(field.label)}</p>
                <p className="mt-1 text-sm text-gray-500">{field.content ?? (value === null || value === undefined ? '—' : String(value))}</p>
            </div>
        );
    }

    if (field.kind === 'toggle' || field.kind === 'checkbox') {
        const checked = Boolean(value);
        return (
            <div className="flex items-start gap-3">
                {field.kind === 'toggle' ? (
                    <button
                        id={id}
                        type="button"
                        role="switch"
                        aria-checked={checked}
                        aria-describedby={describedBy}
                        disabled={field.disabled}
                        onClick={() => onChange(!checked)}
                        className={`relative mt-0.5 inline-flex h-6 w-11 shrink-0 rounded-full transition-colors ${checked ? 'bg-(--polypanel-primary-600)' : 'bg-gray-200'}`}
                    >
                        <span className={`inline-block size-5 translate-y-0.5 rounded-full bg-white shadow transition-transform ${checked ? 'translate-x-5.5 rtl:-translate-x-5.5' : 'translate-x-0.5 rtl:-translate-x-0.5'}`} />
                    </button>
                ) : (
                    <input id={id} type="checkbox" checked={checked} disabled={field.disabled} aria-describedby={describedBy} onChange={(event) => onChange(event.target.checked)} className={`mt-0.5 ${checkClasses}`} />
                )}
                <div>
                    <label htmlFor={id} className="text-sm font-medium text-gray-950">
                        {t(field.label)}
                        {field.required && <span className="ms-0.5 text-rose-600">*</span>}
                    </label>
                    <Hint id={id} field={field} error={error} />
                </div>
            </div>
        );
    }

    if (field.kind === 'builder') {
        return <Builder field={field} value={Array.isArray(value) ? (value as BlockItem[]) : []} errors={errors} path={path ?? field.name} schemaPath={schemaPath ?? field.name} idPrefix={idPrefix} error={error} onChange={onChange} />;
    }

    if (field.kind === 'repeater') {
        return <Repeater field={field} value={Array.isArray(value) ? (value as Record<string, FieldValue>[]) : []} errors={errors} path={path ?? field.name} schemaPath={schemaPath ?? field.name} idPrefix={idPrefix} error={error} onChange={onChange} />;
    }

    const text = value === null || value === undefined ? '' : String(value);
    const common = {
        id,
        name: field.name,
        required: field.required,
        disabled: field.disabled,
        readOnly: field.readOnly,
        autoFocus: field.autofocus,
        placeholder: field.placeholder ? t(field.placeholder) : field.mask,
        'aria-invalid': Boolean(error),
        'aria-describedby': describedBy,
    };

    let control: ReactNode;
    switch (field.kind) {
        case 'textarea':
            control = <textarea {...common} rows={field.rows ?? 4} maxLength={field.maxLength} value={text} onChange={(event) => onChange(event.target.value)} className={`${inputClasses} ${invalid}`} />;
            break;
        case 'rich_editor':
            control = (
                <RichEditor
                    id={id}
                    value={text}
                    disabled={field.disabled}
                    invalid={invalid}
                    placeholder={field.placeholder ? t(field.placeholder) : undefined}
                    buttons={field.toolbarButtons}
                    describedBy={describedBy}
                    labelledBy={`${id}-label`}
                    onChange={onChange}
                />
            );
            break;
        case 'markdown_editor':
            control = <MarkdownEditor common={common} rows={field.rows ?? 8} value={text} invalid={invalid} onChange={onChange} />;
            break;
        case 'slider':
            control = <Slider id={id} field={field} value={value} describedBy={describedBy} onChange={onChange} />;
            break;
        case 'toggle_buttons':
            control = <ToggleButtons id={id} field={field} value={value} describedBy={describedBy} onChange={(next) => onChange(next as FieldValue)} />;
            break;
        case 'code_editor':
            control = <CodeEditor id={id} field={field} value={value} invalid={invalid} describedBy={describedBy} onChange={onChange} />;
            break;
        case 'one_time_code':
            control = <OneTimeCode id={id} field={field} value={value} describedBy={describedBy} invalid={Boolean(error)} onChange={onChange} />;
            break;
        case 'morph_to_select':
            control = <MorphToSelect id={id} field={field} value={value} describedBy={describedBy} invalid={Boolean(error)} onChange={(next) => onChange(next as FieldValue)} />;
            break;
        case 'select':
            control = field.tableColumns?.length ? (
                <TableSelect id={id} field={field} schemaPath={schemaPath ?? field.name} value={value} describedBy={describedBy} invalid={Boolean(error)} onChange={(next) => onChange(next as FieldValue)} />
            ) : field.searchable || field.multiple || field.remote ? (
                <Combobox id={id} field={field} schemaPath={schemaPath ?? field.name} value={value} describedBy={describedBy} invalid={Boolean(error)} onChange={onChange} />
            ) : (
                <select
                    {...common}
                    value={text}
                    onChange={(event) => onChange(event.target.value === '' ? null : field.numericOptions ? Number(event.target.value) : event.target.value)}
                    className={`${inputClasses} ${invalid}`}
                >
                    <option value="">{t('Select an option')}</option>
                    {field.options?.map((option) => (
                        <option key={option.value} value={option.value}>
                            {t(option.label)}
                        </option>
                    ))}
                </select>
            );
            if (field.createOptionForm) {
                const choose = (option: SelectOption) => {
                    setCreated((list) => [...list, { ...option, parent: field.parentValue }]);
                    const picked = field.numericOptions ? Number(option.value) : option.value;
                    onChange(field.multiple ? [...(Array.isArray(value) ? (value as FieldValue[]) : []), picked] : picked);
                };
                control = (
                    <div className="flex gap-2">
                        <div className="min-w-0 flex-1">{control}</div>
                        <CreateOption field={field} schemaPath={schemaPath ?? field.name} parent={field.parentValue} onCreated={choose} />
                    </div>
                );
            }
            break;
        case 'radio':
            control = (
                <div role="radiogroup" aria-describedby={describedBy} className={field.inline ? 'flex flex-wrap gap-x-6 gap-y-2' : 'space-y-2'}>
                    {field.options?.map((option) => (
                        <label key={option.value} className="flex items-center gap-2 text-sm text-gray-950">
                            <input
                                type="radio"
                                name={id}
                                value={option.value}
                                checked={text === option.value}
                                disabled={field.disabled}
                                onChange={() => onChange(field.numericOptions ? Number(option.value) : option.value)}
                                className="size-4 border-gray-300 text-(--polypanel-primary-600) focus:ring-(--polypanel-primary-600)"
                            />
                            {t(option.label)}
                        </label>
                    ))}
                </div>
            );
            break;
        case 'checkbox_list': {
            const selected = Array.isArray(value) ? value.map(String) : [];
            const toggle = (option: string, on: boolean) => {
                const next = on ? [...selected, option] : selected.filter((item) => item !== option);
                onChange(field.numericOptions ? next.map(Number) : next);
            };
            control = (
                <div aria-describedby={describedBy} className={field.inline ? 'flex flex-wrap gap-x-6 gap-y-2' : 'grid gap-2 sm:grid-cols-2'}>
                    {field.options?.map((option) => (
                        <label key={option.value} className="flex items-center gap-2 text-sm text-gray-950">
                            <input type="checkbox" checked={selected.includes(option.value)} disabled={field.disabled} onChange={(event) => toggle(option.value, event.target.checked)} className={checkClasses} />
                            {t(option.label)}
                        </label>
                    ))}
                </div>
            );
            break;
        }
        case 'tags_input':
            control = <TagsInput id={id} field={field} value={Array.isArray(value) ? value.map(String) : []} invalid={invalid} onChange={onChange} />;
            break;
        case 'key_value':
            control = <KeyValue field={field} value={value && typeof value === 'object' && !Array.isArray(value) ? (value as Record<string, FieldValue>) : {}} onChange={onChange} />;
            break;
        case 'custom': {
            const Custom = registry.field(field.component);
            control = Custom ? (
                <Custom field={field} value={value} onChange={(next) => onChange(next as FieldValue)} props={field.props ?? {}} id={id} labelId={`${id}-label`} describedBy={describedBy} error={error} disabled={field.disabled} />
            ) : (
                <p className="rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-800 ring-1 ring-amber-600/20">{t('No component is registered for :name.', { name: field.component ?? field.name })}</p>
            );
            break;
        }
        case 'file_upload':
            control = <FileUpload id={id} field={field} schemaPath={schemaPath ?? field.name} value={value} describedBy={describedBy} invalid={Boolean(error)} onChange={onChange} />;
            break;
        case 'color_picker':
            control = (
                <div className="flex items-center gap-2">
                    <input
                        type="color"
                        aria-label={`${t(field.label)} swatch`}
                        value={/^#[0-9a-f]{6}$/i.test(text) ? text : '#000000'}
                        disabled={field.disabled}
                        onChange={(event) => onChange(event.target.value)}
                        className="h-9 w-12 shrink-0 cursor-pointer rounded-lg border-0 bg-transparent p-0"
                    />
                    <input {...common} type="text" value={text} placeholder={field.placeholder ?? '#000000'} onChange={(event) => onChange(event.target.value)} className={`${inputClasses} ${invalid} font-mono`} />
                </div>
            );
            break;
        default: {
            const inputTypes: Partial<Record<string, string>> = { email: 'email', password: 'password', number: 'number', date: 'date', date_time: 'datetime-local', time: 'time' };
            const type = inputTypes[field.kind] ?? 'text';
            const inputProps = {
                ...common,
                value: field.kind === 'date' ? text.slice(0, 10) : field.kind === 'time' ? text.slice(0, 5) : text,
                min: field.min,
                max: field.max,
                step: field.step ?? (field.kind === 'number' ? 'any' : undefined),
                minLength: field.minLength,
                maxLength: field.maxLength,
                autoComplete: field.autocomplete ?? (field.kind === 'password' ? 'new-password' : undefined),
                inputMode: field.mask && !/[a*]/.test(field.mask) ? ('numeric' as const) : undefined,
                onChange: (event: ChangeEvent<HTMLInputElement>) =>
                    onChange(
                        field.kind === 'number' && event.target.value !== ''
                            ? Number(event.target.value)
                            : field.mask
                              ? applyMask(field.mask, event.target.value)
                              : event.target.value,
                    ),
                className: `${inputClasses} ${invalid} ${field.prefix ? 'rounded-s-none' : ''} ${field.suffix ? 'rounded-e-none' : ''} ${field.prefixIcon ? 'ps-9' : ''} ${field.suffixIcon ? 'pe-9' : ''}`,
            };
            control = (
                <div className={`flex rounded-lg ${field.prefix || field.suffix ? 'shadow-sm' : ''}`}>
                    {field.prefix && <span className="inline-flex items-center rounded-s-lg bg-gray-50 px-3 text-sm text-gray-500 ring-1 ring-gray-300 ring-inset">{field.prefix}</span>}
                    <div className="relative min-w-0 flex-1">
                    {field.prefixIcon && <Icon name={field.prefixIcon} className="pointer-events-none absolute start-3 top-1/2 size-4 -translate-y-1/2 text-gray-400" />}
                    {field.kind === 'password' && field.revealable ? <PasswordInput {...inputProps} /> : <input {...inputProps} type={type} />}
                    {field.suffixIcon && <Icon name={field.suffixIcon} className="pointer-events-none absolute end-3 top-1/2 size-4 -translate-y-1/2 text-gray-400" />}
                    </div>
                    {field.suffix && <span className="inline-flex items-center rounded-e-lg bg-gray-50 px-3 text-sm text-gray-500 ring-1 ring-gray-300 ring-inset">{field.suffix}</span>}
                </div>
            );
        }
    }

    const grouped = field.kind === 'radio' || field.kind === 'checkbox_list' || field.kind === 'toggle_buttons' || field.kind === 'one_time_code';
    const Label = grouped ? 'p' : 'label';

    return (
        <div>
            <div className={hideLabel ? 'sr-only' : 'mb-2 flex items-baseline justify-between gap-3'}>
                <Label id={`${id}-label`} {...(grouped ? {} : { htmlFor: id })} className="block text-sm font-medium text-gray-950">
                    {t(field.label)}
                    {field.required && <span className="ms-0.5 text-rose-600">*</span>}
                </Label>
                <FieldHint field={field} />
            </div>
            {control}
            <Hint id={id} field={field} error={error} />
        </div>
    );
}

/** A field's hint, beside its label. */
function FieldHint({ field }: { field: Field }) {
    const t = useT();
    if (!field.hint && !field.hintIcon) return null;
    return (
        <span className="inline-flex items-center gap-1 text-sm text-gray-500">
            {field.hintIcon && <Icon name={field.hintIcon} className="size-4" />}
            {field.hint && <span>{t(field.hint)}</span>}
        </span>
    );
}

function Hint({ id, field, error }: { id: string; field: Field; error?: string }) {
    const t = useT();
    if (error) {
        return (
            <p id={`${id}-error`} className="mt-2 text-sm text-rose-600">
                {t(error)}
            </p>
        );
    }
    return field.helperText ? (
        <p id={`${id}-help`} className="mt-2 text-sm text-gray-500">
            {t(field.helperText)}
        </p>
    ) : null;
}

function TagsInput({ id, field, value, invalid, onChange }: { id: string; field: Field; value: string[]; invalid: string; onChange: (value: FieldValue) => void }) {
    const t = useT();
    const [draft, setDraft] = useState('');
    const full = field.maxItems !== undefined && value.length >= field.maxItems;

    function add() {
        const tag = draft.trim();
        if (tag && !value.includes(tag) && !full) onChange([...value, tag]);
        setDraft('');
    }

    return (
        <div className={`flex flex-wrap items-center gap-1.5 rounded-lg px-2 py-1.5 shadow-sm ring-1 ring-gray-300 ring-inset focus-within:ring-2 focus-within:ring-(--polypanel-primary-600) ${invalid}`}>
            {value.map((tag) => (
                <span key={tag} className="inline-flex items-center gap-1 rounded-md bg-(--polypanel-primary-50) px-2 py-0.5 text-xs font-medium text-(--polypanel-primary-700) ring-1 ring-(--polypanel-primary-600)/20 ring-inset">
                    {tag}
                    {!field.disabled && (
                        <button type="button" onClick={() => onChange(value.filter((item) => item !== tag))} className="rounded hover:bg-(--polypanel-primary-100)">
                            <span className="sr-only">{t('Remove')} {tag}</span>
                            <Icon name="x-mark" className="size-3.5" />
                        </button>
                    )}
                </span>
            ))}
            <input
                id={id}
                type="text"
                value={draft}
                disabled={field.disabled || full}
                placeholder={field.placeholder ? t(field.placeholder) : value.length ? '' : t('Add a tag…')}
                onChange={(event) => setDraft(event.target.value)}
                onBlur={add}
                onKeyDown={(event) => {
                    if (event.key === 'Enter' || event.key === ',') {
                        event.preventDefault();
                        add();
                    } else if (event.key === 'Backspace' && draft === '' && value.length) {
                        onChange(value.slice(0, -1));
                    }
                }}
                className="min-w-24 flex-1 border-0 bg-transparent p-1 text-sm text-gray-950 placeholder:text-gray-400 focus:ring-0"
            />
        </div>
    );
}

function KeyValue({ field, value, onChange }: { field: Field; value: Record<string, FieldValue>; onChange: (value: FieldValue) => void }) {
    const t = useT();
    const [rows, setRows] = useState<[string, string][]>(() => Object.entries(value).map(([key, item]) => [key, item === null ? '' : String(item)]));

    function update(next: [string, string][]) {
        setRows(next);
        onChange(Object.fromEntries(next.filter(([key]) => key.trim() !== '')));
    }

    return (
        <div className="overflow-hidden rounded-lg ring-1 ring-gray-300">
            <table className="w-full text-sm">
                <thead className="bg-gray-50 text-start text-gray-500">
                    <tr>
                        <th className="px-3 py-2 font-medium">{t('Key')}</th>
                        <th className="px-3 py-2 font-medium">{t('Value')}</th>
                        <th className="w-10" />
                    </tr>
                </thead>
                <tbody className="divide-y divide-gray-200">
                    {rows.map(([key, item], index) => (
                        <tr key={index}>
                            {[key, item].map((cell, column) => (
                                <td key={column} className="p-1">
                                    <input
                                        type="text"
                                        aria-label={`${column === 0 ? t('Key') : t('Value')} ${index + 1}`}
                                        value={cell}
                                        disabled={field.disabled}
                                        onChange={(event) => update(rows.map((row, i) => (i === index ? (column === 0 ? [event.target.value, row[1]] : [row[0], event.target.value]) : row)))}
                                        className="block w-full rounded-md border-0 px-2 py-1.5 text-sm focus:ring-2 focus:ring-(--polypanel-primary-600)"
                                    />
                                </td>
                            ))}
                            <td className="p-1 text-center">
                                <button type="button" disabled={field.disabled} onClick={() => update(rows.filter((_, i) => i !== index))} className="rounded p-1 text-gray-400 hover:text-rose-600">
                                    <span className="sr-only">{t('Remove row')}</span>
                                    <Icon name="trash" className="size-4" />
                                </button>
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
            {!field.disabled && (
                <button type="button" onClick={() => setRows([...rows, ['', '']])} className="w-full border-t border-gray-200 px-3 py-2 text-start text-sm font-medium text-(--polypanel-primary-600) hover:bg-gray-50">
                    {t(field.addActionLabel ?? 'Add row')}
                </button>
            )}
        </div>
    );
}

type Common = Record<string, unknown> & { id: string };

function MarkdownEditor({ common, rows, value, invalid, onChange }: { common: Common; rows: number; value: string; invalid: string; onChange: (value: FieldValue) => void }) {
    const t = useT();
    const [preview, setPreview] = useState(false);
    const tab = (active: boolean) => `px-3 py-1.5 text-sm font-medium rounded-md ${active ? 'bg-surface text-gray-950 shadow-sm' : 'text-gray-500 hover:text-gray-700'}`;
    return (
        <div>
            <div className="mb-2 inline-flex gap-1 rounded-lg bg-gray-100 p-1">
                <button type="button" className={tab(!preview)} onClick={() => setPreview(false)}>
                    {t('Write')}
                </button>
                <button type="button" className={tab(preview)} onClick={() => setPreview(true)}>
                    {t('Preview')}
                </button>
            </div>
            {preview ? (
                <div className="min-h-24 rounded-lg px-3 py-2 text-sm text-gray-950 ring-1 ring-gray-300">{value.trim() ? <Markdown source={value} /> : <span className="text-gray-400">{t('Nothing to preview')}</span>}</div>
            ) : (
                <textarea {...common} rows={rows} value={value} onChange={(event) => onChange(event.target.value)} className={`${inputClasses} ${invalid} font-mono`} />
            )}
        </div>
    );
}

/** A small, safe Markdown renderer: headings, lists, paragraphs, bold, italic and inline code. */
export function Markdown({ source }: { source: string }) {
    const blocks = source.replace(/\r\n/g, '\n').split(/\n{2,}/);
    return (
        <div className="space-y-3">
            {blocks.map((block, index) => {
                const lines = block.split('\n');
                const heading = /^(#{1,3})\s+(.*)$/.exec(block);
                if (heading && lines.length === 1) {
                    const sizes = ['text-xl', 'text-lg', 'text-base'];
                    return (
                        <p key={index} className={`${sizes[heading[1].length - 1]} font-semibold`}>
                            {inline(heading[2])}
                        </p>
                    );
                }
                if (lines.every((line) => /^\s*[-*]\s+/.test(line))) {
                    return (
                        <ul key={index} className="list-disc space-y-1 ps-5">
                            {lines.map((line, i) => (
                                <li key={i}>{inline(line.replace(/^\s*[-*]\s+/, ''))}</li>
                            ))}
                        </ul>
                    );
                }
                if (lines.every((line) => /^\s*\d+\.\s+/.test(line))) {
                    return (
                        <ol key={index} className="list-decimal space-y-1 ps-5">
                            {lines.map((line, i) => (
                                <li key={i}>{inline(line.replace(/^\s*\d+\.\s+/, ''))}</li>
                            ))}
                        </ol>
                    );
                }
                return (
                    <p key={index}>
                        {lines.map((line, i) => (
                            <span key={i}>
                                {i > 0 && <br />}
                                {inline(line)}
                            </span>
                        ))}
                    </p>
                );
            })}
        </div>
    );
}

function inline(text: string): ReactNode[] {
    return text.split(/(\*\*[^*]+\*\*|\*[^*]+\*|`[^`]+`)/g).map((part, index) => {
        if (/^\*\*[^*]+\*\*$/.test(part)) return <strong key={index}>{part.slice(2, -2)}</strong>;
        if (/^\*[^*]+\*$/.test(part)) return <em key={index}>{part.slice(1, -1)}</em>;
        if (/^`[^`]+`$/.test(part)) return <code key={index} className="rounded bg-gray-100 px-1 font-mono text-xs">{part.slice(1, -1)}</code>;
        return part;
    });
}

type RepeaterProps = {
    field: Field;
    schemaPath: string;
    value: Record<string, FieldValue>[];
    errors: Errors;
    path: string;
    idPrefix?: string;
    error?: string;
    onChange: (value: FieldValue) => void;
};

function Repeater({ field, schemaPath, value, errors, path, idPrefix, error, onChange }: RepeaterProps) {
    const t = useT();
    const children = leaves(field.schema ?? []);
    const columns = field.columns ?? 2;
    const full = field.maxItems !== undefined && value.length >= field.maxItems;
    const editable = !field.disabled && !field.readOnly;

    const add = () => onChange([...value, Object.fromEntries(children.map((child) => [child.name, emptyValue(child)]))]);
    const remove = (index: number) => onChange(value.filter((_, i) => i !== index));
    // A deep copy, placed after the original.
    const clone = (index: number) => onChange([...value.slice(0, index + 1), structuredClone(value[index]), ...value.slice(index + 1)]);
    const move = (index: number, by: number) => {
        const next = [...value];
        [next[index], next[index + by]] = [next[index + by], next[index]];
        onChange(next);
    };
    const set = (index: number, name: string, item: FieldValue) => onChange(value.map((row, i) => (i === index ? { ...row, [name]: item } : row)));
    const title = (row: Record<string, FieldValue>, index: number) => (field.itemLabel ? fill(t(field.itemLabel), row) || `#${index + 1}` : `#${index + 1}`);

    const controls = (index: number) =>
        editable && (
            <div className="flex gap-1 text-gray-400">
                <button type="button" disabled={index === 0} onClick={() => move(index, -1)} className="rounded p-1 hover:text-gray-700 disabled:opacity-30">
                    <span className="sr-only">{t('Move up')}</span>
                    <Icon name="chevron-up" className="size-4" />
                </button>
                <button type="button" disabled={index === value.length - 1} onClick={() => move(index, 1)} className="rounded p-1 hover:text-gray-700 disabled:opacity-30">
                    <span className="sr-only">{t('Move down')}</span>
                    <Icon name="chevron-down" className="size-4" />
                </button>
                {field.cloneable && !full && (
                    <button type="button" onClick={() => clone(index)} title={t('Clone')} className="rounded p-1 hover:text-gray-700">
                        <span className="sr-only">
                            {t('Clone')} {title(value[index], index)}
                        </span>
                        <Icon name="square-2-stack" className="size-4" />
                    </button>
                )}
                <button type="button" onClick={() => remove(index)} className="rounded p-1 hover:text-rose-600">
                    <span className="sr-only">
                        {t('Remove')} {title(value[index], index)}
                    </span>
                    <Icon name="trash" className="size-4" />
                </button>
            </div>
        );

    const input = (row: Record<string, FieldValue>, index: number, child: Field, hideLabel = false) => {
        const key = `${path}.${index}.${child.name}`;
        return (
            <FieldInput
                field={child}
                value={row[child.name]}
                error={errors[key]}
                errors={errors}
                path={key}
                schemaPath={`${schemaPath}.${child.name}`}
                idPrefix={idPrefix}
                hideLabel={hideLabel}
                onChange={(item) => set(index, child.name, item)}
            />
        );
    };

    return (
        <div>
            <div className="mb-2 flex items-baseline justify-between gap-3">
                <p className="block text-sm font-medium text-gray-950">
                    {t(field.label)}
                    {field.required && <span className="ms-0.5 text-rose-600">*</span>}
                </p>
                <FieldHint field={field} />
            </div>
            {field.table ? (
                value.length > 0 && (
                    <div className="overflow-x-auto rounded-lg ring-1 ring-gray-950/10">
                        <table className="min-w-full divide-y divide-gray-200 text-sm">
                            <thead className="bg-gray-50">
                                <tr>
                                    {children
                                        .filter((child) => child.kind !== 'hidden')
                                        .map((child) => (
                                            <th key={child.name} scope="col" className="px-3 py-2 text-start font-medium text-gray-950">
                                                {t(child.label)}
                                                {child.required && <span className="ms-0.5 text-rose-600">*</span>}
                                            </th>
                                        ))}
                                    {editable && (
                                        <th scope="col" className="w-0 px-3 py-2">
                                            <span className="sr-only">{t('Actions')}</span>
                                        </th>
                                    )}
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-gray-200">
                                {value.map((row, index) => (
                                    <tr key={index} className="align-top">
                                        {children
                                            .filter((child) => child.kind !== 'hidden')
                                            .map((child) => (
                                                <td key={child.name} className="px-3 py-2">
                                                    {shows(child, row) && input(row, index, child, true)}
                                                </td>
                                            ))}
                                        {editable && <td className="px-3 py-2">{controls(index)}</td>}
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )
            ) : (
                <div className="space-y-3">
                    {value.map((row, index) => (
                        <div key={index} className="rounded-lg ring-1 ring-gray-950/10">
                            <div className="flex items-center justify-between border-b border-gray-200 bg-gray-50 px-3 py-1.5">
                                <span className="text-xs font-medium text-gray-500">{title(row, index)}</span>
                                {controls(index)}
                            </div>
                            <div className={`grid grid-cols-1 gap-4 p-4 ${columns >= 2 ? 'sm:grid-cols-2' : ''}`}>
                                {leaves(field.schema ?? [], row)
                                    .filter((child) => child.kind !== 'hidden')
                                    .map((child) => (
                                        <div key={child.name} className={child.columnSpan >= columns ? 'sm:col-span-full' : ''}>
                                            {input(row, index, child)}
                                        </div>
                                    ))}
                            </div>
                        </div>
                    ))}
                </div>
            )}
            {editable && !full && (
                <button type="button" onClick={add} className="mt-3 inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium text-(--polypanel-primary-600) ring-1 ring-gray-300 hover:bg-gray-50">
                    <Icon name="plus" className="size-4" />
                    {t(field.addActionLabel ?? 'Add item')}
                </button>
            )}
            {error && <p className="mt-2 text-sm text-rose-600">{error}</p>}
            {!error && field.helperText && <p className="mt-2 text-sm text-gray-500">{t(field.helperText)}</p>}
        </div>
    );
}

type BlockItem = { type: string; data: Record<string, FieldValue> };

type BuilderProps = {
    field: Field;
    schemaPath: string;
    value: BlockItem[];
    errors: Errors;
    path: string;
    idPrefix?: string;
    error?: string;
    onChange: (value: FieldValue) => void;
};

/** Content made of blocks of different kinds, each with its own fields, added from a menu. */
function Builder({ field, schemaPath, value, errors, path, idPrefix, error, onChange }: BuilderProps) {
    const t = useT();
    const [menu, setMenu] = useState(false);
    const [collapsed, setCollapsed] = useState<boolean[]>([]);
    const blocks = field.blocks ?? [];
    const full = field.maxItems !== undefined && value.length >= field.maxItems;
    const emit = (items: BlockItem[]) => onChange(items as unknown as FieldValue);

    const add = (name: string) => {
        const block = blocks.find((candidate) => candidate.name === name);
        if (!block) return;
        emit([...value, { type: name, data: Object.fromEntries(leaves(block.schema).map((child) => [child.name, emptyValue(child)])) }]);
        setCollapsed((list) => [...list.slice(0, value.length), false]);
        setMenu(false);
    };
    const remove = (index: number) => {
        emit(value.filter((_, i) => i !== index));
        setCollapsed((list) => list.filter((_, i) => i !== index));
    };
    const move = (index: number, by: number) => {
        const next = [...value];
        [next[index], next[index + by]] = [next[index + by], next[index]];
        emit(next);
        setCollapsed((list) => {
            const flags = value.map((_, i) => list[i] ?? false);
            [flags[index], flags[index + by]] = [flags[index + by], flags[index]];
            return flags;
        });
    };
    const set = (index: number, name: string, item: FieldValue) =>
        emit(value.map((row, i) => (i === index ? { ...row, data: { ...row.data, [name]: item } } : row)));

    return (
        <div>
            <p className="mb-2 block text-sm font-medium text-gray-950">
                {t(field.label)}
                {field.required && <span className="ms-0.5 text-rose-600">*</span>}
            </p>
            <div className="space-y-3">
                {value.map((item, index) => {
                    const block = blocks.find((candidate) => candidate.name === item.type);
                    const columns = block?.columns ?? 1;
                    const closed = collapsed[index] ?? false;
                    const itemPath = `${path}.${index}`;
                    const failed = hasError(errors, itemPath);
                    return (
                        <div key={index} className={`rounded-lg ring-1 ${failed ? 'ring-rose-300' : 'ring-gray-950/10'}`}>
                            <div className="flex items-center justify-between gap-2 border-b border-gray-200 bg-gray-50 px-3 py-1.5">
                                <button
                                    type="button"
                                    aria-expanded={!closed}
                                    onClick={() => setCollapsed((list) => value.map((_, i) => (i === index ? !closed : (list[i] ?? false))))}
                                    className="flex min-w-0 items-center gap-2 text-sm font-medium text-gray-700"
                                >
                                    <Icon name={closed ? 'chevron-down' : 'chevron-up'} className="size-4 text-gray-400" />
                                    {block?.icon && <Icon name={block.icon} className="size-4 text-gray-400" />}
                                    <span className="truncate">{block ? t(block.label) : item.type}</span>
                                </button>
                                {!field.disabled && (
                                    <div className="flex gap-1 text-gray-400">
                                        <button type="button" disabled={index === 0} onClick={() => move(index, -1)} className="rounded p-1 hover:text-gray-700 disabled:opacity-30">
                                            <span className="sr-only">{t('Move up')}</span>
                                            <Icon name="arrow-up" className="size-4" />
                                        </button>
                                        <button type="button" disabled={index === value.length - 1} onClick={() => move(index, 1)} className="rounded p-1 hover:text-gray-700 disabled:opacity-30">
                                            <span className="sr-only">{t('Move down')}</span>
                                            <Icon name="arrow-down" className="size-4" />
                                        </button>
                                        <button type="button" onClick={() => remove(index)} className="rounded p-1 hover:text-rose-600">
                                            <span className="sr-only">{t('Remove :name', { name: block ? t(block.label) : item.type })}</span>
                                            <Icon name="trash" className="size-4" />
                                        </button>
                                    </div>
                                )}
                            </div>
                            {!closed && (
                                <div className={`grid grid-cols-1 gap-4 p-4 ${columns >= 2 ? 'sm:grid-cols-2' : ''} ${columns >= 3 ? 'lg:grid-cols-3' : ''}`}>
                                    {errors[itemPath] && <p className="col-span-full text-sm text-rose-600">{errors[itemPath]}</p>}
                                    {leaves(block?.schema ?? [], item.data)
                                        .filter((child) => child.kind !== 'hidden')
                                        .map((child) => {
                                            const key = `${itemPath}.data.${child.name}`;
                                            return (
                                                <div key={child.name} className={child.columnSpan >= columns ? 'col-span-full' : ''}>
                                                    <FieldInput field={child} value={item.data?.[child.name]} error={errors[key]} errors={errors} path={key} schemaPath={`${schemaPath}.${item.type}.${child.name}`} idPrefix={idPrefix} onChange={(next) => set(index, child.name, next)} />
                                                </div>
                                            );
                                        })}
                                </div>
                            )}
                        </div>
                    );
                })}
            </div>
            {!field.disabled && !full && (
                <div className="relative mt-3 inline-block">
                    <button
                        type="button"
                        aria-haspopup="menu"
                        aria-expanded={menu}
                        onClick={() => setMenu((open) => !open)}
                        className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium text-(--polypanel-primary-600) ring-1 ring-gray-300 hover:bg-gray-50"
                    >
                        <Icon name="plus" className="size-4" />
                        {t(field.addActionLabel ?? 'Add block')}
                    </button>
                    {menu && (
                        <div role="menu" className="absolute start-0 z-20 mt-1 min-w-48 rounded-lg bg-surface p-1 shadow-lg ring-1 ring-gray-950/10">
                            {blocks.map((block) => (
                                <button
                                    key={block.name}
                                    type="button"
                                    role="menuitem"
                                    onClick={() => add(block.name)}
                                    className="flex w-full items-center gap-2 rounded-md px-3 py-2 text-start text-sm text-gray-700 hover:bg-gray-100"
                                >
                                    {block.icon && <Icon name={block.icon} className="size-4 text-gray-400" />}
                                    {t(block.label)}
                                </button>
                            ))}
                        </div>
                    )}
                </div>
            )}
            {error && <p className="mt-2 text-sm text-rose-600">{error}</p>}
            {!error && field.helperText && <p className="mt-2 text-sm text-gray-500">{t(field.helperText)}</p>}
        </div>
    );
}
