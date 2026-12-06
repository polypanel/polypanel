import { Layout, type PanelProps, useT } from '@polypanel/react';

type Props = {
    panel: PanelProps;
    title: string;
    inventoryValue: number;
    inventory: { name: string; value: number }[];
    countries: { country: string; customers: number }[];
};

const money = new Intl.NumberFormat(undefined, { style: 'currency', currency: 'USD' });

/** A custom panel page: any React, inside the panel's layout. */
export default function Reports({ panel, title, inventoryValue, inventory, countries }: Props) {
    const t = useT();
    const largest = Math.max(...inventory.map((row) => row.value), 1);

    return (
        <Layout panel={panel} title={t(title)} breadcrumbs={[{ label: t('Insights') }, { label: t(title) }]}>
            <div className="grid gap-6 lg:grid-cols-3">
                <section className="rounded-xl bg-surface p-6 shadow-sm ring-1 ring-gray-950/5 lg:col-span-2">
                    <h2 className="text-base font-semibold text-gray-950">{t('Inventory value')}</h2>
                    <p className="mt-1 text-3xl font-semibold tracking-tight text-gray-950">{money.format(inventoryValue)}</p>
                    <p className="text-sm text-gray-500">{t('Price times units in stock, by product.')}</p>
                    <ul className="mt-6 space-y-3">
                        {inventory.map((row) => (
                            <li key={row.name} className="grid grid-cols-[10rem_1fr_6rem] items-center gap-3 text-sm">
                                <span className="truncate text-gray-700">{row.name}</span>
                                <span className="h-2 rounded-full bg-gray-100">
                                    <span className="block h-2 rounded-full bg-(--polypanel-primary-500)" style={{ width: `${(row.value / largest) * 100}%` }} />
                                </span>
                                <span className="text-end font-medium text-gray-950 tabular-nums">{money.format(row.value)}</span>
                            </li>
                        ))}
                    </ul>
                </section>
                <section className="rounded-xl bg-surface p-6 shadow-sm ring-1 ring-gray-950/5">
                    <h2 className="text-base font-semibold text-gray-950">{t('Customers by country')}</h2>
                    <table className="mt-4 w-full text-sm">
                        <tbody className="divide-y divide-gray-100">
                            {countries.map((row) => (
                                <tr key={row.country}>
                                    <td className="py-2 text-gray-700">{row.country}</td>
                                    <td className="py-2 text-end font-medium text-gray-950 tabular-nums">{row.customers}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </section>
            </div>
        </Layout>
    );
}
