import { type ClipboardEvent, type KeyboardEvent, useContext, useEffect, useRef, useState } from 'react';

import type { Field, MorphValue, SelectOption } from '../types';
import { Button } from './Button';
import { Combobox } from './combobox';
import { FormContext } from './endpoint';
import { useT } from './i18n';
import { Icon } from './Icon';
import { FormDialog } from './Modal';

type Value = string | number | null | (string | number)[] | { [key: string]: string | number };

/** A number on a range, with the value beside it. */
export function Slider({ id, field, value, describedBy, onChange }: { id: string; field: Field; value: unknown; describedBy?: string; onChange: (value: number | null) => void }) {
    const min = field.min ?? 0;
    const max = field.max ?? 100;
    const current = typeof value === 'number' ? value : value === null || value === undefined || value === '' ? null : Number(value);
    return (
        <div className="flex items-center gap-3">
            <input
                id={id}
                type="range"
                min={min}
                max={max}
                step={field.step ?? 1}
                value={current ?? min}
                disabled={field.disabled}
                aria-describedby={describedBy}
                onChange={(event) => onChange(Number(event.target.value))}
                className="h-2 w-full cursor-pointer accent-(--polypanel-primary-600) disabled:cursor-not-allowed"
            />
            <output htmlFor={id} className="min-w-12 rounded-md bg-gray-50 px-2 py-1 text-center text-sm font-medium text-gray-950 tabular-nums ring-1 ring-gray-200 ring-inset">
                {current ?? '—'}
            </output>
        </div>
    );
}

const onColors: Record<string, string> = {
    primary: 'bg-(--polypanel-primary-600) text-white ring-(--polypanel-primary-600)',
    gray: 'bg-gray-600 text-white ring-gray-600',
    success: 'bg-emerald-600 text-white ring-emerald-600',
    warning: 'bg-amber-500 text-white ring-amber-500',
    danger: 'bg-rose-600 text-white ring-rose-600',
    info: 'bg-sky-600 text-white ring-sky-600',
};

/** A row of buttons, one per option: pressing one picks it, or toggles it with `multiple`. */
export function ToggleButtons({ id, field, value, describedBy, onChange }: { id: string; field: Field; value: unknown; describedBy?: string; onChange: (value: Value) => void }) {
    const t = useT();
    const selected = field.multiple ? (Array.isArray(value) ? value.map(String) : []) : value === null || value === undefined || value === '' ? [] : [String(value)];
    const cast = (key: string) => (field.numericOptions ? Number(key) : key);
    const press = (key: string) => {
        if (field.multiple) {
            const next = selected.includes(key) ? selected.filter((item) => item !== key) : [...selected, key];
            onChange(next.map(cast));
        } else {
            onChange(selected.includes(key) && !field.required ? null : cast(key));
        }
    };
    return (
        <div id={id} role="group" aria-labelledby={`${id}-label`} aria-describedby={describedBy} className={`flex flex-wrap gap-2 ${field.inline ? '' : 'sm:inline-flex'}`}>
            {field.options?.map((option) => {
                const on = selected.includes(option.value);
                const icon = field.optionIcons?.[option.value];
                const color = onColors[field.optionColors?.[option.value] ?? 'primary'] ?? onColors.primary;
                return (
                    <button
                        key={option.value}
                        type="button"
                        aria-pressed={on}
                        disabled={field.disabled}
                        onClick={() => press(option.value)}
                        className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-2 text-sm font-medium shadow-sm ring-1 transition-colors ring-inset disabled:opacity-60 ${
                            on ? color : 'bg-surface text-gray-700 ring-gray-300 hover:bg-gray-50'
                        }`}
                    >
                        {icon && <Icon name={icon} className="size-4" />}
                        {t(option.label)}
                    </button>
                );
            })}
        </div>
    );
}

/** Code in a monospace textarea with line numbers; Tab indents by four spaces. */
export function CodeEditor({ id, field, value, invalid, describedBy, onChange }: { id: string; field: Field; value: unknown; invalid: string; describedBy?: string; onChange: (value: string | null) => void }) {
    const text = value === null || value === undefined ? '' : typeof value === 'string' ? value : JSON.stringify(value, null, 2);
    const area = useRef<HTMLTextAreaElement>(null);
    const gutter = useRef<HTMLDivElement>(null);
    const lines = Math.max(text.split('\n').length, field.rows ?? 8);

    function keyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
        if (event.key !== 'Tab' || event.shiftKey) return;
        event.preventDefault();
        const target = event.currentTarget;
        const { selectionStart: start, selectionEnd: end } = target;
        const next = `${text.slice(0, start)}    ${text.slice(end)}`;
        onChange(next);
        requestAnimationFrame(() => {
            target.selectionStart = target.selectionEnd = start + 4;
        });
    }

    return (
        <div dir="ltr" className={`flex overflow-hidden rounded-lg bg-gray-950 shadow-sm ring-1 ring-gray-300 ring-inset focus-within:ring-2 focus-within:ring-(--polypanel-primary-600) ${invalid}`}>
            <div ref={gutter} aria-hidden="true" className="overflow-hidden border-e border-white/10 px-2 py-2 text-end font-mono text-xs leading-5 text-gray-500 select-none">
                {Array.from({ length: lines }, (_, index) => (
                    <div key={index}>{index + 1}</div>
                ))}
            </div>
            <textarea
                ref={area}
                id={id}
                name={field.name}
                rows={field.rows ?? 8}
                spellCheck={false}
                autoCapitalize="off"
                autoCorrect="off"
                wrap="off"
                disabled={field.disabled}
                readOnly={field.readOnly}
                required={field.required}
                aria-describedby={describedBy}
                data-language={field.language}
                value={text}
                onKeyDown={keyDown}
                onScroll={(event) => {
                    if (gutter.current) gutter.current.scrollTop = event.currentTarget.scrollTop;
                }}
                onChange={(event) => onChange(event.target.value === '' ? null : event.target.value)}
                className="block w-full resize-y border-0 bg-transparent px-3 py-2 font-mono text-xs leading-5 text-gray-100 outline-none focus:ring-0"
            />
        </div>
    );
}

/** A box per digit of a one-time code, which moves on as digits are typed and takes a pasted code whole. */
export function OneTimeCode({ id, field, value, describedBy, invalid, onChange }: { id: string; field: Field; value: unknown; describedBy?: string; invalid: boolean; onChange: (value: string | null) => void }) {
    const t = useT();
    const length = field.length ?? 6;
    const code = (value === null || value === undefined ? '' : String(value)).replace(/\D/g, '').slice(0, length);
    const boxes = useRef<(HTMLInputElement | null)[]>([]);
    const set = (next: string) => onChange(next === '' ? null : next);
    const focus = (index: number) => boxes.current[Math.max(0, Math.min(length - 1, index))]?.focus();

    function type(index: number, typed: string) {
        const digits = typed.replace(/\D/g, '');
        if (!digits) return;
        // A phone's suggestion fills every box at once.
        const next = (code.slice(0, index) + digits + code.slice(index + digits.length)).slice(0, length);
        set(next);
        focus(index + digits.length);
    }

    function keyDown(index: number, event: KeyboardEvent<HTMLInputElement>) {
        if (event.key === 'Backspace') {
            event.preventDefault();
            if (code[index]) set(code.slice(0, index) + code.slice(index + 1));
            else if (index > 0) {
                set(code.slice(0, index - 1) + code.slice(index));
                focus(index - 1);
            }
        } else if (event.key === 'ArrowLeft') focus(index - 1);
        else if (event.key === 'ArrowRight') focus(index + 1);
    }

    function paste(event: ClipboardEvent<HTMLInputElement>) {
        event.preventDefault();
        const digits = event.clipboardData.getData('text').replace(/\D/g, '').slice(0, length);
        if (!digits) return;
        set(digits);
        focus(digits.length);
    }

    return (
        <div dir="ltr" role="group" aria-labelledby={`${id}-label`} aria-describedby={describedBy} className="flex gap-2">
            {Array.from({ length }, (_, index) => (
                <input
                    key={index}
                    ref={(element) => {
                        boxes.current[index] = element;
                    }}
                    id={index === 0 ? id : `${id}-${index}`}
                    type="text"
                    inputMode="numeric"
                    autoComplete={index === 0 ? (field.autocomplete ?? 'one-time-code') : 'off'}
                    maxLength={index === 0 ? length : 1}
                    aria-label={t('Digit :number of :count', { number: index + 1, count: length })}
                    aria-invalid={invalid}
                    disabled={field.disabled}
                    value={code[index] ?? ''}
                    onChange={(event) => type(index, event.target.value)}
                    onKeyDown={(event) => keyDown(index, event)}
                    onPaste={paste}
                    onFocus={(event) => event.currentTarget.select()}
                    className={`size-11 rounded-lg border-0 text-center font-mono text-lg font-semibold text-gray-950 shadow-sm ring-1 ring-inset focus:ring-2 focus:ring-(--polypanel-primary-600) disabled:bg-gray-50 ${invalid ? 'ring-rose-500' : 'ring-gray-300'}`}
                />
            ))}
        </div>
    );
}

/** Pick a table, then one of its rows: the value is `{ type, id }`. */
export function MorphToSelect({ id, field, value, describedBy, invalid, onChange }: { id: string; field: Field; value: unknown; describedBy?: string; invalid: boolean; onChange: (value: Value) => void }) {
    const t = useT();
    const current = value && typeof value === 'object' && !Array.isArray(value) ? (value as Partial<MorphValue>) : {};
    const [kind, setKind] = useState<string>(current.type ?? '');
    useEffect(() => {
        if (current.type && current.type !== kind) setKind(current.type);
    }, [current.type]); // eslint-disable-line react-hooks/exhaustive-deps
    const type = field.morphTypes?.find((morph) => morph.value === kind);
    const rows: Field = { ...field, kind: 'select', searchable: true, multiple: false, remote: false, numericOptions: true, options: type?.options ?? [], placeholder: type ? undefined : t('Select a type first') };
    return (
        <div className="flex flex-wrap gap-2">
            <select
                id={id}
                aria-label={t(':label type', { label: t(field.label) })}
                aria-describedby={describedBy}
                aria-invalid={invalid}
                disabled={field.disabled}
                value={kind}
                onChange={(event) => {
                    setKind(event.target.value);
                    onChange(null);
                }}
                className={`block w-36 shrink-0 rounded-lg border-0 px-3 py-2 text-sm text-gray-950 shadow-sm ring-1 ring-inset focus:ring-2 focus:ring-(--polypanel-primary-600) disabled:bg-gray-50 ${invalid ? 'ring-rose-500' : 'ring-gray-300'}`}
            >
                <option value="">{t('Select a type')}</option>
                {field.morphTypes?.map((morph) => (
                    <option key={morph.value} value={morph.value}>
                        {t(morph.label)}
                    </option>
                ))}
            </select>
            <div className="min-w-48 flex-1">
                <Combobox
                    id={`${id}-id`}
                    field={{ ...rows, disabled: field.disabled || !type }}
                    value={current.type === kind ? (current.id ?? null) : null}
                    describedBy={describedBy}
                    invalid={invalid}
                    onChange={(id) => onChange(id === null || Array.isArray(id) ? null : { type: kind, id })}
                />
            </div>
        </div>
    );
}

type TablePage = { rows: (SelectOption & { cells: Record<string, unknown> })[]; page: number; lastPage: number; total: number };

/** The chosen rows of a table select, with a button that opens a modal to search and pick rows. */
export function TableSelect({ id, field, schemaPath, value, describedBy, invalid, onChange }: { id: string; field: Field; schemaPath: string; value: unknown; describedBy?: string; invalid: boolean; onChange: (value: Value) => void }) {
    const t = useT();
    const endpoint = useContext(FormContext);
    const source = endpoint && endpoint.options !== false ? `${endpoint.url}/options/${encodeURIComponent(schemaPath)}` : null;
    const record = endpoint?.record === undefined || endpoint.record === null ? undefined : String(endpoint.record);
    const multiple = Boolean(field.multiple);
    const selected = multiple ? (Array.isArray(value) ? value.map(String) : []) : value === null || value === undefined || value === '' ? [] : [String(value)];
    const cast = (key: string) => (field.numericOptions ? Number(key) : key);

    const [labels, setLabels] = useState<Record<string, string>>({});
    const [open, setOpen] = useState(false);
    const [search, setSearch] = useState('');
    const [page, setPage] = useState(1);
    const [data, setData] = useState<TablePage | null>(null);

    async function get(params: Record<string, string | undefined>) {
        const query = new URLSearchParams();
        for (const [key, item] of Object.entries(params)) if (item !== undefined && item !== '') query.set(key, item);
        const response = await fetch(`${source}?${query.toString()}`, { headers: { Accept: 'application/json' }, credentials: 'same-origin' });
        return response.ok ? response.json() : null;
    }

    // Label the values the form starts with.
    const missing = selected.filter((key) => !(key in labels)).join(',');
    useEffect(() => {
        if (!missing || !source) return;
        get({ values: missing, record }).then((body: { options?: SelectOption[] } | null) =>
            setLabels((known) => ({ ...known, ...Object.fromEntries((body?.options ?? []).map((option) => [option.value, option.label])) })),
        );
    }, [missing]); // eslint-disable-line react-hooks/exhaustive-deps

    useEffect(() => {
        if (!open || !source) return;
        let current = true;
        const timer = setTimeout(() => {
            get({ table: '1', search, page: String(page), parent: field.parentValue, record }).then((body: TablePage | null) => current && setData(body));
        }, 200);
        return () => {
            current = false;
            clearTimeout(timer);
        };
    }, [open, search, page]); // eslint-disable-line react-hooks/exhaustive-deps

    function pick(row: SelectOption) {
        setLabels((known) => ({ ...known, [row.value]: row.label }));
        if (multiple) {
            const next = selected.includes(row.value) ? selected.filter((key) => key !== row.value) : [...selected, row.value];
            onChange(next.map(cast));
        } else {
            onChange(cast(row.value));
            setOpen(false);
        }
    }

    const columns = field.tableColumns ?? [];
    return (
        <div>
            <div className={`flex min-h-9.5 flex-wrap items-center gap-1.5 rounded-lg px-2 py-1 shadow-sm ring-1 ring-inset ${invalid ? 'ring-rose-500' : 'ring-gray-300'} ${field.disabled ? 'bg-gray-50' : ''}`}>
                {selected.length === 0 && <span className="px-1 text-sm text-gray-400">{field.placeholder ? t(field.placeholder) : t('Nothing selected')}</span>}
                {selected.map((key) => (
                    <span key={key} className="inline-flex items-center gap-1 rounded-md bg-(--polypanel-primary-50) px-2 py-0.5 text-xs font-medium text-(--polypanel-primary-700) ring-1 ring-(--polypanel-primary-600)/20 ring-inset">
                        {labels[key] ?? key}
                        {!field.disabled && (
                            <button type="button" onClick={() => onChange(multiple ? selected.filter((item) => item !== key).map(cast) : null)} className="rounded hover:bg-(--polypanel-primary-100)">
                                <span className="sr-only">{t('Remove :name', { name: labels[key] ?? key })}</span>
                                <Icon name="x-mark" className="size-3.5" />
                            </button>
                        )}
                    </span>
                ))}
                <button
                    id={id}
                    type="button"
                    aria-describedby={describedBy}
                    disabled={field.disabled || !source}
                    onClick={() => setOpen(true)}
                    className="ms-auto inline-flex items-center gap-1 rounded-md px-2 py-1 text-sm font-medium text-(--polypanel-primary-600) hover:bg-(--polypanel-primary-50) disabled:opacity-50"
                >
                    <Icon name="table-cells" className="size-4" />
                    {t('Browse')}
                </button>
            </div>
            {open && (
                <FormDialog title={t('Select :label', { label: t(field.label) })} onClose={() => setOpen(false)}>
                    {() => (
                        <div className="space-y-4">
                            <input
                                type="search"
                                autoFocus
                                aria-label={t('Search')}
                                placeholder={t('Search')}
                                value={search}
                                onChange={(event) => {
                                    setSearch(event.target.value);
                                    setPage(1);
                                }}
                                className="block w-full rounded-lg border-0 px-3 py-2 text-sm text-gray-950 shadow-sm ring-1 ring-gray-300 ring-inset focus:ring-2 focus:ring-(--polypanel-primary-600)"
                            />
                            <div className="overflow-x-auto rounded-lg ring-1 ring-gray-200">
                                <table className="min-w-full divide-y divide-gray-200 text-sm">
                                    <thead className="bg-gray-50">
                                        <tr>
                                            <th className="w-10 px-3 py-2" />
                                            <th className="px-3 py-2 text-start font-medium text-gray-700">{t(field.label)}</th>
                                            {columns.map((column) => (
                                                <th key={column.name} className="px-3 py-2 text-start font-medium text-gray-700">
                                                    {t(column.label)}
                                                </th>
                                            ))}
                                        </tr>
                                    </thead>
                                    <tbody className="divide-y divide-gray-100">
                                        {data?.rows.map((row) => {
                                            const on = selected.includes(row.value);
                                            return (
                                                <tr key={row.value} onClick={() => pick(row)} className={`cursor-pointer ${on ? 'bg-(--polypanel-primary-50)' : 'hover:bg-gray-50'}`}>
                                                    <td className="px-3 py-2">
                                                        <input
                                                            type={multiple ? 'checkbox' : 'radio'}
                                                            checked={on}
                                                            readOnly
                                                            aria-label={t('Select :name', { name: row.label })}
                                                            className="size-4 border-gray-300 text-(--polypanel-primary-600) focus:ring-(--polypanel-primary-600)"
                                                        />
                                                    </td>
                                                    <td className="px-3 py-2 font-medium text-gray-950">{row.label}</td>
                                                    {columns.map((column) => (
                                                        <td key={column.name} className="px-3 py-2 text-gray-600">
                                                            {row.cells[column.name] === null || row.cells[column.name] === undefined ? '—' : String(row.cells[column.name])}
                                                        </td>
                                                    ))}
                                                </tr>
                                            );
                                        })}
                                        {data && data.rows.length === 0 && (
                                            <tr>
                                                <td colSpan={columns.length + 2} className="px-3 py-6 text-center text-gray-500">
                                                    {t('No options match.')}
                                                </td>
                                            </tr>
                                        )}
                                    </tbody>
                                </table>
                            </div>
                            <div className="flex items-center justify-between gap-3 text-sm text-gray-600">
                                <span>{data ? t('Page :page of :pages', { page: data.page, pages: data.lastPage }) : t('Searching…')}</span>
                                <div className="flex gap-2">
                                    <Button variant="secondary" disabled={!data || data.page <= 1} onClick={() => setPage((current) => current - 1)}>
                                        {t('Previous')}
                                    </Button>
                                    <Button variant="secondary" disabled={!data || data.page >= data.lastPage} onClick={() => setPage((current) => current + 1)}>
                                        {t('Next')}
                                    </Button>
                                    {multiple && <Button onClick={() => setOpen(false)}>{t('Done')}</Button>}
                                </div>
                            </div>
                        </div>
                    )}
                </FormDialog>
            )}
        </div>
    );
}
