import { router, useForm } from '@inertiajs/react';
import { type FormEvent, type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import type { ActionGroupSchema, ActionSchema, Color, ModalWidth, RecordData } from '../types';
import { Button } from './Button';
import { emptyValue, FieldInput } from './fields';
import { useLanguage, useT } from './i18n';
import { Icon } from './Icon';
import { ariaKeys, formatBinding, useKeys } from './keys';
import { FormContext } from './endpoint';
import { LiveContext, useLive } from './live';
import { useModal } from './Modal';
import { shows } from './conditions';
import { Components, isLayout } from './Schema';
import { useWizard, WizardContext } from './wizard';
import { isColor } from './theme';

const solid: Record<Color, string> = {
    primary: 'bg-(--polypanel-primary-600) text-white hover:bg-(--polypanel-primary-500)',
    success: 'bg-emerald-600 text-white hover:bg-emerald-500',
    warning: 'bg-amber-500 text-white hover:bg-amber-400',
    danger: 'bg-rose-600 text-white hover:bg-rose-500',
    info: 'bg-sky-600 text-white hover:bg-sky-500',
    gray: 'bg-surface text-gray-900 ring-1 ring-gray-300 ring-inset hover:bg-gray-50',
};

const link: Record<Color, string> = {
    primary: 'text-(--polypanel-primary-600) hover:text-(--polypanel-primary-700)',
    success: 'text-emerald-600 hover:text-emerald-700',
    warning: 'text-amber-600 hover:text-amber-700',
    danger: 'text-rose-600 hover:text-rose-700',
    info: 'text-sky-600 hover:text-sky-700',
    gray: 'text-gray-500 hover:text-gray-700',
};

const ring: Record<Color, string> = {
    primary: 'bg-(--polypanel-primary-50) text-(--polypanel-primary-600)',
    success: 'bg-emerald-100 text-emerald-600',
    warning: 'bg-amber-100 text-amber-600',
    danger: 'bg-rose-100 text-rose-600',
    info: 'bg-sky-100 text-sky-600',
    gray: 'bg-gray-100 text-gray-600',
};

type Props = {
    action: ActionSchema;
    /** The list page's resource URL; the action posts to `{url}/actions/{scope}/{name}`. */
    url: string;
    scope: 'record' | 'bulk' | 'header';
    /** `_record` or `_ids`, sent along with the form values. */
    payload?: Record<string, unknown>;
    /** How the action shows unless it has a style of its own. */
    style?: 'button' | 'link' | 'icon';
    onDone?: () => void;
    /** Run the action with its keyboard shortcuts: for header actions and the view page's actions. */
    bindKeys?: boolean;
    /** The record a record action runs on, whose values a replicate action's form starts with. */
    record?: RecordData;
};

function endpointFor(url: string, scope: Props['scope'], action: ActionSchema): string {
    return `${url}/actions/${scope}/${action.name}`;
}

function needsModal(action: ActionSchema): boolean {
    return !action.select && (action.requiresConfirmation || action.form !== null);
}

const widths: Record<ModalWidth, string> = {
    sm: 'max-w-sm',
    md: 'max-w-md',
    lg: 'max-w-lg',
    xl: 'max-w-xl',
    '2xl': 'max-w-2xl',
    '3xl': 'max-w-3xl',
    '4xl': 'max-w-4xl',
    '5xl': 'max-w-5xl',
    '6xl': 'max-w-6xl',
    '7xl': 'max-w-7xl',
    screen: 'max-w-full',
};

function colorOf(action: ActionSchema): Color {
    return isColor(action.color) ? action.color : 'primary';
}

/** A tooltip and `aria-keyshortcuts` for an action's shortcuts. */
function shortcutProps(bindings: string[] | undefined, t: ReturnType<typeof useT>) {
    if (!bindings?.length) return {};
    return { title: t('Keyboard shortcut: :keys', { keys: bindings.map(formatBinding).join(', ') }), 'aria-keyshortcuts': ariaKeys(bindings) };
}

/** A custom action's button, which runs it straight away or after a confirmation or form modal. */
export function ActionButton({ action, url, scope, payload = {}, style, onDone, bindKeys = false, record }: Props) {
    const t = useT();
    const [open, setOpen] = useState(false);
    const [processing, setProcessing] = useState(false);
    const color = colorOf(action);
    const endpoint = endpointFor(url, scope, action);
    useKeys(bindKeys ? action.keyBindings : undefined, () => !open && !processing && run());
    const shortcut = bindKeys ? shortcutProps(action.keyBindings, t) : {};
    const look = action.style ?? style ?? 'button';

    function post(data: Record<string, unknown>) {
        setProcessing(true);
        router.post(endpoint, { ...payload, ...data } as never, {
            preserveScroll: true,
            onSuccess: () => onDone?.(),
            onFinish: () => setProcessing(false),
        });
    }

    function run() {
        if (needsModal(action)) {
            setOpen(true);
            return;
        }
        post({});
    }

    if (action.select) {
        const options = action.form?.fields[0]?.options ?? [];
        return (
            <select
                aria-label={t(action.label)}
                disabled={processing}
                value=""
                onChange={(event) => event.target.value && post({ value: event.target.value })}
                className="rounded-lg border-0 bg-surface py-2 ps-3 pe-8 text-sm font-semibold text-gray-900 shadow-sm ring-1 ring-gray-300 ring-inset focus:ring-2 focus:ring-(--polypanel-primary-600)"
            >
                <option value="">{t(action.label)}</option>
                {options.map((option) => (
                    <option key={String(option.value)} value={String(option.value)}>
                        {t(option.label)}
                    </option>
                ))}
            </select>
        );
    }

    const icon = action.icon && <Icon name={action.icon} className={look === 'link' ? 'size-4' : look === 'icon' ? 'size-5' : '-ms-0.5 size-4'} />;

    return (
        <>
            {look === 'link' ? (
                <button type="button" disabled={processing} onClick={run} {...shortcut} className={`inline-flex items-center gap-1 font-medium disabled:opacity-60 ${link[color]}`}>
                    {icon}
                    {t(action.label)}
                </button>
            ) : look === 'icon' ? (
                <button type="button" disabled={processing} onClick={run} title={t(action.label)} {...shortcut} className={`rounded-lg p-1 hover:bg-gray-100 disabled:opacity-60 ${link[color]}`}>
                    {/* Without an icon, the label is all there is to show. */}
                    {icon ?? <span className="text-sm font-medium">{t(action.label)}</span>}
                    {icon && <span className="sr-only">{t(action.label)}</span>}
                </button>
            ) : (
                <button
                    type="button"
                    disabled={processing}
                    onClick={run}
                    {...shortcut}
                    className={`inline-flex items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-sm font-semibold shadow-sm disabled:opacity-60 ${solid[color]}`}
                >
                    {icon}
                    {t(action.label)}
                </button>
            )}
            {open &&
                createPortal(
                    <ActionModal
                        action={action}
                        color={color}
                        endpoint={endpoint}
                        payload={payload}
                        record={record}
                        onClose={() => setOpen(false)}
                        onDone={() => {
                            setOpen(false);
                            onDone?.();
                        }}
                    />,
                    document.body,
                )}
        </>
    );
}

type MenuProps = {
    actions: ActionSchema[];
    url: string;
    scope: Props['scope'];
    payload: Record<string, unknown>;
    record?: RecordData;
    /** After an action ran, with the action. */
    onDone?: (action: ActionSchema) => void;
    /** The menu button; without one, a row's "more actions" button. */
    group?: ActionGroupSchema | null;
    /** Show the button with its label, as in a header or a bulk bar. */
    labelled?: boolean;
};

/** Actions behind a menu button: an action group, or a row's "more" menu. */
export function ActionMenu({ actions, url, scope, payload, record, onDone, group, labelled = false }: MenuProps) {
    const t = useT();
    const { direction } = useLanguage();
    const [menu, setMenu] = useState<{ top: number; start: number } | null>(null);
    const [active, setActive] = useState<ActionSchema | null>(null);
    const button = useRef<HTMLButtonElement>(null);
    const items = useRef<HTMLDivElement>(null);
    const label = t(group?.label ?? 'More actions');
    const color: Color = group && isColor(group.color) ? group.color : 'gray';
    const showLabel = labelled || group?.button;

    useEffect(() => {
        if (!menu) return;
        items.current?.querySelector<HTMLButtonElement>('[role=menuitem]')?.focus();
        const close = () => setMenu(null);
        window.addEventListener('scroll', close);
        window.addEventListener('resize', close);
        return () => {
            window.removeEventListener('scroll', close);
            window.removeEventListener('resize', close);
        };
    }, [menu]);

    function open() {
        const rect = button.current?.getBoundingClientRect();
        // The menu lines up with the button's end edge: the right in English, the left in Arabic.
        if (rect) setMenu({ top: rect.bottom + 4, start: direction === 'rtl' ? rect.left : window.innerWidth - rect.right });
    }

    function close() {
        setMenu(null);
        button.current?.focus();
    }

    function choose(action: ActionSchema) {
        setMenu(null);
        // A select action in a menu asks for its option in a modal.
        if (needsModal(action) || action.select) setActive(action);
        else router.post(endpointFor(url, scope, action), payload as never, { preserveScroll: true, onSuccess: () => onDone?.(action) });
    }

    function keys(event: KeyboardEvent<HTMLDivElement>) {
        const buttons = [...(items.current?.querySelectorAll<HTMLButtonElement>('[role=menuitem]') ?? [])];
        const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
        if (event.key === 'Escape') close();
        else if (event.key === 'ArrowDown') buttons[(index + 1) % buttons.length]?.focus();
        else if (event.key === 'ArrowUp') buttons[(index - 1 + buttons.length) % buttons.length]?.focus();
        else if (event.key === 'Home') buttons[0]?.focus();
        else if (event.key === 'End') buttons[buttons.length - 1]?.focus();
        else if (event.key === 'Tab') setMenu(null);
        else return;
        event.preventDefault();
    }

    if (actions.length === 0) return null;

    return (
        <>
            {showLabel ? (
                <button
                    ref={button}
                    type="button"
                    onClick={() => (menu ? setMenu(null) : open())}
                    aria-haspopup="menu"
                    aria-expanded={menu !== null}
                    className={`inline-flex items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-sm font-semibold shadow-sm ${solid[color]}`}
                >
                    <Icon name={group?.icon ?? 'ellipsis-vertical'} className="-ms-0.5 size-4" />
                    {label}
                    <Icon name="chevron-down" className="-me-1 size-4 opacity-70" />
                </button>
            ) : (
                <button
                    ref={button}
                    type="button"
                    title={group ? label : undefined}
                    onClick={() => (menu ? setMenu(null) : open())}
                    aria-haspopup="menu"
                    aria-expanded={menu !== null}
                    className={`rounded-lg p-1 hover:bg-gray-100 ${group ? link[color] : 'text-gray-400 hover:text-gray-600'}`}
                >
                    <span className="sr-only">{label}</span>
                    <Icon name={group?.icon ?? 'ellipsis-vertical'} className="size-5" />
                </button>
            )}
            {menu &&
                createPortal(
                    <>
                        <div className="fixed inset-0 z-40" onClick={() => setMenu(null)} />
                        <div
                            ref={items}
                            role="menu"
                            aria-label={label}
                            dir={direction}
                            onKeyDown={keys}
                            className="fixed z-50 min-w-44 rounded-lg bg-surface p-1 text-start shadow-lg ring-1 ring-gray-950/10"
                            style={{ top: menu.top, [direction === 'rtl' ? 'left' : 'right']: menu.start }}
                        >
                            {actions.map((action) => (
                                <button
                                    key={action.name}
                                    type="button"
                                    role="menuitem"
                                    onClick={() => choose(action)}
                                    className={`flex w-full items-center gap-2 rounded-md px-3 py-2 text-sm font-medium hover:bg-gray-50 focus:bg-gray-50 focus:outline-none ${link[colorOf(action)]}`}
                                >
                                    {action.icon && <Icon name={action.icon} className="size-4" />}
                                    {t(action.label)}
                                </button>
                            ))}
                        </div>
                    </>,
                    document.body,
                )}
            {active &&
                createPortal(
                    <ActionModal
                        action={active}
                        color={colorOf(active)}
                        endpoint={endpointFor(url, scope, active)}
                        payload={payload}
                        record={record}
                        onClose={() => setActive(null)}
                        onDone={() => {
                            setActive(null);
                            onDone?.(active);
                        }}
                    />,
                    document.body,
                )}
        </>
    );
}

/** Record actions behind a row's "more" menu, kept for code that used it by this name. */
export function ActionGroup({ actions, url, payload, record }: { actions: ActionSchema[]; url: string; payload: Record<string, unknown>; record?: RecordData }) {
    return <ActionMenu actions={actions} url={url} scope="record" payload={payload} record={record} />;
}

type ListProps = Omit<Props, 'action' | 'style' | 'onDone'> & {
    actions: ActionSchema[];
    /** After an action ran, with the action. */
    onDone?: (action: ActionSchema) => void;
    /** Where ungrouped actions without a style go: shown as buttons, or a row's "more" menu. */
    ungrouped?: 'buttons' | 'menu';
};

/**
 * A list of actions as they're laid out: each group behind its menu button, and the rest as buttons
 * or, in a table row, behind the row's "more" menu unless they have a style of their own.
 */
export function ActionList({ actions, url, scope, payload = {}, onDone, bindKeys, record, ungrouped = 'buttons' }: ListProps) {
    const loose = actions.filter((action) => !action.group);
    const inline = ungrouped === 'menu' ? loose.filter((action) => action.style) : loose;
    const menu = ungrouped === 'menu' ? loose.filter((action) => !action.style) : [];
    const groups = new Map<number, { group: ActionGroupSchema; actions: ActionSchema[] }>();
    for (const action of actions) {
        if (!action.group) continue;
        const entry = groups.get(action.group.id) ?? { group: action.group, actions: [] };
        entry.actions.push(action);
        groups.set(action.group.id, entry);
    }
    const row = ungrouped === 'menu';
    return (
        <>
            {inline.map((action) => (
                <ActionButton
                    key={action.name}
                    action={action}
                    url={url}
                    scope={scope}
                    payload={payload}
                    onDone={() => onDone?.(action)}
                    bindKeys={bindKeys}
                    record={record}
                    style={row ? 'link' : 'button'}
                />
            ))}
            {[...groups.values()].map(({ group, actions }) => (
                <ActionMenu key={group.id} actions={actions} url={url} scope={scope} payload={payload} record={record} onDone={onDone} group={group} labelled={!row} />
            ))}
            {menu.length > 0 && <ActionMenu actions={menu} url={url} scope={scope} payload={payload} record={record} onDone={onDone} />}
        </>
    );
}

type ModalProps = {
    action: ActionSchema;
    color: Color;
    endpoint: string;
    payload: Record<string, unknown>;
    record?: RecordData;
    onClose: () => void;
    onDone: () => void;
};

type FormValue = string | number | boolean | null | string[] | number[] | Record<string, string>[] | Record<string, string>;

function ActionModal({ action, color, endpoint, payload, record, onClose, onDone }: ModalProps) {
    const t = useT();
    useModal(onClose);
    const fields = action.form?.fields ?? [];
    const initial: Record<string, FormValue> = {};
    const collect = (list: typeof fields) => {
        for (const field of list) {
            if (isLayout(field)) collect(field.schema ?? []);
            // A copy's form starts with the original's values, to change what must differ.
            else if (action.replicate && record && record[field.name] !== undefined && record[field.name] !== null) initial[field.name] = record[field.name] as FormValue;
            else initial[field.name] = emptyValue(field) as FormValue;
        }
    };
    collect(fields);
    const form = useForm<Record<string, FormValue>>(initial);
    const latest = useRef(form.data);
    latest.current = form.data;
    const errors = form.errors as Record<string, string | undefined>;
    const live = useLive({
        url: `${endpoint}/form-state`,
        data: () => latest.current,
        apply: (changes) => {
            latest.current = { ...latest.current, ...(changes as Record<string, FormValue>) };
            form.setData(latest.current);
        },
        extra: payload,
    });
    const wizard = useWizard({
        fields,
        url: endpoint,
        method: 'post',
        data: () => ({ ...latest.current, ...payload }),
        setErrors: (next) => {
            form.clearErrors();
            form.setError(next);
        },
        clearErrors: () => form.clearErrors(),
    });

    function submit(event: FormEvent) {
        if (wizard.advance(event)) return;
        event.preventDefault();
        form.transform((data) => ({ ...data, ...payload }));
        form.post(endpoint, { preserveScroll: true, onSuccess: onDone });
    }

    const width = widths[action.modalWidth ?? (action.slideOver ? 'md' : 'lg')];

    return (
        <div
            className={`fixed inset-0 z-50 flex ${action.slideOver ? 'justify-end' : 'items-center justify-center p-4'}`}
            role="dialog"
            aria-modal="true"
            aria-labelledby="polypanel-action-heading"
        >
            <div className="absolute inset-0 bg-black/50" onClick={onClose} />
            <form
                onSubmit={submit}
                className={
                    action.slideOver
                        ? `relative flex h-full w-full ${width} flex-col overflow-y-auto bg-surface p-6 shadow-xl`
                        : `relative w-full ${width} rounded-2xl bg-surface p-6 shadow-xl`
                }
            >
                <div className={fields.length ? '' : 'text-center'}>
                    {!fields.length && (
                        <div className={`mx-auto grid size-12 place-items-center rounded-full ${ring[color]}`}>
                            <Icon name={action.icon ?? 'exclamation-triangle'} className="size-6" />
                        </div>
                    )}
                    <h3 id="polypanel-action-heading" className={`text-base font-semibold text-gray-950 ${fields.length ? '' : 'mt-4'}`}>
                        {t(action.modalHeading)}
                    </h3>
                    <p className="mt-2 text-sm text-gray-500">{action.modalDescription ? t(action.modalDescription) : fields.length ? '' : t('Are you sure you would like to do this?')}</p>
                </div>
                {fields.length > 0 && (
                    <div className="mt-5">
                        {/* Uploads go to the action's own route; it has no options route for selects. */}
                        <FormContext.Provider value={{ url: endpoint, record: payload._record, options: false }}>
                            <LiveContext.Provider value={live}>
                                <WizardContext.Provider value={wizard.control}>
                                    <Components
                                        fields={fields}
                                        columns={action.form?.columns ?? 1}
                                        errors={errors}
                                        visible={(field) => shows(field, form.data)}
                                        render={(field) => (
                                            <FieldInput
                                                field={field}
                                                idPrefix="action"
                                                value={form.data[field.name]}
                                                error={errors[field.name]}
                                                errors={errors}
                                                onChange={(value) => {
                                                    latest.current = { ...latest.current, [field.name]: value as FormValue };
                                                    form.setData(latest.current);
                                                }}
                                            />
                                        )}
                                    />
                                </WizardContext.Provider>
                            </LiveContext.Provider>
                        </FormContext.Provider>
                    </div>
                )}
                <div className={`grid grid-cols-2 gap-3 ${action.slideOver ? 'mt-auto pt-6' : 'mt-6'}`}>
                    <Button variant="secondary" onClick={onClose}>
                        {t('Cancel')}
                    </Button>
                    {wizard.showSubmit && (
                        <button
                            type="submit"
                            disabled={form.processing}
                            className={`inline-flex items-center justify-center rounded-lg px-3 py-2 text-sm font-semibold shadow-sm disabled:opacity-60 ${solid[color === 'gray' ? 'primary' : color]}`}
                        >
                            {t(action.modalSubmitLabel)}
                        </button>
                    )}
                </div>
            </form>
        </div>
    );
}
