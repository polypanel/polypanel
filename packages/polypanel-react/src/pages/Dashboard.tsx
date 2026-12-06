import { Link, router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { Chart } from '../components/Chart';
import { CellValue } from '../components/format';
import { Icon } from '../components/Icon';
import { useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import { iconClasses, isColor } from '../components/theme';
import { FieldInput } from '../components/fields';
import { Components } from '../components/Schema';
import { registry } from '../registry';
import type { CustomWidget, DashboardFilters, PanelProps, TableWidget, Widget } from '../types';

/** Runs of stats share a row; charts, tables, and custom widgets fill a two-column grid. */
function rows(widgets: Widget[]): (StatWidget[] | Exclude<Widget, { type: 'stat' }>)[] {
    const result: (StatWidget[] | Exclude<Widget, { type: 'stat' }>)[] = [];
    for (const widget of widgets) {
        if (widget.type === 'stat') {
            const last = result[result.length - 1];
            if (Array.isArray(last)) last.push(widget);
            else result.push([widget]);
        } else {
            result.push(widget);
        }
    }
    return result;
}

type StatWidget = Extract<Widget, { type: 'stat' }>;
type FilterValues = Record<string, string | null>;

/** The query string a visit or a poll sends the filters in. */
function filterParams(values: FilterValues): Record<string, string> {
    const params: Record<string, string> = {};
    for (const [name, value] of Object.entries(values)) if (value) params[`filters[${name}]`] = value;
    return params;
}

/** The widget as the page gave it, refreshed from the server every `polling` seconds. */
function usePolled<W extends Widget>(widget: W, url: string, filters: FilterValues): W {
    const [current, setCurrent] = useState(widget);
    useEffect(() => setCurrent(widget), [widget]);
    const query = new URLSearchParams(filterParams(filters)).toString();
    useEffect(() => {
        if (!widget.polling) return;
        const timer = setInterval(() => {
            if (document.visibilityState !== 'visible') return;
            fetch(`${url}/widgets/${widget.id}${query ? `?${query}` : ''}`, { credentials: 'same-origin', headers: { Accept: 'application/json' } })
                .then((response) => (response.ok ? (response.json() as Promise<W>) : null))
                .then((fresh) => fresh && setCurrent(fresh))
                .catch(() => {});
        }, widget.polling * 1000);
        return () => clearInterval(timer);
    }, [widget.id, widget.polling, url, query]);
    return current;
}

export default function Dashboard({ panel, widgets, filters = null }: { panel: PanelProps; widgets: Widget[]; filters?: DashboardFilters | null }) {
    const t = useT();
    const values = filters?.values ?? {};
    return (
        <Layout panel={panel} title={t('Dashboard')}>
            {filters && <FilterForm url={panel.dashboardUrl} filters={filters} />}
            {widgets.length === 0 ? (
                <p className="rounded-xl bg-surface p-6 text-sm text-gray-500 shadow-sm ring-1 ring-gray-950/5">
                    Welcome to {panel.brandName}. Add widgets to your panel with <code>.widgets([...])</code>.
                </p>
            ) : (
                <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                    {rows(widgets).map((row) =>
                        Array.isArray(row) ? (
                            <div key={`stats-${row[0].id}`} className="grid grid-cols-1 gap-6 sm:grid-cols-2 lg:col-span-2 xl:grid-cols-4">
                                {row.map((stat) => (
                                    <StatCard key={stat.id} stat={stat} url={panel.dashboardUrl} filters={values} />
                                ))}
                            </div>
                        ) : (
                            <div key={row.id} className={row.span === 'full' ? 'lg:col-span-2' : ''}>
                                <PolledWidget widget={row} url={panel.dashboardUrl} filters={values} />
                            </div>
                        ),
                    )}
                </div>
            )}
        </Layout>
    );
}

/** The filters above the widgets; a change reloads the widgets, and the URL keeps the values. */
function FilterForm({ url, filters }: { url: string; filters: DashboardFilters }) {
    const t = useT();
    const [draft, setDraft] = useState<FilterValues>(filters.values);
    const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
    useEffect(() => setDraft(filters.values), [filters.values]);
    useEffect(() => () => clearTimeout(timer.current), []);

    function apply(next: FilterValues) {
        router.get(url, filterParams(next), { preserveState: true, preserveScroll: true, replace: true, only: ['widgets', 'filters'] });
    }

    function set(name: string, value: string | null, wait: boolean) {
        const next = { ...draft, [name]: value };
        setDraft(next);
        clearTimeout(timer.current);
        if (wait) timer.current = setTimeout(() => apply(next), 500);
        else apply(next);
    }

    function reset() {
        clearTimeout(timer.current);
        setDraft(Object.fromEntries(Object.keys(draft).map((name) => [name, null])));
        apply({});
    }

    const active = Object.values(draft).some(Boolean);
    return (
        <section className="rounded-xl bg-surface p-4 shadow-sm ring-1 ring-gray-950/5 sm:p-6" aria-label={t('Filters')}>
            <Components
                fields={filters.form.fields}
                columns={filters.form.columns}
                errors={{}}
                card={false}
                render={(field) => (
                    <FieldInput
                        field={{ ...field, required: false }}
                        idPrefix="dashboard-filter"
                        value={draft[field.name] ?? null}
                        errors={{}}
                        onChange={(value) => set(field.name, value === null || value === undefined || value === '' ? null : String(value), ['text', 'number', 'email'].includes(field.kind))}
                    />
                )}
            />
            {active && (
                <div className="mt-4 flex justify-end">
                    <button type="button" onClick={reset} className="text-sm font-medium text-rose-600 hover:text-rose-700">
                        {t('Reset')}
                    </button>
                </div>
            )}
        </section>
    );
}

function PolledWidget({ widget: given, url, filters }: { widget: Exclude<Widget, { type: 'stat' }>; url: string; filters: FilterValues }) {
    const widget = usePolled(given, url, filters);
    if (widget.type === 'chart') return <Chart widget={widget} />;
    if (widget.type === 'table') return <TableCard widget={widget} />;
    return <CustomCard widget={widget} filters={filters} />;
}

function CustomCard({ widget, filters }: { widget: CustomWidget; filters: FilterValues }) {
    const t = useT();
    const Custom = registry.widget(widget.component);
    const body = Custom ? (
        <Custom props={widget.props} heading={widget.heading} filters={filters} />
    ) : (
        <p className="rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-800 ring-1 ring-amber-600/20">{t('No component is registered for :name.', { name: widget.component })}</p>
    );
    return (
        <section className="h-full rounded-xl bg-surface p-6 shadow-sm ring-1 ring-gray-950/5">
            {widget.heading && <h2 className="mb-4 text-base font-semibold text-gray-950">{t(widget.heading)}</h2>}
            {body}
        </section>
    );
}

function StatCard({ stat: given, url, filters }: { stat: StatWidget; url: string; filters: FilterValues }) {
    const t = useT();
    const stat = usePolled(given, url, filters);
    return (
        <div className="rounded-xl bg-surface p-6 shadow-sm ring-1 ring-gray-950/5">
            <div className="flex items-center gap-3">
                {stat.icon && (
                    <span className={`grid size-10 place-items-center rounded-lg ${iconClasses[isColor(stat.color) ? stat.color : 'primary']}`}>
                        <Icon name={stat.icon} className="size-5" />
                    </span>
                )}
                <p className="text-sm font-medium text-gray-500">{t(stat.label)}</p>
            </div>
            <p className="mt-4 text-3xl font-semibold tracking-tight text-gray-950">
                {stat.prefix}
                {new Intl.NumberFormat().format(stat.value)}
            </p>
            {stat.description && <p className="mt-1 text-sm text-gray-500">{t(stat.description)}</p>}
        </div>
    );
}

function TableCard({ widget }: { widget: TableWidget }) {
    const t = useT();
    return (
        <section className="h-full overflow-hidden rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
            <div className="flex items-center justify-between px-6 py-4">
                <h2 className="text-base font-semibold text-gray-950">{t(widget.heading)}</h2>
                <Link href={widget.url} className="text-sm font-medium text-(--polypanel-primary-600) hover:text-(--polypanel-primary-700)">
                    {t('View all')}
                </Link>
            </div>
            <div className="overflow-x-auto">
                <table className="min-w-full divide-y divide-gray-200 text-sm">
                    <thead className="bg-gray-50">
                        <tr>
                            {widget.columns.map((column) => (
                                <th key={column.name} scope="col" className="px-6 py-3 text-start font-semibold whitespace-nowrap text-gray-950">
                                    {t(column.label)}
                                </th>
                            ))}
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-gray-100">
                        {widget.records.length === 0 && (
                            <tr>
                                <td colSpan={widget.columns.length} className="px-6 py-8 text-center text-gray-400">
                                    {t('No records yet.')}
                                </td>
                            </tr>
                        )}
                        {widget.records.map((record, index) => (
                            <tr key={index} className="hover:bg-gray-50">
                                {widget.columns.map((column, position) => {
                                    const value = column.name.split('.').reduce<unknown>((current, part) => (current as Record<string, unknown> | null)?.[part], record);
                                    const cell = <CellValue column={column} value={value} />;
                                    const url = record._url as string | undefined;
                                    return (
                                        <td key={column.name} className="px-6 py-3 whitespace-nowrap text-gray-700">
                                            {position === 0 && url ? (
                                                <Link href={url} className="font-medium text-gray-950 hover:text-(--polypanel-primary-600)">
                                                    {cell}
                                                </Link>
                                            ) : (
                                                cell
                                            )}
                                        </td>
                                    );
                                })}
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
        </section>
    );
}
