import { Link } from '@inertiajs/react';

import { Chart } from '../components/Chart';
import { CellValue } from '../components/format';
import { Icon } from '../components/Icon';
import { useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import { iconClasses, isColor } from '../components/theme';
import type { PanelProps, Stat, TableWidget, Widget } from '../types';

/** Runs of stats share a row; charts and tables fill a two-column grid. */
function rows(widgets: Widget[]): (Stat[] | Exclude<Widget, { type: 'stat' }>)[] {
    const result: (Stat[] | Exclude<Widget, { type: 'stat' }>)[] = [];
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

export default function Dashboard({ panel, widgets }: { panel: PanelProps; widgets: Widget[] }) {
    const t = useT();
    return (
        <Layout panel={panel} title={t('Dashboard')}>
            {widgets.length === 0 ? (
                <p className="rounded-xl bg-surface p-6 text-sm text-gray-500 shadow-sm ring-1 ring-gray-950/5">
                    Welcome to {panel.brandName}. Add widgets to your panel with <code>.widgets([...])</code>.
                </p>
            ) : (
                <div className="grid gap-6 lg:grid-cols-2">
                    {rows(widgets).map((row, index) =>
                        Array.isArray(row) ? (
                            <div key={index} className="grid gap-6 sm:grid-cols-2 lg:col-span-2 xl:grid-cols-4">
                                {row.map((stat) => (
                                    <StatCard key={stat.label} stat={stat} />
                                ))}
                            </div>
                        ) : (
                            <div key={index} className={row.span === 'full' ? 'lg:col-span-2' : ''}>
                                {row.type === 'chart' ? <Chart widget={row} /> : <TableCard widget={row} />}
                            </div>
                        ),
                    )}
                </div>
            )}
        </Layout>
    );
}

function StatCard({ stat }: { stat: Stat }) {
    const t = useT();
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
                <Link href={widget.url} className="text-sm font-medium text-(--tram-primary-600) hover:text-(--tram-primary-700)">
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
                                                <Link href={url} className="font-medium text-gray-950 hover:text-(--tram-primary-600)">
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
