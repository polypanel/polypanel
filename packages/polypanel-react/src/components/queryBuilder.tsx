import { useEffect, useState } from 'react';

import type { QueryConstraint, QueryRule } from '../types';
import { Button } from './Button';
import { useT } from './i18n';
import { Icon } from './Icon';

/** What each operator reads as. */
const operatorLabels: Record<string, string> = {
    contains: 'contains',
    not_contains: 'does not contain',
    starts_with: 'starts with',
    ends_with: 'ends with',
    equals: 'is',
    not_equals: 'is not',
    eq: 'equals',
    ne: 'does not equal',
    gt: 'is more than',
    gte: 'is at least',
    lt: 'is less than',
    lte: 'is at most',
    on: 'is on',
    before: 'is before',
    after: 'is after',
    is_true: 'is true',
    is_false: 'is false',
    is: 'is any of',
    is_not: 'is none of',
    is_filled: 'is filled',
    is_blank: 'is blank',
};

/** Operators that compare with nothing. */
const valueless = ['is_filled', 'is_blank', 'is_true', 'is_false'];

/** The groups of rules a query builder filter's value holds. */
export function parseRules(value: string | undefined): QueryRule[][] {
    if (!value) return [];
    try {
        const groups = JSON.parse(value) as unknown;
        if (!Array.isArray(groups)) return [];
        return groups.filter(Array.isArray).map((group) => (group as QueryRule[]).filter((rule) => rule && typeof rule.constraint === 'string'));
    } catch {
        return [];
    }
}

const inputClasses =
    'block w-full rounded-lg border-0 px-2.5 py-1.5 text-sm text-gray-950 shadow-sm ring-1 ring-gray-300 ring-inset focus:ring-2 focus:ring-(--polypanel-primary-600)';

type Props = {
    name: string;
    label: string;
    constraints: QueryConstraint[];
    value: string | undefined;
    onChange: (value: string) => void;
};

/**
 * Rules users write about a table's columns: each group's rules must all match, and a row shows
 * when any group matches. Changes apply with the Apply button.
 */
export function QueryBuilder({ name, label, constraints, value, onChange }: Props) {
    const t = useT();
    const [groups, setGroups] = useState<QueryRule[][]>(() => parseRules(value));
    useEffect(() => setGroups(parseRules(value)), [value]);

    const fresh = (): QueryRule => {
        const first = constraints[0];
        return { constraint: first?.name ?? '', operator: first?.operators[0] ?? '', value: '' };
    };
    const update = (group: number, index: number, rule: QueryRule) => setGroups((current) => current.map((rules, at) => (at === group ? rules.map((item, i) => (i === index ? rule : item)) : rules)));
    const remove = (group: number, index: number) =>
        setGroups((current) => current.map((rules, at) => (at === group ? rules.filter((_, i) => i !== index) : rules)).filter((rules) => rules.length > 0));
    const apply = () => {
        const kept = groups.map((rules) => rules.filter((rule) => rule.constraint && rule.operator)).filter((rules) => rules.length > 0);
        onChange(kept.length ? JSON.stringify(kept) : '');
    };

    return (
        <fieldset className="space-y-3">
            <legend className="text-sm font-medium text-gray-700">{t(label)}</legend>
            {groups.length === 0 && <p className="text-sm text-gray-500">{t('No rules yet.')}</p>}
            {groups.map((rules, group) => (
                <div key={group}>
                    {group > 0 && <p className="mb-2 text-center text-xs font-semibold tracking-wide text-gray-500 uppercase">{t('or')}</p>}
                    <div className="space-y-2 rounded-lg bg-gray-50 p-2 ring-1 ring-gray-200" role="group" aria-label={t('Group :number', { number: group + 1 })}>
                        {rules.map((rule, index) => {
                            const constraint = constraints.find((candidate) => candidate.name === rule.constraint) ?? constraints[0];
                            const id = `${name}-${group}-${index}`;
                            return (
                                <div key={index} className="space-y-1.5">
                                    {index > 0 && <p className="text-xs font-semibold text-gray-500">{t('and')}</p>}
                                    <div className="flex gap-1.5">
                                        <select
                                            aria-label={t('Column')}
                                            id={`${id}-constraint`}
                                            value={rule.constraint}
                                            onChange={(event) => {
                                                const next = constraints.find((candidate) => candidate.name === event.target.value);
                                                update(group, index, { constraint: event.target.value, operator: next?.operators[0] ?? '', value: '' });
                                            }}
                                            className={inputClasses}
                                        >
                                            {constraints.map((candidate) => (
                                                <option key={candidate.name} value={candidate.name}>
                                                    {t(candidate.label)}
                                                </option>
                                            ))}
                                        </select>
                                        <button type="button" onClick={() => remove(group, index)} className="shrink-0 rounded-lg p-1.5 text-gray-400 hover:bg-gray-100 hover:text-rose-600">
                                            <span className="sr-only">{t('Remove rule')}</span>
                                            <Icon name="trash" className="size-4" />
                                        </button>
                                    </div>
                                    <select
                                        aria-label={t('Operator')}
                                        value={rule.operator}
                                        onChange={(event) => update(group, index, { ...rule, operator: event.target.value, value: valueless.includes(event.target.value) ? '' : rule.value })}
                                        className={inputClasses}
                                    >
                                        {constraint?.operators.map((operator) => (
                                            <option key={operator} value={operator}>
                                                {t(operatorLabels[operator] ?? operator)}
                                            </option>
                                        ))}
                                    </select>
                                    {constraint && !valueless.includes(rule.operator) && <RuleValue constraint={constraint} rule={rule} onChange={(next) => update(group, index, { ...rule, value: next })} />}
                                </div>
                            );
                        })}
                        <button
                            type="button"
                            onClick={() => setGroups((current) => current.map((rules, at) => (at === group ? [...rules, fresh()] : rules)))}
                            className="inline-flex items-center gap-1 text-xs font-medium text-(--polypanel-primary-600) hover:underline"
                        >
                            <Icon name="plus" className="size-3.5" />
                            {t('Add rule')}
                        </button>
                    </div>
                </div>
            ))}
            <div className="flex flex-wrap items-center justify-between gap-2">
                <button type="button" onClick={() => setGroups((current) => [...current, [fresh()]])} className="inline-flex items-center gap-1 text-sm font-medium text-(--polypanel-primary-600) hover:underline">
                    <Icon name="plus" className="size-4" />
                    {groups.length === 0 ? t('Add rule') : t('Add "or" group')}
                </button>
                <Button onClick={apply}>{t('Apply rules')}</Button>
            </div>
        </fieldset>
    );
}

/** The value a rule compares with, in an input that fits its constraint. */
function RuleValue({ constraint, rule, onChange }: { constraint: QueryConstraint; rule: QueryRule; onChange: (value: string | string[]) => void }) {
    const t = useT();
    if (constraint.kind === 'select') {
        const picked = Array.isArray(rule.value) ? rule.value : rule.value ? [rule.value] : [];
        return (
            <div className="max-h-32 space-y-1 overflow-y-auto rounded-lg bg-surface p-2 ring-1 ring-gray-300 ring-inset" role="group" aria-label={t('Values')}>
                {constraint.options?.map((option) => (
                    <label key={option.value} className="flex items-center gap-2 text-sm text-gray-950">
                        <input
                            type="checkbox"
                            checked={picked.includes(option.value)}
                            onChange={(event) => onChange(event.target.checked ? [...picked, option.value] : picked.filter((item) => item !== option.value))}
                            className="size-4 rounded border-gray-300 accent-(--polypanel-primary-600)"
                        />
                        {t(option.label)}
                    </label>
                ))}
            </div>
        );
    }
    const type = constraint.kind === 'number' ? 'number' : constraint.kind === 'date' ? 'date' : 'text';
    return (
        <input
            type={type}
            aria-label={t('Value')}
            step={type === 'number' ? 'any' : undefined}
            value={typeof rule.value === 'string' ? rule.value : ''}
            onChange={(event) => onChange(event.target.value)}
            className={inputClasses}
        />
    );
}
