import { type ReactNode, useState } from 'react';

import type { Field, LayoutKind } from '../types';
import { hasError } from './fields';
import { useT } from './i18n';
import { Icon } from './Icon';

const spans: Record<number, string> = { 1: 'sm:col-span-1', 2: 'sm:col-span-2', 3: 'sm:col-span-3', 4: 'sm:col-span-4' };
const grids: Record<number, string> = { 1: 'sm:grid-cols-1', 2: 'sm:grid-cols-2', 3: 'sm:grid-cols-3', 4: 'sm:grid-cols-4' };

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
    /** Whether a field or layout shows; a form passes one that checks `visibleWhen`. */
    visible?: (field: Field) => boolean;
};

const always = () => true;

/**
 * Lays out a form's fields or an infolist's entries in a grid, with sections, fieldsets and tabs.
 * At the top level (`card`), runs of plain fields are wrapped in a card.
 */
export function Components({ fields: all, columns, card = false, errors, render, visible = always }: ComponentsProps) {
    const fields = all.filter((field) => field.kind !== 'hidden' && visible(field));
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
                    {isLayout(field) ? <Layout field={field} errors={errors} render={render} visible={visible} /> : render(field)}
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
                        <Layout field={group.fields[0]} errors={errors} render={render} visible={visible} />
                    </div>
                ) : (
                    <div key={`fields-${index}`} className="rounded-xl bg-surface p-6 shadow-sm ring-1 ring-gray-950/5 sm:col-span-full">
                        {grid(group.fields)}
                    </div>
                ),
            )}
        </div>
    );
}

type LayoutProps = {
    field: Field;
    errors: Record<string, string | undefined>;
    render: (field: Field) => ReactNode;
    visible: (field: Field) => boolean;
};

function Layout({ field, errors, render, visible }: LayoutProps) {
    const t = useT();
    const [collapsed, setCollapsed] = useState(field.collapsed);
    const [chosen, setActive] = useState(0);
    const children = (field.schema ?? []).filter(visible);
    // When the chosen tab is hidden, show the first one.
    const active = chosen < children.length ? chosen : 0;
    const columns = field.columns ?? 1;
    const inner = <Components fields={children} columns={columns} errors={errors} render={render} visible={visible} />;

    switch (field.kind) {
        case 'section':
            return (
                <section className="rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
                    <header className={`flex items-start justify-between gap-4 px-6 py-4 ${collapsed ? '' : 'border-b border-gray-200'}`}>
                        <div>
                            <h2 className="text-base font-semibold text-gray-950">{t(field.label ?? '')}</h2>
                            {field.description && <p className="mt-1 text-sm text-gray-500">{t(field.description)}</p>}
                        </div>
                        {field.collapsible && (
                            <button type="button" onClick={() => setCollapsed(!collapsed)} className="rounded-lg p-1 text-gray-400 hover:bg-gray-100" aria-expanded={!collapsed}>
                                <span className="sr-only">{collapsed ? t('Expand') : t('Collapse')}</span>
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
                    <legend className="px-2 text-sm font-medium text-gray-950">{t(field.label ?? '')}</legend>
                    {inner}
                </fieldset>
            );
        case 'tabs':
            return (
                <div className="rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
                    <nav className="flex gap-1 overflow-x-auto border-b border-gray-200 px-4" role="tablist" aria-label={t(field.label ?? '')}>
                        {children.map((tab, index) => {
                            const invalid = leafNames(tab).some((name) => hasError(errors, name));
                            return (
                                <button
                                    key={tab.name}
                                    type="button"
                                    role="tab"
                                    aria-selected={index === active}
                                    onClick={() => setActive(index)}
                                    className={`-mb-px flex items-center gap-2 border-b-2 px-3 py-3 text-sm font-medium whitespace-nowrap ${
                                        index === active ? 'border-(--tram-primary-600) text-(--tram-primary-600)' : 'border-transparent text-gray-500 hover:text-gray-700'
                                    }`}
                                >
                                    {t(tab.label ?? "")}
                                    {invalid && <span className="size-2 rounded-full bg-rose-500" aria-label={t('Has errors')} />}
                                </button>
                            );
                        })}
                    </nav>
                    {children.map((tab, index) => (
                        <div key={tab.name} role="tabpanel" hidden={index !== active} className="p-6">
                            <Components fields={tab.schema ?? []} columns={tab.columns ?? 1} errors={errors} render={render} visible={visible} />
                        </div>
                    ))}
                </div>
            );
        default:
            return inner;
    }
}

