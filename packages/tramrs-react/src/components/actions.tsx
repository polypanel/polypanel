import { router, useForm } from '@inertiajs/react';
import { type FormEvent, useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import type { ActionSchema, Color, RecordData } from '../types';
import { Button } from './Button';
import { emptyValue, FieldInput } from './fields';
import { useT } from './i18n';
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
    primary: 'bg-(--tram-primary-600) text-white hover:bg-(--tram-primary-500)',
    success: 'bg-emerald-600 text-white hover:bg-emerald-500',
    warning: 'bg-amber-500 text-white hover:bg-amber-400',
    danger: 'bg-rose-600 text-white hover:bg-rose-500',
    info: 'bg-sky-600 text-white hover:bg-sky-500',
    gray: 'bg-surface text-gray-900 ring-1 ring-gray-300 ring-inset hover:bg-gray-50',
};

const link: Record<Color, string> = {
    primary: 'text-(--tram-primary-600) hover:text-(--tram-primary-700)',
    success: 'text-emerald-600 hover:text-emerald-700',
    warning: 'text-amber-600 hover:text-amber-700',
    danger: 'text-rose-600 hover:text-rose-700',
    info: 'text-sky-600 hover:text-sky-700',
    gray: 'text-gray-500 hover:text-gray-700',
};

const ring: Record<Color, string> = {
    primary: 'bg-(--tram-primary-50) text-(--tram-primary-600)',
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
    style?: 'button' | 'link';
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
    return action.requiresConfirmation || action.form !== null;
}

function colorOf(action: ActionSchema): Color {
    return isColor(action.color) ? action.color : 'primary';
}

/** A custom action's button, which runs it straight away or after a confirmation or form modal. */
/** A tooltip and `aria-keyshortcuts` for an action's shortcuts. */
function shortcutProps(bindings: string[] | undefined, t: ReturnType<typeof useT>) {
    if (!bindings?.length) return {};
    return { title: t('Keyboard shortcut: :keys', { keys: bindings.map(formatBinding).join(', ') }), 'aria-keyshortcuts': ariaKeys(bindings) };
}

export function ActionButton({ action, url, scope, payload = {}, style = 'button', onDone, bindKeys = false, record }: Props) {
    const t = useT();
    const [open, setOpen] = useState(false);
    const [processing, setProcessing] = useState(false);
    const color = colorOf(action);
    const endpoint = endpointFor(url, scope, action);
    useKeys(bindKeys ? action.keyBindings : undefined, () => !open && !processing && run());
    const shortcut = bindKeys ? shortcutProps(action.keyBindings, t) : {};

    function run() {
        if (needsModal(action)) {
            setOpen(true);
            return;
        }
        setProcessing(true);
        router.post(endpoint, payload as never, {
            preserveScroll: true,
            onSuccess: () => onDone?.(),
            onFinish: () => setProcessing(false),
        });
    }

    const icon = action.icon && <Icon name={action.icon} className={style === 'link' ? 'size-4' : '-ms-0.5 size-4'} />;

    return (
        <>
            {style === 'link' ? (
                <button type="button" disabled={processing} onClick={run} {...shortcut} className={`inline-flex items-center gap-1 font-medium disabled:opacity-60 ${link[color]}`}>
                    {icon}
                    {t(action.label)}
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

/** Record actions behind a "more" menu, to keep table rows narrow. */
export function ActionGroup({ actions, url, payload, record }: { actions: ActionSchema[]; url: string; payload: Record<string, unknown>; record?: RecordData }) {
    const t = useT();
    const [menu, setMenu] = useState<{ top: number; right: number } | null>(null);
    const [active, setActive] = useState<ActionSchema | null>(null);
    const button = useRef<HTMLButtonElement>(null);

    useEffect(() => {
        if (!menu) return;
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
        if (rect) setMenu({ top: rect.bottom + 4, right: window.innerWidth - rect.right });
    }

    function choose(action: ActionSchema) {
        setMenu(null);
        if (needsModal(action)) setActive(action);
        else router.post(endpointFor(url, 'record', action), payload as never, { preserveScroll: true });
    }

    if (actions.length === 0) return null;

    return (
        <>
            <button ref={button} type="button" onClick={() => (menu ? setMenu(null) : open())} aria-haspopup="menu" aria-expanded={menu !== null} className="rounded-lg p-1 text-gray-400 hover:bg-gray-100 hover:text-gray-600">
                <span className="sr-only">{t('More actions')}</span>
                <Icon name="ellipsis-vertical" className="size-5" />
            </button>
            {menu &&
                createPortal(
                    <>
                        <div className="fixed inset-0 z-40" onClick={() => setMenu(null)} />
                        <div role="menu" className="fixed z-50 min-w-44 rounded-lg bg-surface p-1 text-start shadow-lg ring-1 ring-gray-950/10" style={{ top: menu.top, right: menu.right }}>
                            {actions.map((action) => (
                                <button
                                    key={action.name}
                                    type="button"
                                    role="menuitem"
                                    onClick={() => choose(action)}
                                    className={`flex w-full items-center gap-2 rounded-md px-3 py-2 text-sm font-medium hover:bg-gray-50 ${link[colorOf(action)]}`}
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
                    <ActionModal action={active} color={colorOf(active)} endpoint={endpointFor(url, 'record', active)} payload={payload} record={record} onClose={() => setActive(null)} onDone={() => setActive(null)} />,
                    document.body,
                )}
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

    return (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4" role="dialog" aria-modal="true" aria-labelledby="tram-action-heading">
            <div className="absolute inset-0 bg-black/50" onClick={onClose} />
            <form onSubmit={submit} className="relative w-full max-w-lg rounded-2xl bg-surface p-6 shadow-xl">
                <div className={fields.length ? '' : 'text-center'}>
                    {!fields.length && (
                        <div className={`mx-auto grid size-12 place-items-center rounded-full ${ring[color]}`}>
                            <Icon name={action.icon ?? 'exclamation-triangle'} className="size-6" />
                        </div>
                    )}
                    <h3 id="tram-action-heading" className={`text-base font-semibold text-gray-950 ${fields.length ? '' : 'mt-4'}`}>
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
                <div className="mt-6 grid grid-cols-2 gap-3">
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
