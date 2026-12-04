import { Layout } from '../components/Layout';
import { Icon } from '../components/Icon';
import { iconClasses, isColor } from '../components/theme';
import type { PanelProps, Stat } from '../types';

export default function Dashboard({ panel, stats }: { panel: PanelProps; stats: Stat[] }) {
    return (
        <Layout panel={panel} title="Dashboard">
            {stats.length === 0 ? (
                <p className="rounded-xl bg-white p-6 text-sm text-gray-500 shadow-sm ring-1 ring-gray-950/5">
                    Welcome to {panel.brandName}. Add stat widgets to your panel with <code>.widgets([...])</code>.
                </p>
            ) : (
                <div className="grid gap-6 sm:grid-cols-2 xl:grid-cols-4">
                    {stats.map((stat) => (
                        <div key={stat.label} className="rounded-xl bg-white p-6 shadow-sm ring-1 ring-gray-950/5">
                            <div className="flex items-center gap-3">
                                {stat.icon && (
                                    <span className={`grid size-10 place-items-center rounded-lg ${iconClasses[isColor(stat.color) ? stat.color : 'primary']}`}>
                                        <Icon name={stat.icon} className="size-5" />
                                    </span>
                                )}
                                <p className="text-sm font-medium text-gray-500">{stat.label}</p>
                            </div>
                            <p className="mt-4 text-3xl font-semibold tracking-tight text-gray-950">
                                {stat.prefix}
                                {new Intl.NumberFormat().format(stat.value)}
                            </p>
                            {stat.description && <p className="mt-1 text-sm text-gray-500">{stat.description}</p>}
                        </div>
                    ))}
                </div>
            )}
        </Layout>
    );
}
