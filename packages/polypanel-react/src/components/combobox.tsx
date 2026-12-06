import { type KeyboardEvent, useContext, useEffect, useRef, useState } from 'react';

import type { Field, SelectOption } from '../types';
import { FormContext } from './endpoint';
import { useT } from './i18n';
import { Icon } from './Icon';

type Props = {
    id: string;
    field: Field;
    /** The field's place in the form's schema, such as `variants.color`. */
    schemaPath?: string;
    value: unknown;
    describedBy?: string;
    invalid: boolean;
    onChange: (value: string | number | null | (string | number)[]) => void;
    /** Where a remote select searches, instead of its form's options route. */
    url?: string;
};

/** The options of `field` the server matches to `search`, or labels `values`. */
async function fetchOptions(url: string, params: Record<string, string | undefined>): Promise<SelectOption[]> {
    const query = new URLSearchParams();
    for (const [key, value] of Object.entries(params)) if (value !== undefined && value !== '') query.set(key, value);
    const response = await fetch(`${url}?${query.toString()}`, {
        headers: { Accept: 'application/json' },
        credentials: 'same-origin',
    });
    if (!response.ok) return [];
    const body = (await response.json()) as { options?: SelectOption[] };
    return body.options ?? [];
}

/**
 * A select with a search box: filters its options in the browser, or asks the server as the user
 * types when the field is `remote`. With `multiple`, the chosen options show as removable chips.
 */
export function Combobox({ id, field, schemaPath, value, describedBy, invalid, onChange, url }: Props) {
    const t = useT();
    const endpoint = useContext(FormContext);
    const multiple = Boolean(field.multiple);
    const source = url ?? (endpoint && endpoint.options !== false ? `${endpoint.url}/options/${encodeURIComponent(schemaPath ?? field.name)}` : null);
    const record = endpoint?.record === undefined || endpoint.record === null ? undefined : String(endpoint.record);
    const remote = Boolean(field.remote) && source !== null;
    const selected = multiple ? (Array.isArray(value) ? value.map(String) : []) : value === null || value === undefined || value === '' ? [] : [String(value)];

    const [labels, setLabels] = useState<Record<string, string>>({});
    const [query, setQuery] = useState('');
    const [open, setOpen] = useState(false);
    const [results, setResults] = useState<SelectOption[]>([]);
    const [loading, setLoading] = useState(false);
    const [active, setActive] = useState(0);
    const input = useRef<HTMLInputElement>(null);

    const known: Record<string, string> = { ...labels };
    for (const option of field.options ?? []) known[option.value] = option.label;
    const label = (key: string) => known[key] ?? key;

    const term = query.trim().toLowerCase();
    const matching = remote ? results : (field.options ?? []).filter((option) => option.label.toLowerCase().includes(term));
    const choices = matching.filter((option) => !(multiple && selected.includes(option.value)));
    const full = multiple && field.maxItems !== undefined && selected.length >= field.maxItems;

    // Ask the server for what the user typed, a moment after they stop.
    useEffect(() => {
        if (!remote || !open || !source) return;
        let current = true;
        setLoading(true);
        const timer = setTimeout(() => {
            fetchOptions(source, { search: query, parent: field.parentValue, record })
                .then((options) => {
                    if (!current) return;
                    setResults(options);
                    setActive(0);
                })
                .finally(() => current && setLoading(false));
        }, 250);
        return () => {
            current = false;
            clearTimeout(timer);
        };
    }, [remote, open, query, field.parentValue]); // eslint-disable-line react-hooks/exhaustive-deps

    // Label the values the form starts with.
    const unlabeled = remote ? selected.filter((key) => !(key in known)) : [];
    const missing = unlabeled.join(',');
    useEffect(() => {
        if (!missing || !source) return;
        fetchOptions(source, { values: missing, record }).then((options) =>
            setLabels((current) => ({ ...current, ...Object.fromEntries(options.map((option) => [option.value, option.label])) })),
        );
    }, [missing]); // eslint-disable-line react-hooks/exhaustive-deps

    const cast = (key: string) => (field.numericOptions ? Number(key) : key);

    function pick(option: SelectOption) {
        setLabels((current) => ({ ...current, [option.value]: option.label }));
        setQuery('');
        setActive(0);
        if (multiple) {
            onChange([...selected, option.value].map(cast));
        } else {
            onChange(cast(option.value));
            setOpen(false);
        }
    }

    function remove(key: string) {
        onChange(multiple ? selected.filter((item) => item !== key).map(cast) : null);
        input.current?.focus();
    }

    function keyDown(event: KeyboardEvent<HTMLInputElement>) {
        if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            if (!open) return setOpen(true);
            const step = event.key === 'ArrowDown' ? 1 : -1;
            setActive((index) => (choices.length === 0 ? 0 : (index + step + choices.length) % choices.length));
        } else if (event.key === 'Enter') {
            if (open && choices[active]) {
                event.preventDefault();
                pick(choices[active]);
            }
        } else if (event.key === 'Escape') {
            if (open) event.preventDefault();
            setOpen(false);
            setQuery('');
        } else if (event.key === 'Backspace' && query === '' && multiple && selected.length > 0) {
            remove(selected[selected.length - 1]);
        }
    }

    const listbox = `${id}-listbox`;
    const shown = !multiple && selected.length > 0 && !open ? label(selected[0]) : query;

    return (
        <div className="relative">
            <div
                className={`flex min-h-9.5 flex-wrap items-center gap-1.5 rounded-lg px-2 py-1 shadow-sm ring-1 ring-inset focus-within:ring-2 focus-within:ring-(--polypanel-primary-600) ${
                    invalid ? 'ring-rose-500' : 'ring-gray-300'
                } ${field.disabled ? 'bg-gray-50' : ''}`}
            >
                {multiple &&
                    selected.map((key) => (
                        <span key={key} className="inline-flex items-center gap-1 rounded-md bg-(--polypanel-primary-50) px-2 py-0.5 text-xs font-medium text-(--polypanel-primary-700) ring-1 ring-(--polypanel-primary-600)/20 ring-inset">
                            {t(label(key))}
                            {!field.disabled && (
                                <button type="button" onClick={() => remove(key)} className="rounded hover:bg-(--polypanel-primary-100)">
                                    <span className="sr-only">{t('Remove :name', { name: t(label(key)) })}</span>
                                    <Icon name="x-mark" className="size-3.5" />
                                </button>
                            )}
                        </span>
                    ))}
                <input
                    ref={input}
                    id={id}
                    type="text"
                    role="combobox"
                    autoComplete="off"
                    aria-expanded={open}
                    aria-controls={listbox}
                    aria-autocomplete="list"
                    aria-activedescendant={open && choices[active] ? `${id}-option-${active}` : undefined}
                    aria-describedby={describedBy}
                    aria-invalid={invalid}
                    disabled={field.disabled || full}
                    value={!multiple && selected.length > 0 && !open ? t(shown) : shown}
                    placeholder={!multiple && selected.length > 0 ? t(label(selected[0])) : multiple && selected.length > 0 ? '' : field.placeholder ? t(field.placeholder) : t('Select an option')}
                    onFocus={() => setOpen(true)}
                    onClick={() => setOpen(true)}
                    onBlur={() => {
                        setOpen(false);
                        setQuery('');
                    }}
                    onChange={(event) => {
                        setQuery(event.target.value);
                        setActive(0);
                        setOpen(true);
                    }}
                    onKeyDown={keyDown}
                    className="min-w-24 flex-1 border-0 bg-transparent px-1 py-1 text-sm text-gray-950 outline-none placeholder:text-gray-400 focus:ring-0 focus:outline-none"
                />
                {!multiple && selected.length > 0 && !field.required && !field.disabled && (
                    <button type="button" onClick={() => remove(selected[0])} className="rounded p-0.5 text-gray-400 hover:text-gray-600">
                        <span className="sr-only">{t('Clear')}</span>
                        <Icon name="x-mark" className="size-4" />
                    </button>
                )}
                <Icon name="chevron-up-down" className="size-4 shrink-0 text-gray-400" />
            </div>
            {open && (
                <ul id={listbox} role="listbox" aria-multiselectable={multiple || undefined} className="absolute z-30 mt-1 max-h-60 w-full overflow-auto rounded-lg bg-surface py-1 text-sm shadow-lg ring-1 ring-gray-950/10">
                    {choices.map((option, index) => (
                        <li
                            key={option.value}
                            id={`${id}-option-${index}`}
                            role="option"
                            aria-selected={selected.includes(option.value)}
                            onMouseDown={(event) => {
                                // Keep focus in the input, so the list stays open for the next pick.
                                event.preventDefault();
                                pick(option);
                            }}
                            onMouseEnter={() => setActive(index)}
                            className={`flex cursor-pointer items-center justify-between px-3 py-2 ${index === active ? 'bg-(--polypanel-primary-50) text-(--polypanel-primary-700)' : 'text-gray-950'}`}
                        >
                            {t(option.label)}
                            {selected.includes(option.value) && <Icon name="check-circle" className="size-4" />}
                        </li>
                    ))}
                    {choices.length === 0 && <li className="px-3 py-2 text-gray-500">{loading ? t('Searching…') : t('No options match.')}</li>}
                </ul>
            )}
        </div>
    );
}
