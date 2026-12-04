import { router } from '@inertiajs/react';
import { useState } from 'react';

import { Button, ButtonLink } from '../components/Button';
import { Layout } from '../components/Layout';
import { ConfirmModal } from '../components/Modal';
import { RecordForm } from '../components/RecordForm';
import type { FormSchema, PanelProps, RecordData, ResourceProps } from '../types';

type Props = {
    panel: PanelProps;
    resource: ResourceProps;
    form: FormSchema;
    record: RecordData;
    recordTitle: string | null;
    recordUrl: string;
};

export default function EditRecord({ panel, resource, form, record, recordTitle, recordUrl }: Props) {
    const [confirming, setConfirming] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const name = recordTitle ?? `${resource.label} #${String(record[resource.primaryKey])}`;

    return (
        <Layout
            panel={panel}
            title={`Edit ${name}`}
            breadcrumbs={[{ label: resource.pluralLabel, url: resource.url }, { label: name }, { label: 'Edit' }]}
            actions={
                <>
                    {resource.canView && (
                        <ButtonLink href={recordUrl} variant="secondary" icon="eye">
                            View
                        </ButtonLink>
                    )}
                    {resource.canDelete && (
                        <Button variant="danger" icon="trash" onClick={() => setConfirming(true)}>
                            Delete
                        </Button>
                    )}
                </>
            }
        >
            <RecordForm schema={form} record={record} action={recordUrl} method="put" submitLabel="Save changes" cancelUrl={resource.url} />

            {confirming && (
                <ConfirmModal
                    title={`Delete ${resource.label.toLowerCase()}`}
                    confirmLabel="Delete"
                    processing={deleting}
                    onCancel={() => setConfirming(false)}
                    onConfirm={() => {
                        setDeleting(true);
                        router.delete(recordUrl, { onFinish: () => setDeleting(false) });
                    }}
                >
                    Are you sure you want to delete <strong>{name}</strong>? This can't be undone.
                </ConfirmModal>
            )}
        </Layout>
    );
}
