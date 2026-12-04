import { Layout } from '../components/Layout';
import { RecordForm } from '../components/RecordForm';
import type { FormSchema, PanelProps, RecordData, ResourceProps } from '../types';

type Props = { panel: PanelProps; resource: ResourceProps; form: FormSchema; record: RecordData };

export default function CreateRecord({ panel, resource, form, record }: Props) {
    return (
        <Layout
            panel={panel}
            title={`Create ${resource.label.toLowerCase()}`}
            breadcrumbs={[{ label: resource.pluralLabel, url: resource.url }, { label: 'Create' }]}
        >
            <RecordForm schema={form} record={record} action={resource.url} method="post" submitLabel="Create" cancelUrl={resource.url} />
        </Layout>
    );
}
