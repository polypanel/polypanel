import { useEffect, useState } from 'react';

import type { FormSchema, RecordData, ResourceProps } from '../types';
import { useLanguage, useT } from './i18n';
import { FormDialog } from './Modal';
import { RecordForm } from './RecordForm';

/** What a simple resource's modal shows: the create form, or the edit form of one record. */
export type RecordModalState = { mode: 'create' } | { mode: 'edit'; id: unknown } | null;

type EditForm = { form: FormSchema; record: RecordData; recordTitle: string | null; recordUrl: string };

type Props = {
    resource: ResourceProps;
    state: Exclude<RecordModalState, null>;
    /** The create form and its starting values, which the list page carries. */
    createForm?: { form: FormSchema; record: RecordData } | null;
    onClose: () => void;
};

/** A simple resource's create or edit form in a modal over its list. */
export function RecordModal({ resource, state, createForm, onClose }: Props) {
    const t = useT();
    const { locale } = useLanguage();
    const label = t(resource.label);
    const [edit, setEdit] = useState<EditForm | null>(null);
    const [failed, setFailed] = useState(false);
    const id = state.mode === 'edit' ? String(state.id) : null;

    // The edit form is fetched when the modal opens, with the record as it is now.
    useEffect(() => {
        if (id === null) return;
        let current = true;
        setEdit(null);
        setFailed(false);
        fetch(`${resource.url}/${encodeURIComponent(id)}/form`, { credentials: 'same-origin', headers: { Accept: 'application/json' } })
            .then((response) => (response.ok ? (response.json() as Promise<EditForm>) : Promise.reject(new Error(String(response.status)))))
            .then((body) => current && setEdit(body))
            .catch(() => current && setFailed(true));
        return () => {
            current = false;
        };
    }, [id, resource.url]);

    if (state.mode === 'create') {
        if (!createForm) return null;
        return (
            <FormDialog title={t('Create :label', { label: locale === 'en' ? label.toLowerCase() : label })} onClose={onClose}>
                {(layer) => (
                    <RecordForm
                        schema={createForm.form}
                        record={createForm.record}
                        action={resource.url}
                        method="post"
                        submitLabel={t('Create')}
                        onCancel={onClose}
                        onSaved={onClose}
                        layer={layer}
                        liveUrl={`${resource.url}/form-state`}
                        endpoint={resource.url}
                    />
                )}
            </FormDialog>
        );
    }

    const name = edit?.recordTitle ?? `${label} #${id ?? ''}`;
    return (
        <FormDialog title={t('Edit :label', { label: name })} onClose={onClose}>
            {(layer) =>
                edit ? (
                    <RecordForm
                        key={id}
                        schema={edit.form}
                        record={edit.record}
                        action={edit.recordUrl}
                        method="put"
                        submitLabel={t('Save changes')}
                        onCancel={onClose}
                        onSaved={onClose}
                        layer={layer}
                        liveUrl={`${resource.url}/form-state`}
                        recordKey={edit.record[resource.primaryKey]}
                        endpoint={resource.url}
                    />
                ) : (
                    <p className="py-8 text-center text-sm text-gray-500" role="status">
                        {failed ? t('Something went wrong.') : t('Loading…')}
                    </p>
                )
            }
        </FormDialog>
    );
}
