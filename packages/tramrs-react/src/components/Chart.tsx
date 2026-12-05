import { useEffect, useRef, useState } from 'react';

import type { ChartWidget, Color } from '../types';
import { useT } from './i18n';
import { isColor } from './theme';

// Categorical slots, in fixed order, for pie and doughnut slices. A ninth group folds into "Other".
const categorical = [1, 2, 3, 4, 5, 6, 7, 8].map((slot) => `var(--tram-series-${slot})`);

const series: Record<Color, string> = {
    primary: 'var(--tram-primary-500)',
    success: '#10b981',
    warning: '#f59e0b',
    danger: '#f43f5e',
    info: '#0ea5e9',
    gray: 'var(--color-gray-400)',
};

const number = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });
const compact = new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 });

function periodLabel(key: string, period: ChartWidget['period']): string {
    if (period === 'day') return new Date(`${key}T00:00:00`).toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
    if (period === 'month') return new Date(`${key}-01T00:00:00`).toLocaleDateString(undefined, { month: 'short', year: '2-digit' });
    return key;
}

/** A round number at or above `max`, so the axis reads 0, 25, 50, 75, 100 rather than 0 … 93. */
function niceMax(max: number): number {
    if (max <= 0) return 1;
    const step = 10 ** Math.floor(Math.log10(max));
    for (const factor of [1, 2, 2.5, 5, 10]) if (factor * step >= max) return factor * step;
    return 10 * step;
}

export function Chart({ widget }: { widget: ChartWidget }) {
    const t = useT();
    const labels = widget.labels.map((label) => (widget.period ? periodLabel(label, widget.period) : t(label)));
    const empty = widget.data.every((value) => value === 0);

    return (
        <section className="flex h-full flex-col rounded-xl bg-surface p-6 shadow-sm ring-1 ring-gray-950/5">
            <h2 className="text-base font-semibold text-gray-950">{t(widget.heading)}</h2>
            {widget.description && <p className="mt-1 text-sm text-gray-500">{t(widget.description)}</p>}
            <div className="mt-6 flex-1">
                {empty ? (
                    <p className="grid h-56 place-items-center text-sm text-gray-400">{t('No data yet.')}</p>
                ) : widget.chartType === 'pie' || widget.chartType === 'doughnut' ? (
                    <Pie labels={labels} data={widget.data} hole={widget.chartType === 'doughnut'} other={t('Other')} />
                ) : (
                    <Cartesian labels={labels} data={widget.data} line={widget.chartType === 'line'} color={series[isColor(widget.color) ? widget.color : 'primary']} />
                )}
            </div>
        </section>
    );
}

const height = 240;
const pad = { top: 12, right: 12, bottom: 28, left: 44 };

/** The element's width in pixels, so the SVG is drawn at 1:1 and its text keeps one size. */
function useWidth() {
    const ref = useRef<HTMLDivElement>(null);
    const [width, setWidth] = useState(600);
    useEffect(() => {
        const element = ref.current;
        if (!element) return;
        const observer = new ResizeObserver(([entry]) => setWidth(Math.max(200, Math.round(entry.contentRect.width))));
        observer.observe(element);
        return () => observer.disconnect();
    }, []);
    return [ref, width] as const;
}

function Cartesian({ labels, data, line, color }: { labels: string[]; data: number[]; line: boolean; color: string }) {
    const [hover, setHover] = useState<number | null>(null);
    const [ref, width] = useWidth();
    // Whole-number data (counts) gets whole-number ticks: at least 0, 1, 2, 3, 4.
    const integers = data.every((value) => Number.isInteger(value));
    const max = integers ? Math.max(4, niceMax(Math.max(...data))) : niceMax(Math.max(...data));
    const plotWidth = width - pad.left - pad.right;
    const plotHeight = height - pad.top - pad.bottom;
    const slot = plotWidth / Math.max(data.length, 1);
    const x = (index: number) => pad.left + slot * index + slot / 2;
    const y = (value: number) => pad.top + plotHeight - (value / max) * plotHeight;
    const ticks = [0, 0.25, 0.5, 0.75, 1].map((fraction) => fraction * max);
    // Label every nth category so long trends don't collide.
    const every = Math.ceil(data.length / Math.max(2, Math.floor(plotWidth / 70)));
    const barWidth = Math.min(40, slot * 0.6);

    return (
        <div ref={ref} dir="ltr" className="relative">
            <svg viewBox={`0 0 ${width} ${height}`} width={width} height={height} className="block" role="img" aria-label={labels.map((label, index) => `${label}: ${number.format(data[index])}`).join(', ')} onMouseLeave={() => setHover(null)}>
                {ticks.map((tick) => (
                    <g key={tick}>
                        <line x1={pad.left} x2={width - pad.right} y1={y(tick)} y2={y(tick)} stroke="var(--color-gray-200)" strokeDasharray={tick === 0 ? undefined : '2 3'} />
                        <text x={pad.left - 8} y={y(tick)} dy="0.32em" textAnchor="end" className="fill-gray-500 text-[11px]">
                            {compact.format(tick)}
                        </text>
                    </g>
                ))}
                {labels.map((label, index) =>
                    index % every === 0 ? (
                        <text key={index} x={x(index)} y={height - 8} textAnchor="middle" className="fill-gray-500 text-[11px]">
                            {label}
                        </text>
                    ) : null,
                )}
                {line ? (
                    <>
                        {hover !== null && <line x1={x(hover)} x2={x(hover)} y1={pad.top} y2={pad.top + plotHeight} stroke="var(--color-gray-400)" strokeDasharray="2 3" />}
                        <path d={`M${x(0)},${y(0)} ${data.map((value, index) => `L${x(index)},${y(value)}`).join(' ')} L${x(data.length - 1)},${y(0)} Z`} fill={color} opacity={0.12} />
                        <polyline points={data.map((value, index) => `${x(index)},${y(value)}`).join(' ')} fill="none" stroke={color} strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" />
                        {data.map((value, index) => (
                            <circle key={index} cx={x(index)} cy={y(value)} r={hover === index ? 5 : data.length <= 16 ? 3 : 0} fill={color} stroke="var(--color-surface)" strokeWidth={2} />
                        ))}
                    </>
                ) : (
                    data.map((value, index) => {
                        const top = y(value);
                        const bottom = y(0);
                        const left = x(index) - barWidth / 2;
                        const radius = Math.min(4, (bottom - top) / 2, barWidth / 2);
                        return (
                            <path
                                key={index}
                                d={`M${left},${bottom} V${top + radius} Q${left},${top} ${left + radius},${top} H${left + barWidth - radius} Q${left + barWidth},${top} ${left + barWidth},${top + radius} V${bottom} Z`}
                                fill={color}
                                opacity={hover === null || hover === index ? 1 : 0.55}
                            />
                        );
                    })
                )}
                {data.map((_, index) => (
                    <rect key={index} x={x(index) - slot / 2} y={pad.top} width={slot} height={plotHeight} fill="transparent" onMouseEnter={() => setHover(index)} />
                ))}
            </svg>
            {hover !== null && (
                <Tooltip left={Math.min(Math.max(x(hover), 50), width - 50)} top={y(data[hover])}>
                    <span className="text-gray-500">{labels[hover]}</span>
                    <span className="font-semibold text-gray-950">{number.format(data[hover])}</span>
                </Tooltip>
            )}
        </div>
    );
}

function Tooltip({ left, top, children }: { left: number; top: number; children: React.ReactNode }) {
    return (
        <div className="pointer-events-none absolute z-10 flex -translate-x-1/2 -translate-y-full flex-col rounded-lg bg-surface px-3 py-2 text-xs whitespace-nowrap shadow-lg ring-1 ring-gray-950/10" style={{ left, top: top - 8 }}>
            {children}
        </div>
    );
}

function Pie({ labels, data, hole, other: otherLabel }: { labels: string[]; data: number[]; hole: boolean; other: string }) {
    const [hover, setHover] = useState<number | null>(null);

    // Keep the first seven groups and fold the rest into "Other", so no slice repeats a color.
    let slices = labels.map((label, index) => ({ label, value: data[index] }));
    if (slices.length > categorical.length) {
        const kept = slices.slice(0, categorical.length - 1);
        const other = slices.slice(categorical.length - 1).reduce((total, slice) => total + slice.value, 0);
        slices = [...kept, { label: otherLabel, value: other }];
    }
    const total = slices.reduce((sum, slice) => sum + slice.value, 0);
    const radius = 90;
    const inner = hole ? 54 : 0;

    let angle = -Math.PI / 2;
    const arcs = slices.map((slice, index) => {
        const sweep = total ? (slice.value / total) * Math.PI * 2 : 0;
        const start = angle;
        angle += sweep;
        return { ...slice, index, start, end: angle, sweep };
    });

    const point = (r: number, a: number) => `${100 + r * Math.cos(a)},${100 + r * Math.sin(a)}`;
    const path = (start: number, end: number, sweep: number): string => {
        if (sweep >= Math.PI * 2 - 1e-6) {
            // A full circle can't be one arc; draw two halves.
            const middle = start + Math.PI;
            return `${path(start, middle, Math.PI)} ${path(middle, end, Math.PI)}`;
        }
        const large = sweep > Math.PI ? 1 : 0;
        const outer = `M${point(radius, start)} A${radius},${radius} 0 ${large} 1 ${point(radius, end)}`;
        return inner ? `${outer} L${point(inner, end)} A${inner},${inner} 0 ${large} 0 ${point(inner, start)} Z` : `${outer} L100,100 Z`;
    };

    return (
        <div className="flex flex-col items-center gap-6 sm:flex-row">
            <svg viewBox="0 0 200 200" className="size-48 shrink-0" role="img" aria-label={arcs.map((arc) => `${arc.label}: ${number.format(arc.value)}`).join(', ')} onMouseLeave={() => setHover(null)}>
                {arcs
                    .filter((arc) => arc.sweep > 0)
                    .map((arc) => (
                        <path
                            key={arc.index}
                            d={path(arc.start, arc.end, arc.sweep)}
                            fill={categorical[arc.index]}
                            stroke="var(--color-surface)"
                            strokeWidth={2}
                            strokeLinejoin="round"
                            opacity={hover === null || hover === arc.index ? 1 : 0.45}
                            onMouseEnter={() => setHover(arc.index)}
                        >
                            <title>{`${arc.label}: ${number.format(arc.value)}`}</title>
                        </path>
                    ))}
                {hole && (
                    <text x={100} y={100} textAnchor="middle" dy="0.32em" className="fill-gray-950 text-[22px] font-semibold">
                        {compact.format(hover === null ? total : arcs[hover].value)}
                    </text>
                )}
            </svg>
            <ul className="grid w-full gap-2 text-sm">
                {arcs.map((arc) => (
                    <li key={arc.index} className={`flex items-center gap-2 rounded-md px-2 py-1 ${hover === arc.index ? 'bg-gray-50' : ''}`} onMouseEnter={() => setHover(arc.index)} onMouseLeave={() => setHover(null)}>
                        <span className="size-2.5 shrink-0 rounded-full" style={{ background: categorical[arc.index] }} />
                        <span className="flex-1 truncate text-gray-600">{arc.label}</span>
                        <span className="font-medium text-gray-950 tabular-nums">{number.format(arc.value)}</span>
                        <span className="w-12 text-end text-gray-400 tabular-nums">{total ? Math.round((arc.value / total) * 100) : 0}%</span>
                    </li>
                ))}
            </ul>
        </div>
    );
}
