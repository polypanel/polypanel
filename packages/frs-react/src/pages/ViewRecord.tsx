import { router } from '@inertiajs/react';
import { useState } from 'react';

import { ActionButton } from '../components/actions';
import { Button, ButtonLink } from '../components/Button';
import { Entry } from '../components/entries';
import { Icon } from '../components/Icon';
import { Layout } from '../components/Layout';
import { ConfirmModal } from '../components/Modal';
import { Components } from '../components/Schema';
import type { ActionSchema, FormSchema, PanelProps, RecordData, ResourceProps } from '../types';

type Props = {
    panel: PanelProps;
    resource: ResourceProps;
    infolist: FormSchema;
    record: RecordData;
    recordTitle: string | null;
    recordUrl: string;
    actions: ActionSchema[];
    hiddenActions: string[];
};

export default function ViewRecord({ panel, resource, infolist, record, recordTitle, recordUrl, actions, hiddenActions }: Props) {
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
                    {actions
                        .filter((action) => !hiddenActions.includes(action.name))
                        .map((action) => (
                            <ActionButton key={action.name} action={action} url={resource.url} scope="record" payload={{ _record: record[resource.primaryKey] }} />
                        ))}
                    {resource.canRestore && (
                        <Button variant="secondary" icon="arrow-uturn-left" onClick={() => router.post(`${recordUrl}/restore`, {}, { preserveScroll: true })}>
                            Restore
                        </Button>
                    )}
                    {resource.canForceDelete && (
                        <Button variant="danger" icon="trash" onClick={() => setConfirming(true)}>
                            Force delete
                        </Button>
                    )}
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
            {resource.trashed && (
                <div className="flex items-center gap-2 rounded-lg bg-amber-50 px-4 py-3 text-sm text-amber-800 ring-1 ring-amber-600/20">
                    <Icon name="exclamation-triangle" className="size-5" />
                    This {resource.label.toLowerCase()} is in the trash.
                </div>
            )}
            <Components fields={infolist.fields} columns={infolist.columns} card errors={{}} render={(field) => <Entry field={field} record={record} />} />

            {confirming && (
                <ConfirmModal
                    title={`Delete ${resource.label.toLowerCase()}`}
                    confirmLabel="Delete"
                    processing={deleting}
                    onCancel={() => setConfirming(false)}
                    onConfirm={() => {
                        setDeleting(true);
                        router.delete(resource.trashed ? `${recordUrl}/force` : recordUrl, { onFinish: () => setDeleting(false) });
                    }}
                >
                    {resource.softDeletes && !resource.trashed ? (
                        <>
                            <strong>{name}</strong> will move to the trash, where you can restore it.
                        </>
                    ) : (
                        <>
                            Are you sure you want to delete <strong>{name}</strong> for good? This can't be undone.
                        </>
                    )}
                </ConfirmModal>
            )}
        </Layout>
    );
}
