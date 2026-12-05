import { useLanguage, useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import { RecordForm } from '../components/RecordForm';
import type { FormSchema, PanelProps, RecordData, ResourceProps } from '../types';

type Props = { panel: PanelProps; resource: ResourceProps; form: FormSchema; record: RecordData };

export default function CreateRecord({ panel, resource, form, record }: Props) {
    const t = useT();
    const { locale } = useLanguage();
    const label = t(resource.label);

    return (
        <Layout
            panel={panel}
            title={t('Create :label', { label: locale === 'en' ? label.toLowerCase() : label })}
            breadcrumbs={[{ label: t(resource.pluralLabel), url: resource.url }, { label: t('Create') }]}
        >
            <RecordForm schema={form} record={record} action={resource.url} method="post" submitLabel={t('Create')} cancelUrl={resource.url} liveUrl={`${resource.url}/form-state`} uploadUrl={`${resource.url}/upload`} />
        </Layout>
    );
}
