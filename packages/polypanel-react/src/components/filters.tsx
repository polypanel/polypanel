import { useEffect, useRef, useState } from 'react';

import type { Filter, FilterIndicator } from '../types';
import { FieldInput } from './fields';
import { useT } from './i18n';
import { Icon } from './Icon';
import { Components } from './Schema';
import { QueryBuilder } from './queryBuilder';

type Values = Record<string, string>;

const selectClasses =
    'mt-1 block w-full rounded-lg border-0 px-3 py-2 text-sm ring-1 ring-gray-300 ring-inset focus:ring-2 focus:ring-(--polypanel-primary-600)';

/** How many filters have a value: a form filter counts once, however many of its fields are filled. */
export function countActive(filters: Filter[], values: Values): number {
    return filters.filter((filter) =>
        filter.type === 'form' ? Object.keys(values).some((key) => key.startsWith(`${filter.name}.`) && values[key]) : Boolean(values[filter.name]),
    ).length;
}

type PanelProps = {
    filters: Filter[];
    values: Values;
    onChange: (values: Values) => void;
    onReset: () => void;
};

/** The dropdown of a table's filters: selects, yes/no filters, and filters with fields of their own. */
export function FilterPanel({ filters, values, onChange, onReset }: PanelProps) {
    const t = useT();
    // Typing in a form filter's fields waits for a pause before the table reloads.
    const [draft, setDraft] = useState(values);
    const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
    useEffect(() => setDraft(values), [values]);
    useEffect(() => () => clearTimeout(timer.current), []);

    function set(key: string, value: string, wait: boolean) {
        const next = { ...draft, [key]: value };
        setDraft(next);
        clearTimeout(timer.current);
        if (wait) timer.current = setTimeout(() => onChange(next), 500);
        else onChange(next);
    }

    return (
        <div
            className={`absolute top-full end-0 z-20 mt-2 max-h-[70vh] space-y-4 overflow-y-auto rounded-xl bg-surface p-4 shadow-lg ring-1 ring-gray-950/5 ${filters.some((filter) => filter.type === 'query_builder') ? 'w-96' : 'w-80'}`}
        >
            <div className="flex items-center justify-between">
                <p className="text-sm font-semibold">{t('Filters')}</p>
                <button type="button" onClick={onReset} className="text-sm font-medium text-rose-600">
                    {t('Reset')}
                </button>
            </div>
            {filters.map((filter) =>
                filter.type === 'query_builder' ? (
                    <QueryBuilder key={filter.name} name={filter.name} label={filter.label} constraints={filter.constraints} value={draft[filter.name]} onChange={(value) => set(filter.name, value, false)} />
                ) : filter.type === 'select' && filter.multiple ? (
                    <fieldset key={filter.name}>
                        <legend className="text-sm font-medium text-gray-700">{t(filter.label)}</legend>
                        <div className="mt-1 space-y-1.5">
                            {filter.options.map((option) => {
                                const picked = (draft[filter.name] ?? '').split(',').filter(Boolean);
                                return (
                                    <label key={option.value} className="flex items-center gap-2 text-sm text-gray-950">
                                        <input
                                            type="checkbox"
                                            checked={picked.includes(option.value)}
                                            onChange={(event) =>
                                                set(filter.name, (event.target.checked ? [...picked, option.value] : picked.filter((item) => item !== option.value)).join(','), false)
                                            }
                                            className="size-4 rounded border-gray-300 accent-(--polypanel-primary-600)"
                                        />
                                        {t(option.label)}
                                    </label>
                                );
                            })}
                        </div>
                    </fieldset>
                ) : filter.type === 'form' ? (
                    <fieldset key={filter.name} className="space-y-3">
                        <legend className="text-sm font-medium text-gray-700">{t(filter.label)}</legend>
                        <Components
                            fields={filter.form.fields}
                            columns={filter.form.columns}
                            errors={{}}
                            render={(field) => {
                                const key = `${filter.name}.${field.name}`;
                                return (
                                    <FieldInput
                                        field={{ ...field, required: false }}
                                        idPrefix={`filter-${filter.name}`}
                                        value={draft[key] ?? null}
                                        errors={{}}
                                        onChange={(value) =>
                                            set(key, value === null || value === undefined ? '' : String(value), field.kind === 'text' || field.kind === 'number' || field.kind === 'email')
                                        }
                                    />
                                );
                            }}
                        />
                    </fieldset>
                ) : (
                    <label key={filter.name} className="block">
                        <span className="text-sm font-medium text-gray-700">{t(filter.label)}</span>
                        <select value={draft[filter.name] ?? ''} onChange={(event) => set(filter.name, event.target.value, false)} className={selectClasses}>
                            <option value="">{filter.type === 'select' && filter.placeholder ? t(filter.placeholder) : t('All')}</option>
                            {filter.type === 'select' ? (
                                filter.options.map((option) => (
                                    <option key={option.value} value={option.value}>
                                        {t(option.label)}
                                    </option>
                                ))
                            ) : (
                                <>
                                    <option value="true">{t('Yes')}</option>
                                    <option value="false">{t('No')}</option>
                                </>
                            )}
                        </select>
                    </label>
                ),
            )}
        </div>
    );
}

type IndicatorProps = {
    indicators: FilterIndicator[];
    onRemove: (keys: string[]) => void;
    onClear: () => void;
};

/** The active filters as chips over the table, each with a button that removes it. */
export function FilterIndicators({ indicators, onRemove, onClear }: IndicatorProps) {
    const t = useT();
    if (indicators.length === 0) return null;
    return (
        <div className="flex flex-wrap items-center gap-2 border-b border-gray-200 bg-gray-50/60 px-4 py-2 text-sm">
            <span className="font-medium text-gray-700">{t('Active filters')}</span>
            {indicators.map((indicator) => (
                <span
                    key={indicator.remove.join(',')}
                    className="inline-flex items-center gap-1 rounded-md bg-(--polypanel-primary-50) py-0.5 ps-2 pe-1 text-xs font-medium text-(--polypanel-primary-700) ring-1 ring-(--polypanel-primary-600)/20 ring-inset"
                >
                    {indicator.label}
                    <button type="button" onClick={() => onRemove(indicator.remove)} className="rounded p-0.5 hover:bg-(--polypanel-primary-100)">
                        <span className="sr-only">{t('Remove filter: :label', { label: indicator.label })}</span>
                        <Icon name="x-mark" className="size-3.5" />
                    </button>
                </span>
            ))}
            <button type="button" onClick={onClear} className="ms-auto text-xs font-medium text-gray-500 hover:text-gray-700">
                {t('Clear all')}
            </button>
        </div>
    );
}
