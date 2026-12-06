import type { Field } from '../types';
import { useT } from './i18n';
import { Icon } from './Icon';
import { RichText } from './richEditor';

/** Components that only show something and hold no value. */
export const decorations = ['callout', 'text_block', 'html', 'image', 'empty_state'];

/** Callout colors: the box, its icon, and its heading. */
const callouts: Record<string, { box: string; icon: string; heading: string; defaultIcon: string }> = {
    info: { box: 'bg-sky-50 ring-sky-600/20', icon: 'text-sky-600', heading: 'text-sky-900', defaultIcon: 'information-circle' },
    success: { box: 'bg-emerald-50 ring-emerald-600/20', icon: 'text-emerald-600', heading: 'text-emerald-900', defaultIcon: 'check-circle' },
    warning: { box: 'bg-amber-50 ring-amber-600/20', icon: 'text-amber-600', heading: 'text-amber-900', defaultIcon: 'exclamation-triangle' },
    danger: { box: 'bg-rose-50 ring-rose-600/20', icon: 'text-rose-600', heading: 'text-rose-900', defaultIcon: 'x-circle' },
    gray: { box: 'bg-gray-50 ring-gray-600/20', icon: 'text-gray-500', heading: 'text-gray-900', defaultIcon: 'information-circle' },
    primary: { box: 'bg-(--polypanel-primary-50) ring-(--polypanel-primary-600)/20', icon: 'text-(--polypanel-primary-600)', heading: 'text-gray-950', defaultIcon: 'information-circle' },
};

const textColors: Record<string, string> = {
    info: 'text-sky-700',
    success: 'text-emerald-700',
    warning: 'text-amber-700',
    danger: 'text-rose-700',
    gray: 'text-gray-500',
    primary: 'text-(--polypanel-primary-600)',
};

/** A callout, text, HTML, an image, or an empty state, in a form or an infolist. */
export function Decoration({ field }: { field: Field }) {
    const t = useT();
    const props = field.props ?? {};
    const color = typeof props.color === 'string' ? props.color : undefined;
    switch (field.kind) {
        case 'callout': {
            const style = callouts[color ?? 'info'] ?? callouts.info;
            return (
                <div role="note" className={`flex gap-3 rounded-xl p-4 ring-1 ring-inset ${style.box}`}>
                    <Icon name={field.icon ?? style.defaultIcon} className={`size-5 shrink-0 ${style.icon}`} />
                    <div className="text-sm">
                        <p className={`font-semibold ${style.heading}`}>{t(field.label ?? '')}</p>
                        {field.description && <p className="mt-1 text-gray-700">{t(field.description)}</p>}
                    </div>
                </div>
            );
        }
        case 'text_block':
            return <p className={`text-sm ${color ? (textColors[color] ?? 'text-gray-700') : 'text-gray-700'}`}>{t(field.content ?? '')}</p>;
        case 'html':
            // Cleaned on the server before it gets here.
            return <RichText html={field.content ?? ''} />;
        case 'image':
            return <img src={String(props.src ?? '')} alt={t(String(props.alt ?? ''))} style={{ height: Number(props.height ?? 160) }} className="max-w-full rounded-lg object-cover" loading="lazy" />;
        case 'empty_state':
            return (
                <div className="rounded-xl border border-dashed border-gray-300 px-6 py-10 text-center">
                    <Icon name={field.icon ?? 'x-mark'} className="mx-auto size-10 rounded-full bg-gray-100 p-2 text-gray-500" />
                    <p className="mt-3 text-sm font-semibold text-gray-950">{t(field.label ?? '')}</p>
                    {field.description && <p className="mt-1 text-sm text-gray-500">{t(field.description)}</p>}
                </div>
            );
        default:
            return null;
    }
}
