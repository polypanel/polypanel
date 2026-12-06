import { type ReactNode, useContext, useEffect, useRef, useState } from 'react';

import type { Field, LayoutKind } from '../types';
import { Button } from './Button';
import { Decoration, decorations } from './decorations';
import { hasError } from './fields';
import { useT } from './i18n';
import { Icon } from './Icon';
import { WizardContext } from './wizard';

const spans: Record<number, string> = { 1: 'sm:col-span-1', 2: 'sm:col-span-2', 3: 'sm:col-span-3', 4: 'sm:col-span-4' };
const grids: Record<number, string> = { 1: 'sm:grid-cols-1', 2: 'sm:grid-cols-2', 3: 'sm:grid-cols-3', 4: 'sm:grid-cols-4' };

const layouts: LayoutKind[] = ['section', 'grid', 'flex', 'fieldset', 'tabs', 'tab', 'wizard', 'step'];

/** Whether a component lays out others instead of holding a value. */
export function isLayout(field: Field): boolean {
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
                    {leaf(field)}
                </div>
            ))}
        </div>
    );

    /** A layout, a component that only shows something, or a field or entry from `render`. */
    function leaf(field: Field) {
        if (isLayout(field)) return <Layout field={field} errors={errors} render={render} visible={visible} />;
        if (decorations.includes(field.kind)) return <Decoration field={field} />;
        return render(field);
    }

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
    const children = (field.schema ?? []).filter(visible);
    // Tabs that keep the open tab in the address start with the one it names.
    const tabKey = typeof field.props?.persistTab === 'string' ? field.props.persistTab : null;
    const [chosen, setChosen] = useState(() => {
        if (!tabKey || typeof window === 'undefined') return 0;
        const named = new URLSearchParams(window.location.search).get(tabKey);
        const index = children.findIndex((tab) => tab.name === named);
        return index === -1 ? 0 : index;
    });
    function setActive(index: number) {
        setChosen(index);
        if (!tabKey) return;
        const url = new URL(window.location.href);
        if (index === 0) url.searchParams.delete(tabKey);
        else url.searchParams.set(tabKey, children[index]?.name ?? '');
        // Keep Inertia's page state, so going back and forth still works.
        window.history.replaceState(window.history.state, '', url);
    }
    // When the chosen tab is hidden, show the first one.
    const active = chosen < children.length ? chosen : 0;
    const columns = field.columns ?? 1;
    const inner = <Components fields={children} columns={columns} errors={errors} render={render} visible={visible} />;
    const leaf = (child: Field) =>
        isLayout(child) ? <Layout field={child} errors={errors} render={render} visible={visible} /> : decorations.includes(child.kind) ? <Decoration field={child} /> : render(child);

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
                                        index === active ? 'border-(--polypanel-primary-600) text-(--polypanel-primary-600)' : 'border-transparent text-gray-500 hover:text-gray-700'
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
        case 'flex':
            return (
                <div className="flex flex-wrap gap-6">
                    {children.map((child) => (
                        <div key={child.name} className="min-w-48 flex-1">
                            {leaf(child)}
                        </div>
                    ))}
                </div>
            );
        case 'wizard':
            return <Wizard field={field} steps={children} errors={errors} render={render} visible={visible} />;
        default:
            return inner;
    }
}

type WizardProps = LayoutProps & { steps: Field[] };

/**
 * A form in steps. Next asks the server to check the steps so far, through the form's
 * `WizardContext`, and the form shows its submit button on the last step.
 */
function Wizard({ field, steps, errors, render, visible }: WizardProps) {
    const t = useT();
    const control = useContext(WizardContext);
    const [chosen, setCurrent] = useState(0);
    // The furthest step reached, up to which users may go back and forth.
    const [reached, setReached] = useState(control?.editing ? steps.length - 1 : 0);
    const [checking, setChecking] = useState(false);
    const top = useRef<HTMLDivElement>(null);
    // When the chosen step is hidden, show the last one.
    const current = Math.min(chosen, steps.length - 1);
    const last = current === steps.length - 1;

    useEffect(() => {
        control?.setLast(last);
    }, [control, last]);

    function go(index: number) {
        setCurrent(index);
        setReached((furthest) => Math.max(furthest, index));
        top.current?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    }

    async function next() {
        if (last || checking) return;
        setChecking(true);
        const valid = control ? await control.check(steps[current].name) : true;
        setChecking(false);
        if (valid) go(current + 1);
    }

    if (control) control.next.current = next;

    // After a save the server refused, show the first step with an error.
    const invalid = steps.map((step) => leafNames(step).some((name) => hasError(errors, name)));
    const firstInvalid = invalid.indexOf(true);
    useEffect(() => {
        if (firstInvalid !== -1 && !invalid[current]) go(firstInvalid);
        // Only when the errors change.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [errors]);

    return (
        <div ref={top} className="scroll-mt-4 rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
            <ol className="grid border-b border-gray-200 sm:auto-cols-fr sm:grid-flow-col">
                {steps.map((step, index) => {
                    const done = index < current;
                    const open = field.skippable || index <= reached;
                    return (
                        <li key={step.name} className="flex">
                            <button
                                type="button"
                                disabled={!open || index === current}
                                aria-current={index === current ? 'step' : undefined}
                                onClick={() => go(index)}
                                className="flex w-full items-center gap-3 px-6 py-4 text-start disabled:cursor-default"
                            >
                                <span
                                    className={`grid size-9 shrink-0 place-items-center rounded-full text-sm font-semibold ${
                                        invalid[index]
                                            ? 'bg-rose-50 text-rose-600 ring-2 ring-rose-500'
                                            : index === current
                                              ? 'text-(--polypanel-primary-600) ring-2 ring-(--polypanel-primary-600)'
                                              : done
                                                ? 'bg-(--polypanel-primary-600) text-white'
                                                : 'text-gray-500 ring-2 ring-gray-300'
                                    }`}
                                >
                                    {done && !invalid[index] ? <Icon name="check" className="size-5" /> : step.icon ? <Icon name={step.icon} className="size-5" /> : index + 1}
                                </span>
                                <span className="min-w-0">
                                    <span className={`block text-sm font-medium ${index === current ? 'text-(--polypanel-primary-600)' : 'text-gray-950'}`}>{t(step.label ?? '')}</span>
                                    {step.description && <span className="block text-sm text-gray-500">{t(step.description)}</span>}
                                </span>
                            </button>
                        </li>
                    );
                })}
            </ol>
            {steps.map((step, index) => (
                <div
                    key={step.name}
                    hidden={index !== current}
                    className="p-6"
                    onKeyDown={(event) => {
                        // Enter in a one-line input goes to the next step, as it would submit a form.
                        const target = event.target as HTMLElement;
                        if (event.key !== 'Enter' || event.defaultPrevented || last || event.nativeEvent.isComposing || target.tagName !== 'INPUT' || target.getAttribute('aria-expanded') === 'true') return;
                        event.preventDefault();
                        next();
                    }}
                >
                    <Components fields={step.schema ?? []} columns={step.columns ?? 1} errors={errors} render={render} visible={visible} />
                </div>
            ))}
            <div className="flex items-center justify-between gap-3 border-t border-gray-200 px-6 py-4">
                <div>
                    {current > 0 && (
                        <Button variant="secondary" onClick={() => go(current - 1)}>
                            {t('Back')}
                        </Button>
                    )}
                </div>
                {!last && (
                    <Button onClick={next} disabled={checking}>
                        {checking ? t('Checking…') : t('Next')}
                    </Button>
                )}
            </div>
        </div>
    );
}

