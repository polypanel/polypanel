import { usePage } from '@inertiajs/react';
import { DEFAULT_LANGUAGE, isRtlLocale, localeDirection, translate, type Language, type Translate } from '@polypanel/core';
import { Fragment, useEffect } from 'react';

export { isRtlLocale, localeDirection, translate, type Translate };

/** The panel's language, as the current page's `panel.language` prop gives it. */
export function useLanguage(): Language {
    const page = usePage<{ panel?: { language?: Language } }>();
    return page.props.panel?.language ?? DEFAULT_LANGUAGE;
}

/**
 * The translator for the panel's language: `t('Delete selected (:count)', { count: 3 })`.
 * Text without a translation is shown as written, so labels from the backend can go through it too.
 */
export function useT(): Translate {
    const { translations } = useLanguage();
    return (text, params) => translate(translations, text, params);
}

/** Keep <html lang dir> in step with the panel's language, for right-to-left layouts. */
export function useDocumentLanguage() {
    const { locale, direction } = useLanguage();
    useEffect(() => {
        document.documentElement.lang = locale;
        document.documentElement.dir = direction;
    }, [locale, direction]);
}

/** A translated sentence with `:name` shown in bold, as in "Delete <strong>Keyboard</strong>?". */
export function Emphasis({ text, name }: { text: string; name: string }) {
    const parts = text.split(':name');
    return (
        <>
            {parts.map((part, index) => (
                <Fragment key={index}>
                    {index > 0 && <strong>{name}</strong>}
                    {part}
                </Fragment>
            ))}
        </>
    );
}
