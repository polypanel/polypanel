import { useForm } from '@inertiajs/react';
import { type FormEvent, type ReactNode, useEffect, useRef } from 'react';

import type { Field, FormSchema, RecordData } from '../types';
import { Button, ButtonLink } from './Button';
import { shows, withDependentsCleared, withOptionsFor } from './conditions';
import { FieldInput } from './fields';
import { useT } from './i18n';
import { ariaKeys, formatBinding, useKeys } from './keys';
import { Components } from './Schema';
import { FormContext, withoutFiles, xsrfToken } from './endpoint';
import { useWizard, WizardContext } from './wizard';

/** Flat on purpose: a recursive value type is too deep for `useForm` to infer. */
type FormValue = string | number | boolean | null | string[] | number[] | Record<string, string>[] | Record<string, string>;


type Props = {
    schema: FormSchema;
    record: RecordData;
    action: string;
    method: 'post' | 'put';
    submitLabel: string;
    /** Where Cancel goes on a page. */
    cancelUrl?: string;
    /** What Cancel does in a modal, instead of going to `cancelUrl`. */
    onCancel?: () => void;
    /** Set in a modal: the server sends the user back where they were, and this runs once saved. */
    onSaved?: () => void;
    /** The modal's layer, so Ctrl/⌘+S saves this form and not one beneath it. */
    layer?: symbol | null;
    extraActions?: ReactNode;
    /** Where live fields send the form's state: the resource's `form-state` URL. */
    liveUrl?: string;
    /** The key of the record being edited, for live fields and uploads. */
    recordKey?: unknown;
    /** The resource's URL, under which upload fields store files and selects search options. */
    endpoint?: string;
};

/** Text-like fields wait until the user stops typing before a live update. */
const typed = ['text', 'email', 'number', 'textarea', 'markdown_editor', 'color_picker'];

const save = ['mod+s'];

export function RecordForm({ schema, record, action, method, submitLabel, cancelUrl, onCancel, onSaved, layer = null, extraActions, liveUrl, recordKey, endpoint }: Props) {
    const t = useT();
    const element = useRef<HTMLFormElement>(null);
    // Ctrl/⌘+S saves, from any field, the way it saves a document.
    useKeys(save, () => element.current?.requestSubmit(), layer);
    const [initial, files] = withoutFiles(record);
    const form = useForm<Record<string, FormValue>>(initial as Record<string, FormValue>);
    const latest = useRef(form.data);
    latest.current = form.data;
    const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
    const focused = useRef<unknown>(null);
    useEffect(() => () => clearTimeout(timer.current), []);

    const errors = form.errors as Record<string, string | undefined>;
    const wizard = useWizard({
        fields: schema.fields,
        url: action,
        method,
        editing: method === 'put',
        data: () => latest.current,
        setErrors: (next) => {
            form.clearErrors();
            form.setError(next);
        },
        clearErrors: () => form.clearErrors(),
    });

    /** Run the field's server hook on the form's values, then apply the fields it changed. */
    function update(field: Field, data: Record<string, FormValue>, old: unknown) {
        if (!liveUrl) return;
        fetch(liveUrl, {
            method: 'POST',
            credentials: 'same-origin',
            headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
            body: JSON.stringify({ field: field.name, data, old, record: recordKey ?? null }),
        })
            .then((response) => (response.ok ? response.json() : null))
            .then((body: { changes?: Record<string, FormValue> } | null) => {
                const changes = body?.changes ?? {};
                if (Object.keys(changes).length > 0) form.setData((current) => ({ ...current, ...changes }));
            })
            .catch(() => {});
    }

    function change(field: Field, value: FormValue) {
        const old = latest.current[field.name];
        const data = withDependentsCleared(schema.fields, { ...latest.current, [field.name]: value }, field.name) as Record<string, FormValue>;
        latest.current = data;
        form.setData(data);
        if (field.live !== 'change') return;
        clearTimeout(timer.current);
        if (typed.includes(field.kind)) {
            timer.current = setTimeout(() => update(field, { ...latest.current }, old), 500);
        } else {
            update(field, data, old);
        }
    }

    function submit(event: FormEvent) {
        if (wizard.advance(event)) return;
        event.preventDefault();
        form.submit(method, action, {
            preserveScroll: true,
            ...(onSaved ? { headers: { 'X-Tram-Modal': '1' }, onSuccess: onSaved } : {}),
        });
    }

    return (
        <FormContext.Provider value={endpoint ? { url: endpoint, record: recordKey, files } : null}>
            <WizardContext.Provider value={wizard.control}>
                <form ref={element} onSubmit={submit} className="space-y-6">
                    <Components
                        fields={schema.fields}
                        columns={schema.columns}
                        card={onSaved === undefined}
                        visible={(field) => shows(field, form.data)}
                        render={(field) => (
                            <div
                                onFocus={() => (focused.current = latest.current[field.name])}
                                onBlur={(event) => {
                                    // Only when focus leaves the field, not when it moves inside it.
                                    if (field.live !== 'blur' || event.currentTarget.contains(event.relatedTarget as Node | null)) return;
                                    if (latest.current[field.name] !== focused.current) update(field, { ...latest.current }, focused.current);
                                }}
                            >
                                <FieldInput field={withOptionsFor(field, form.data)} value={form.data[field.name]} error={errors[field.name]} errors={errors} onChange={(value) => change(field, value as FormValue)} />
                            </div>
                        )}
                        errors={errors}
                    />
                    <div className="flex flex-wrap items-center gap-3">
                        {wizard.showSubmit && (
                            <Button type="submit" disabled={form.processing} title={t('Keyboard shortcut: :keys', { keys: formatBinding(save[0]) })} aria-keyshortcuts={ariaKeys(save)}>
                                {form.processing ? t('Saving…') : submitLabel}
                            </Button>
                        )}
                        {extraActions}
                        {onCancel ? (
                            <Button variant="secondary" onClick={onCancel}>
                                {t('Cancel')}
                            </Button>
                        ) : (
                            <ButtonLink href={cancelUrl ?? '..'} variant="secondary">
                                {t('Cancel')}
                            </ButtonLink>
                        )}
                    </div>
                </form>
            </WizardContext.Provider>
        </FormContext.Provider>
    );
}
