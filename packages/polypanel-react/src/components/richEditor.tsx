import { useEffect, useRef, useState } from 'react';

import { useT } from './i18n';

/** The tags PolyPanel keeps in rich text, and on links only `href`; the server keeps the same. */
const allowedTags = new Set(['P', 'BR', 'STRONG', 'B', 'EM', 'I', 'U', 'S', 'STRIKE', 'DEL', 'A', 'H2', 'H3', 'UL', 'OL', 'LI', 'BLOCKQUOTE', 'PRE', 'CODE']);
/** Elements whose content is dropped along with them. */
const droppedTags = new Set(['SCRIPT', 'STYLE', 'IFRAME', 'OBJECT', 'EMBED', 'TEMPLATE', 'NOSCRIPT', 'TEXTAREA', 'SELECT']);

function safeHref(href: string): string | null {
    try {
        const url = new URL(href, 'https://example.invalid');
        return ['http:', 'https:', 'mailto:'].includes(url.protocol) ? href : null;
    } catch {
        return null;
    }
}

/**
 * Rich text with only formatting left, for showing it or loading it into the editor. Parsing with
 * `DOMParser` never runs scripts or loads images; anything not allowed is unwrapped or dropped.
 */
export function sanitizeHtml(html: string): string {
    if (typeof DOMParser === 'undefined') return '';
    const document = new DOMParser().parseFromString(`<body>${html}</body>`, 'text/html');

    function clean(node: Node) {
        for (const child of Array.from(node.childNodes)) {
            if (child.nodeType === Node.TEXT_NODE) continue;
            if (child.nodeType !== Node.ELEMENT_NODE) {
                child.remove();
                continue;
            }
            const element = child as Element;
            if (droppedTags.has(element.tagName)) {
                element.remove();
                continue;
            }
            clean(element);
            if (!allowedTags.has(element.tagName)) {
                element.replaceWith(...Array.from(element.childNodes));
                continue;
            }
            const href = element.tagName === 'A' ? safeHref(element.getAttribute('href') ?? '') : null;
            for (const attribute of Array.from(element.attributes)) element.removeAttribute(attribute.name);
            if (element.tagName === 'A') {
                if (href) element.setAttribute('href', href);
                element.setAttribute('rel', 'noopener noreferrer nofollow');
                element.setAttribute('target', '_blank');
            }
        }
    }

    clean(document.body);
    return document.body.innerHTML;
}

/** Formatted rich text, as a view page or a table shows it. */
export function RichText({ html }: { html: string }) {
    return <div className="polypanel-prose" dangerouslySetInnerHTML={{ __html: sanitizeHtml(html) }} />;
}

type Button = { name: string; label: string; text: string; run: () => void; active?: () => boolean };

const allButtons = ['bold', 'italic', 'underline', 'strike', 'link', 'h2', 'h3', 'blockquote', 'bulletList', 'orderedList', 'codeBlock', 'undo', 'redo'];

type Props = {
    id: string;
    value: string;
    disabled?: boolean;
    invalid: string;
    placeholder?: string;
    buttons?: string[];
    describedBy?: string;
    labelledBy?: string;
    onChange: (value: string | null) => void;
};

/** A toolbar over an editable area that writes HTML: headings, bold and italic text, links, lists, quotes, and code. */
export function RichEditor({ id, value, disabled, invalid, placeholder, buttons = allButtons, describedBy, labelledBy, onChange }: Props) {
    const t = useT();
    const editor = useRef<HTMLDivElement>(null);
    // The HTML this editor last sent, so a re-render with it doesn't reset the caret.
    const emitted = useRef<string | null>(null);
    const [, refresh] = useState(0);

    useEffect(() => {
        const element = editor.current;
        if (!element || value === emitted.current) return;
        element.innerHTML = sanitizeHtml(value);
        emitted.current = value;
    }, [value]);

    useEffect(() => {
        // Keep the buttons' pressed state in step with the selection.
        const update = () => {
            if (editor.current?.contains(document.getSelection()?.anchorNode ?? null)) refresh((count) => count + 1);
        };
        document.addEventListener('selectionchange', update);
        return () => document.removeEventListener('selectionchange', update);
    }, []);

    function emit() {
        const element = editor.current;
        if (!element) return;
        const html = element.innerHTML;
        const empty = (element.textContent ?? '').trim() === '' && !element.querySelector('li');
        emitted.current = empty ? '' : html;
        onChange(empty ? null : html);
    }

    function exec(command: string, argument?: string) {
        editor.current?.focus();
        document.execCommand('defaultParagraphSeparator', false, 'p');
        document.execCommand(command, false, argument);
        emit();
        refresh((count) => count + 1);
    }

    const block = () => (typeof document === 'undefined' ? '' : String(document.queryCommandValue('formatBlock')).toLowerCase());
    const state = (command: string) => () => typeof document !== 'undefined' && document.queryCommandState(command);
    const toggleBlock = (tag: string) => () => exec('formatBlock', block() === tag ? 'p' : tag);

    const definitions: Record<string, Button> = {
        bold: { name: 'bold', label: t('Bold'), text: 'B', run: () => exec('bold'), active: state('bold') },
        italic: { name: 'italic', label: t('Italic'), text: 'I', run: () => exec('italic'), active: state('italic') },
        underline: { name: 'underline', label: t('Underline'), text: 'U', run: () => exec('underline'), active: state('underline') },
        strike: { name: 'strike', label: t('Strikethrough'), text: 'S', run: () => exec('strikeThrough'), active: state('strikeThrough') },
        link: {
            name: 'link',
            label: t('Link'),
            text: '🔗',
            run: () => {
                const url = window.prompt(t('Link address'), 'https://');
                if (url === null) return;
                if (url.trim() === '' || url.trim() === 'https://') exec('unlink');
                else if (safeHref(url.trim())) exec('createLink', url.trim());
            },
        },
        h2: { name: 'h2', label: t('Heading'), text: 'H2', run: toggleBlock('h2'), active: () => block() === 'h2' },
        h3: { name: 'h3', label: t('Subheading'), text: 'H3', run: toggleBlock('h3'), active: () => block() === 'h3' },
        blockquote: { name: 'blockquote', label: t('Quote'), text: '❝', run: toggleBlock('blockquote'), active: () => block() === 'blockquote' },
        bulletList: { name: 'bulletList', label: t('Bulleted list'), text: '•', run: () => exec('insertUnorderedList'), active: state('insertUnorderedList') },
        orderedList: { name: 'orderedList', label: t('Numbered list'), text: '1.', run: () => exec('insertOrderedList'), active: state('insertOrderedList') },
        codeBlock: { name: 'codeBlock', label: t('Code block'), text: '</>', run: toggleBlock('pre'), active: () => block() === 'pre' },
        undo: { name: 'undo', label: t('Undo'), text: '↶', run: () => exec('undo') },
        redo: { name: 'redo', label: t('Redo'), text: '↷', run: () => exec('redo') },
    };

    return (
        <div className={`overflow-hidden rounded-lg bg-surface shadow-sm ring-1 ring-gray-300 ring-inset focus-within:ring-2 focus-within:ring-(--polypanel-primary-600) ${invalid}`}>
            {!disabled && (
                <div role="toolbar" aria-label={t('Formatting')} className="flex flex-wrap gap-0.5 border-b border-gray-200 bg-gray-50 p-1">
                    {buttons
                        .map((name) => definitions[name])
                        .filter(Boolean)
                        .map((button) => {
                            const pressed = button.active?.() ?? false;
                            return (
                                <button
                                    key={button.name}
                                    type="button"
                                    title={button.label}
                                    aria-label={button.label}
                                    aria-pressed={button.active ? pressed : undefined}
                                    // Keep the selection in the editor while clicking.
                                    onMouseDown={(event) => event.preventDefault()}
                                    onClick={button.run}
                                    className={`min-w-8 rounded px-2 py-1 text-sm font-semibold ${pressed ? 'bg-gray-200 text-gray-950' : 'text-gray-600 hover:bg-gray-100 hover:text-gray-950'} ${button.name === 'italic' ? 'italic' : ''} ${button.name === 'underline' ? 'underline' : ''} ${button.name === 'strike' ? 'line-through' : ''}`}
                                >
                                    {button.text}
                                </button>
                            );
                        })}
                </div>
            )}
            <div
                id={id}
                ref={editor}
                role="textbox"
                aria-multiline="true"
                aria-describedby={describedBy}
                aria-labelledby={labelledBy}
                aria-disabled={disabled}
                contentEditable={!disabled}
                suppressContentEditableWarning
                data-placeholder={placeholder ?? ''}
                onInput={emit}
                onBlur={emit}
                className="polypanel-prose polypanel-rich-editor min-h-40 px-3 py-2 text-sm text-gray-950 outline-none"
            />
        </div>
    );
}
