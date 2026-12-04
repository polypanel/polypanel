import { router } from '@inertiajs/react';
import { useState } from 'react';

import { Button, ButtonLink } from '../components/Button';
import { Entry } from '../components/entries';
import { Layout } from '../components/Layout';
import { ConfirmModal } from '../components/Modal';
import { Components } from '../components/Schema';
import type { FormSchema, PanelProps, RecordData, ResourceProps } from '../types';

type Props = {
    panel: PanelProps;
    resource: ResourceProps;
    infolist: FormSchema;
    record: RecordData;
    recordTitle: string | null;
    recordUrl: string;
};

export default function ViewRecord({ panel, resource, infolist, record, recordTitle, recordUrl }: Props) {
    const [confirming, setConfirming] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const name = recordTitle ?? `${resource.label} #${String(record[resource.primaryKey])}`;

    return (
        <Layout
            panel={panel}
            title={name}
            breadcrumbs={[{ label: resource.pluralLabel, url: resource.url }, { label: name }, { label: 'View' }]}
            actions={
                <>
                    {resource.canEdit && (
                        <ButtonLink href={`${recordUrl}/edit`} icon="pencil-square">
                            Edit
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
            <Components fields={infolist.fields} columns={infolist.columns} card errors={{}} render={(field) => <Entry field={field} record={record} />} />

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
