import { Head } from '@inertiajs/react';

import type { Brand as BrandProps, NavigationBadge } from '../types';
import { useT } from './i18n';

/** The favicon, when the panel sets one. */
export function BrandHead({ brand }: { brand?: BrandProps | null }) {
    if (!brand?.favicon) return null;
    return (
        <Head>
            <link head-key="polypanel-favicon" rel="icon" href={brand.favicon} />
        </Head>
    );
}

type Props = {
    name: string;
    brand?: BrandProps | null;
    /** Only the logo, or the brand name's first letter: for a folded sidebar. */
    compact?: boolean;
    /** The size of the letter shown when there's no logo. */
    size?: 'md' | 'lg';
};

/**
 * The panel's logo, with its dark mode version, or its name next to its first letter. Folded
 * (`compact`), a wide logo wouldn't fit: the favicon stands in for it, else the first letter.
 */
export function BrandMark({ name, brand, compact = false, size = 'md' }: Props) {
    if (compact && brand?.logo && brand.favicon) {
        return <img src={brand.favicon} alt={name} className="size-8" />;
    }
    if (brand?.logo && !compact) {
        const style = { height: brand.logoHeight };
        return (
            <>
                <img src={brand.logo} alt={name} style={style} className="block w-auto max-w-full dark:hidden" />
                <img src={brand.darkLogo ?? brand.logo} alt={name} style={style} className="hidden w-auto max-w-full dark:block" />
            </>
        );
    }
    const letter = size === 'lg' ? 'size-12 rounded-xl text-lg' : 'size-8 rounded-lg text-sm';
    return (
        <>
            <span aria-hidden={!compact} className={`grid shrink-0 place-items-center bg-(--polypanel-primary-600) font-bold text-white ${letter}`}>
                {compact ? <span className="sr-only">{name}</span> : null}
                <span aria-hidden>{name.charAt(0)}</span>
            </span>
            {!compact && size === 'md' && <span>{name}</span>}
        </>
    );
}

const badgeColors: Record<string, string> = {
    primary: 'bg-(--polypanel-primary-50) text-(--polypanel-primary-700) ring-(--polypanel-primary-600)/20',
    gray: 'bg-gray-50 text-gray-600 ring-gray-500/20',
    success: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    warning: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    danger: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    info: 'bg-sky-50 text-sky-700 ring-sky-600/20',
};

const dotColors: Record<string, string> = {
    primary: 'bg-(--polypanel-primary-600)',
    gray: 'bg-gray-400',
    success: 'bg-emerald-500',
    warning: 'bg-amber-500',
    danger: 'bg-rose-500',
    info: 'bg-sky-500',
};

/** A navigation item's badge; `dot` shows only a dot, on the icon of a folded sidebar. */
export function NavigationBadgePill({ badge, dot = false }: { badge: NavigationBadge; dot?: boolean }) {
    const t = useT();
    const tooltip = badge.tooltip ? t(badge.tooltip) : undefined;
    if (dot) {
        return <span title={tooltip ? `${tooltip}: ${badge.text}` : badge.text} className={`absolute -end-0.5 -top-0.5 size-2 rounded-full ring-2 ring-(--color-surface) ${dotColors[badge.color] ?? dotColors.primary}`} />;
    }
    return (
        <span title={tooltip} className={`ms-auto rounded-md px-1.5 py-0.5 text-xs font-medium tabular-nums ring-1 ring-inset ${badgeColors[badge.color] ?? badgeColors.primary}`}>
            {badge.text}
        </span>
    );
}
