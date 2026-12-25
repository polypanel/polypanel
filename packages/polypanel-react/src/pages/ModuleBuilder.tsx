import { Link, router } from '@inertiajs/react';
import {
    ALLOWED_COLUMN_FORMATS,
    applyComputedFields,
    availableTransitions,
    lintSchema,
    shows,
    type Column,
    type DynamicModuleSchema,
    type ExprNode,
    type Field,
    type FieldKind,
    type PanelProps,
    type WorkflowTransition,
} from '@polypanel/core';
import { useMemo, useState } from 'react';

import { fetchJson } from '../components/endpoint';
import { useLanguage, useT } from '../components/i18n';
import { Layout } from '../components/Layout';

export type BuilderModuleSummary = {
    key: string;
    slug: string;
    label: string;
    pluralLabel: string;
    version: number;
    hash: string;
    source: string;
    status: string;
    liveUrl: string | null;
    versionsCount: number;
};

export type BuilderRelationTable = {
    table: string;
    label: string;
    primaryKey: string;
};

type VersionEntry = {
    version: number;
    hash: string;
    source: string;
    status: string;
};

type StudioTab = 'fields' | 'table' | 'workflow' | 'preview' | 'json';

const DESIGNER_FIELD_KINDS: FieldKind[] = [
    'text',
    'email',
    'number',
    'textarea',
    'select',
    'toggle',
    'checkbox',
    'radio',
    'date',
    'date_time',
    'tags_input',
    'color_picker',
    'rich_editor',
    'markdown_editor',
    'file_upload',
    'repeater',
    'password',
];

function emptyField(index: number): Field {
    return {
        name: `field_${index + 1}`,
        kind: 'text',
        label: `Field ${index + 1}`,
        required: false,
        numericOptions: false,
        columnSpan: 1,
        disabled: false,
        collapsible: false,
        collapsed: false,
        inline: false,
        indexed: false,
    };
}

function emptyModuleSchema(key = 'custom_module'): DynamicModuleSchema {
    return {
        schema_version: 1,
        schema_key: key,
        resource: {
            slug: key.replace(/_/g, '-'),
            label: 'Custom Item',
            pluralLabel: 'Custom Items',
            icon: 'squares-2x2',
            navigationGroup: 'Dynamic',
            primaryKey: 'id',
            softDeletes: true,
        },
        form: {
            columns: 2,
            fields: [
                {
                    ...emptyField(0),
                    name: 'title',
                    label: 'Title',
                    required: true,
                    indexed: true,
                },
                {
                    ...emptyField(1),
                    name: 'status',
                    kind: 'select',
                    label: 'Status',
                    required: true,
                    indexed: true,
                    default: 'draft',
                    options: [
                        { value: 'draft', label: 'Draft' },
                        { value: 'published', label: 'Published' },
                    ],
                },
            ],
        },
        table: {
            columns: [
                {
                    name: 'title',
                    label: 'Title',
                    sortable: true,
                    searchable: true,
                    toggleable: false,
                    format: { type: 'text' },
                },
                {
                    name: 'status',
                    label: 'Status',
                    sortable: true,
                    searchable: false,
                    toggleable: false,
                    format: {
                        type: 'badge',
                        colors: [
                            ['draft', 'gray'],
                            ['published', 'success'],
                        ],
                    },
                },
            ],
            filters: [],
            searchable: true,
            perPageOptions: [10, 25, 50],
            bulkDelete: true,
            striped: true,
            exportable: true,
        },
    };
}

export default function ModuleBuilder({
    panel,
    builderUrl,
    modules: initialModules,
    relationTables = [],
}: {
    panel: PanelProps;
    builderUrl: string;
    modules: BuilderModuleSummary[];
    relationTables?: BuilderRelationTable[];
}) {
    const t = useT();
    const { locale } = useLanguage();
    const isAr = locale === 'ar';

    const [modules, setModules] = useState<BuilderModuleSummary[]>(initialModules);
    const [activeKey, setActiveKey] = useState<string>(initialModules[0]?.key ?? 'custom_module');
    const [schema, setSchema] = useState<DynamicModuleSchema>(() => emptyModuleSchema(initialModules[0]?.key ?? 'custom_module'));
    const [versions, setVersions] = useState<VersionEntry[]>([]);
    const [selectedFieldIdx, setSelectedFieldIdx] = useState<number>(0);
    const [dragIndex, setDragIndex] = useState<number | null>(null);
    const [tab, setTab] = useState<StudioTab>('fields');
    const [busy, setBusy] = useState(false);
    const [banner, setBanner] = useState<{ type: 'success' | 'error'; text: string } | null>(null);
    const [previewValues, setPreviewValues] = useState<Record<string, unknown>>({});
    const [serverPreview, setServerPreview] = useState<string | null>(null);

    const lint = useMemo(() => lintSchema(schema), [schema]);
    const fields = schema.form?.fields ?? [];
    const columns = schema.table?.columns ?? [];
    const selectedField = fields[selectedFieldIdx] ?? null;

    const computedPreview = useMemo(
        () => applyComputedFields(fields, previewValues),
        [fields, previewValues],
    );

    const activeSummary = useMemo(
        () => modules.find((m) => m.key === activeKey) ?? null,
        [modules, activeKey],
    );

    async function loadModule(key: string) {
        setBusy(true);
        setBanner(null);
        try {
            const res = await fetchJson<{
                module: BuilderModuleSummary;
                schema: DynamicModuleSchema;
                versions: VersionEntry[];
            }>(`${builderUrl}/modules/${encodeURIComponent(key)}`);
            setActiveKey(res.module.key);
            setSchema(res.schema);
            setVersions(res.versions);
            setSelectedFieldIdx(0);
            setPreviewValues({});
            setServerPreview(null);
        } catch (err) {
            setBanner({ type: 'error', text: err instanceof Error ? err.message : 'Failed to load module.' });
        } finally {
            setBusy(false);
        }
    }

    function createNewModule() {
        const nextNum = modules.length + 1;
        const key = `module_${nextNum}`;
        setActiveKey(key);
        setSchema(emptyModuleSchema(key));
        setVersions([]);
        setSelectedFieldIdx(0);
        setPreviewValues({});
        setServerPreview(null);
        setBanner(null);
    }

    async function saveModule(status: 'draft' | 'published') {
        if (!lint.ok) {
            setBanner({ type: 'error', text: lint.errors[0] ?? 'Schema has lint errors.' });
            return;
        }
        setBusy(true);
        setBanner(null);
        try {
            const payload = { schema_key: activeKey, status, schema: { ...schema, schema_key: activeKey } };
            const res = await fetchJson<{ module: BuilderModuleSummary; schema: DynamicModuleSchema }>(
                `${builderUrl}/modules`,
                { method: 'POST', body: payload },
            );
            setSchema(res.schema);
            setModules((prev) => {
                const exists = prev.some((m) => m.key === res.module.key);
                return exists ? prev.map((m) => (m.key === res.module.key ? res.module : m)) : [...prev, res.module];
            });
            setBanner({
                type: 'success',
                text:
                    status === 'published'
                        ? isAr
                            ? `تم نشر الوحدة "${res.module.key}" (v${res.module.version}) بنجاح.`
                            : `Published "${res.module.key}" (v${res.module.version}).`
                        : isAr
                          ? `تم حفظ المسودة "${res.module.key}" (v${res.module.version}).`
                          : `Saved draft "${res.module.key}" (v${res.module.version}).`,
            });
            await loadModule(res.module.key);
            if (status === 'published') {
                router.reload({ only: ['panel'] });
            }
        } catch (err) {
            setBanner({ type: 'error', text: err instanceof Error ? err.message : 'Failed to save module.' });
        } finally {
            setBusy(false);
        }
    }

    async function publishLatest() {
        setBusy(true);
        setBanner(null);
        try {
            const res = await fetchJson<{ module: BuilderModuleSummary; schema: DynamicModuleSchema }>(
                `${builderUrl}/modules/${encodeURIComponent(activeKey)}/publish`,
                { method: 'POST', body: {} },
            );
            setModules((prev) => prev.map((m) => (m.key === res.module.key ? res.module : m)));
            setSchema(res.schema);
            setBanner({
                type: 'success',
                text: isAr
                    ? `تم نشر الإصدار v${res.module.version} وهو الآن متاح مباشرة.`
                    : `Published v${res.module.version} live.`,
            });
            await loadModule(res.module.key);
            router.reload({ only: ['panel'] });
        } catch (err) {
            setBanner({ type: 'error', text: err instanceof Error ? err.message : 'Publish failed.' });
        } finally {
            setBusy(false);
        }
    }

    async function rollbackTo(version: number) {
        setBusy(true);
        setBanner(null);
        try {
            const res = await fetchJson<{ module: BuilderModuleSummary; schema: DynamicModuleSchema }>(
                `${builderUrl}/modules/${encodeURIComponent(activeKey)}/rollback`,
                { method: 'POST', body: { version } },
            );
            setModules((prev) => prev.map((m) => (m.key === res.module.key ? res.module : m)));
            setSchema(res.schema);
            setBanner({
                type: 'success',
                text: isAr ? `تم الرجوع إلى الإصدار v${version}.` : `Rolled back to v${version} (now v${res.module.version}).`,
            });
            await loadModule(res.module.key);
        } catch (err) {
            setBanner({ type: 'error', text: err instanceof Error ? err.message : 'Rollback failed.' });
        } finally {
            setBusy(false);
        }
    }

    async function runServerPreview() {
        setBusy(true);
        setServerPreview(null);
        try {
            const res = await fetchJson<Record<string, unknown>>(
                `${builderUrl}/modules/${encodeURIComponent(activeKey)}/preview`,
                { method: 'POST', body: { schema, payload: previewValues } },
            );
            setServerPreview(JSON.stringify(res, null, 2));
        } catch (err) {
            setServerPreview(err instanceof Error ? err.message : 'Preview request failed.');
        } finally {
            setBusy(false);
        }
    }

    function updateFields(nextFields: Field[]) {
        setSchema((prev) => ({
            ...prev,
            form: { columns: prev.form?.columns ?? 2, fields: nextFields },
        }));
    }

    function updateField(idx: number, patch: Partial<Field>) {
        updateFields(fields.map((f, i) => (i === idx ? { ...f, ...patch } : f)));
    }

    function addField() {
        const next = [...fields, emptyField(fields.length)];
        updateFields(next);
        setSelectedFieldIdx(next.length - 1);
    }

    function removeField(idx: number) {
        const next = fields.filter((_, i) => i !== idx);
        updateFields(next);
        setSelectedFieldIdx(Math.max(0, Math.min(selectedFieldIdx, next.length - 1)));
    }

    function moveField(from: number, to: number) {
        if (to < 0 || to >= fields.length || from === to) return;
        const copy = [...fields];
        const [item] = copy.splice(from, 1);
        copy.splice(to, 0, item);
        updateFields(copy);
        setSelectedFieldIdx(to);
    }

    function syncColumnsFromFields() {
        const nextCols: Column[] = fields
            .filter((f) => f.kind !== 'password' && f.kind !== 'hidden')
            .map((f) => ({
                name: f.name,
                label: f.label || f.name,
                sortable: true,
                searchable: f.kind === 'text' || f.kind === 'email' || f.kind === 'textarea',
                toggleable: false,
                format:
                    f.kind === 'toggle' || f.kind === 'checkbox'
                        ? { type: 'boolean' }
                        : f.kind === 'number'
                          ? { type: 'number', decimals: 2 }
                          : f.kind === 'date'
                            ? { type: 'date' }
                            : f.kind === 'date_time'
                              ? { type: 'date_time' }
                              : { type: 'text' },
            }));
        setSchema((prev) => ({
            ...prev,
            table: {
                searchable: true,
                perPageOptions: [10, 25, 50],
                bulkDelete: true,
                striped: true,
                exportable: true,
                ...prev.table,
                columns: nextCols,
            },
        }));
    }

    function addTransition() {
        const statusField = fields.find((f) => f.name === 'status')?.name ?? fields[0]?.name ?? 'status';
        const existing = schema.workflows ?? { field: statusField, initial: 'draft', transitions: [] };
        const nextTransition: WorkflowTransition = {
            name: `step_${existing.transitions.length + 1}`,
            label: isAr ? 'انتقال جديد' : 'New Transition',
            from: ['draft'],
            to: 'approved',
            color: 'success',
            requiresConfirmation: false,
        };
        setSchema((prev) => ({
            ...prev,
            workflows: {
                ...existing,
                transitions: [...existing.transitions, nextTransition],
            },
        }));
    }

    return (
        <Layout panel={panel} title={t(isAr ? 'منشئ الوحدات' : 'Module Builder')}>
            <div className="space-y-4">
                {/* Header & Lifecycle Controls */}
                <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-white p-4 shadow-xs dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="text-start">
                        <h1 className="text-lg font-semibold text-zinc-900 dark:text-zinc-100">
                            {isAr ? 'استوديو بناء الوحدات الديناميكية' : 'Visual Module Builder Studio'}
                        </h1>
                        <p className="text-xs text-zinc-500 dark:text-zinc-400">
                            {isAr
                                ? 'صمّم الجداول والنماذج والمنطق التصريحي بدون Migrations، ثم انشر مباشرةً أو صدّر للكود عبر polypanel:eject.'
                                : 'Design forms, tables, computed ASTs, workflows, and hybrid relations without migrations — then publish live or eject to code.'}
                        </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                        <span
                            className={`rounded-full px-2.5 py-1 text-xs font-medium ${
                                lint.ok
                                    ? 'bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300'
                                    : 'bg-rose-50 text-rose-700 dark:bg-rose-950/60 dark:text-rose-300'
                            }`}
                        >
                            {lint.ok
                                ? isAr
                                    ? 'Schema سليم ✓'
                                    : 'Schema Valid ✓'
                                : isAr
                                  ? `${lint.errors.length} أخطاء في الفحص`
                                  : `${lint.errors.length} Lint Issue(s)`}
                        </span>
                        <button
                            type="button"
                            disabled={busy || !lint.ok}
                            onClick={() => void saveModule('draft')}
                            className="rounded-lg border border-zinc-300 bg-white px-3 py-1.5 text-sm font-medium text-zinc-800 hover:bg-zinc-50 disabled:opacity-50 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-100"
                        >
                            {isAr ? 'حفظ مسودة' : 'Save Draft'}
                        </button>
                        <button
                            type="button"
                            disabled={busy || !lint.ok}
                            onClick={() => void saveModule('published')}
                            className="rounded-lg bg-amber-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-amber-700 disabled:opacity-50"
                        >
                            {isAr ? 'نشر مباشر' : 'Publish Live'}
                        </button>
                        {activeSummary?.status === 'draft' && (
                            <button
                                type="button"
                                disabled={busy}
                                onClick={() => void publishLatest()}
                                className="rounded-lg bg-emerald-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-emerald-700 disabled:opacity-50"
                            >
                                {isAr ? 'اعتماد المسودة' : 'Promote Draft'}
                            </button>
                        )}
                        {activeSummary?.liveUrl && (
                            <Link
                                href={activeSummary.liveUrl}
                                className="rounded-lg border border-amber-500/40 px-3 py-1.5 text-sm font-medium text-amber-700 hover:bg-amber-50 dark:text-amber-300 dark:hover:bg-amber-950/40"
                            >
                                {isAr ? 'فتح الوحدة الحية ↗' : 'Open Live Module ↗'}
                            </Link>
                        )}
                    </div>
                </div>

                {banner && (
                    <div
                        className={`rounded-lg border px-4 py-2.5 text-sm ${
                            banner.type === 'success'
                                ? 'border-emerald-200 bg-emerald-50 text-emerald-800 dark:border-emerald-900 dark:bg-emerald-950/40 dark:text-emerald-200'
                                : 'border-rose-200 bg-rose-50 text-rose-800 dark:border-rose-900 dark:bg-rose-950/40 dark:text-rose-200'
                        }`}
                    >
                        {banner.text}
                    </div>
                )}

                {!lint.ok && (
                    <div className="rounded-lg border border-rose-200 bg-rose-50/70 p-3 text-xs text-rose-800 dark:border-rose-900 dark:bg-rose-950/30 dark:text-rose-200">
                        <div className="mb-1 font-semibold">{isAr ? 'أخطاء SchemaLinter:' : 'SchemaLinter Errors:'}</div>
                        <ul className="list-disc space-y-0.5 ps-5">
                            {lint.errors.map((err, i) => (
                                <li key={i}>{err}</li>
                            ))}
                        </ul>
                    </div>
                )}

                <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
                    {/* Left / Start Sidebar: Modules & Version History */}
                    <aside className="space-y-4 lg:col-span-3">
                        <div className="rounded-xl border border-zinc-200 bg-white p-3 dark:border-zinc-800 dark:bg-zinc-900">
                            <div className="mb-2 flex items-center justify-between">
                                <h2 className="text-xs font-semibold uppercase tracking-wide text-zinc-500">
                                    {isAr ? 'الوحدات' : 'Modules'}
                                </h2>
                                <button
                                    type="button"
                                    onClick={createNewModule}
                                    className="rounded-md bg-zinc-900 px-2 py-1 text-xs font-medium text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900"
                                >
                                    + {isAr ? 'جديد' : 'New'}
                                </button>
                            </div>
                            <div className="space-y-1">
                                {modules.length === 0 ? (
                                    <p className="py-4 text-center text-xs text-zinc-400">
                                        {isAr ? 'لا توجد وحدات محفوظة بعد.' : 'No stored modules yet.'}
                                    </p>
                                ) : (
                                    modules.map((mod) => (
                                        <button
                                            key={mod.key}
                                            type="button"
                                            onClick={() => void loadModule(mod.key)}
                                            className={`flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-start text-sm transition ${
                                                mod.key === activeKey
                                                    ? 'bg-amber-50 font-medium text-amber-900 dark:bg-amber-950/50 dark:text-amber-200'
                                                    : 'text-zinc-700 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800'
                                            }`}
                                        >
                                            <span className="truncate">{mod.pluralLabel || mod.key}</span>
                                            <span className="ms-2 shrink-0 rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400">
                                                v{mod.version} · {mod.status}
                                            </span>
                                        </button>
                                    ))
                                )}
                            </div>
                        </div>

                        {versions.length > 0 && (
                            <div className="rounded-xl border border-zinc-200 bg-white p-3 dark:border-zinc-800 dark:bg-zinc-900">
                                <h2 className="mb-2 text-xs font-semibold uppercase tracking-wide text-zinc-500">
                                    {isAr ? 'سجل الإصدارات والرجوع' : 'Version History & Rollback'}
                                </h2>
                                <div className="space-y-1.5">
                                    {versions.map((ver) => (
                                        <div
                                            key={ver.version}
                                            className="flex items-center justify-between rounded-md border border-zinc-100 px-2 py-1.5 text-xs dark:border-zinc-800"
                                        >
                                            <div>
                                                <span className="font-semibold">v{ver.version}</span>
                                                <span className="ms-1.5 text-zinc-500">
                                                    {ver.status} ({ver.source})
                                                </span>
                                            </div>
                                            {ver.version !== versions[0]?.version && (
                                                <button
                                                    type="button"
                                                    disabled={busy}
                                                    onClick={() => void rollbackTo(ver.version)}
                                                    className="text-amber-600 hover:underline dark:text-amber-400"
                                                >
                                                    {isAr ? 'استعادة' : 'Rollback'}
                                                </button>
                                            )}
                                        </div>
                                    ))}
                                </div>
                            </div>
                        )}
                    </aside>

                    {/* Main Studio Workspace */}
                    <section className="space-y-4 lg:col-span-9">
                        {/* Module Metadata */}
                        <div className="grid grid-cols-1 gap-3 rounded-xl border border-zinc-200 bg-white p-4 sm:grid-cols-4 dark:border-zinc-800 dark:bg-zinc-900">
                            <label className="block text-start text-xs">
                                <span className="font-medium text-zinc-600 dark:text-zinc-400">schema_key</span>
                                <input
                                    type="text"
                                    value={activeKey}
                                    onChange={(e) => {
                                        const val = e.target.value;
                                        setActiveKey(val);
                                        setSchema((prev) => ({ ...prev, schema_key: val }));
                                    }}
                                    className="mt-1 w-full rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-950"
                                />
                            </label>
                            <label className="block text-start text-xs">
                                <span className="font-medium text-zinc-600 dark:text-zinc-400">
                                    {isAr ? 'الرابط (Slug)' : 'Slug'}
                                </span>
                                <input
                                    type="text"
                                    value={schema.resource?.slug ?? ''}
                                    onChange={(e) =>
                                        setSchema((prev) => ({
                                            ...prev,
                                            resource: {
                                                label: prev.resource?.label ?? 'Item',
                                                pluralLabel: prev.resource?.pluralLabel ?? 'Items',
                                                ...prev.resource,
                                                slug: e.target.value,
                                            },
                                        }))
                                    }
                                    className="mt-1 w-full rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-950"
                                />
                            </label>
                            <label className="block text-start text-xs">
                                <span className="font-medium text-zinc-600 dark:text-zinc-400">
                                    {isAr ? 'الاسم المفرد' : 'Singular Label'}
                                </span>
                                <input
                                    type="text"
                                    value={schema.resource?.label ?? ''}
                                    onChange={(e) =>
                                        setSchema((prev) => ({
                                            ...prev,
                                            resource: {
                                                slug: prev.resource?.slug ?? activeKey,
                                                pluralLabel: prev.resource?.pluralLabel ?? 'Items',
                                                ...prev.resource,
                                                label: e.target.value,
                                            },
                                        }))
                                    }
                                    className="mt-1 w-full rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-950"
                                />
                            </label>
                            <label className="block text-start text-xs">
                                <span className="font-medium text-zinc-600 dark:text-zinc-400">
                                    {isAr ? 'اسم الجمع' : 'Plural Label'}
                                </span>
                                <input
                                    type="text"
                                    value={schema.resource?.pluralLabel ?? ''}
                                    onChange={(e) =>
                                        setSchema((prev) => ({
                                            ...prev,
                                            resource: {
                                                slug: prev.resource?.slug ?? activeKey,
                                                label: prev.resource?.label ?? 'Item',
                                                ...prev.resource,
                                                pluralLabel: e.target.value,
                                            },
                                        }))
                                    }
                                    className="mt-1 w-full rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-950"
                                />
                            </label>
                        </div>

                        {/* Tabs */}
                        <div className="flex flex-wrap gap-1 border-b border-zinc-200 dark:border-zinc-800">
                            {(
                                [
                                    ['fields', isAr ? 'الحقول والمنطق' : 'Fields & Logic'],
                                    ['table', isAr ? 'الجدول' : 'Table'],
                                    ['workflow', isAr ? 'سير العمل' : 'Workflows'],
                                    ['preview', isAr ? 'معاينة حيّة' : 'Live Preview'],
                                    ['json', 'Canonical JSON'],
                                ] as [StudioTab, string][]
                            ).map(([id, label]) => (
                                <button
                                    key={id}
                                    type="button"
                                    onClick={() => setTab(id)}
                                    className={`border-b-2 px-3 py-2 text-sm font-medium transition ${
                                        tab === id
                                            ? 'border-amber-600 text-amber-700 dark:text-amber-400'
                                            : 'border-transparent text-zinc-500 hover:text-zinc-800 dark:text-zinc-400'
                                    }`}
                                >
                                    {label}
                                </button>
                            ))}
                        </div>

                        {/* Tab: Fields & Declarative Logic */}
                        {tab === 'fields' && (
                            <div className="grid grid-cols-1 gap-4 md:grid-cols-12">
                                <div className="space-y-2 rounded-xl border border-zinc-200 bg-white p-3 md:col-span-5 dark:border-zinc-800 dark:bg-zinc-900">
                                    <div className="flex items-center justify-between">
                                        <span className="text-xs font-semibold text-zinc-500">
                                            {isAr ? 'حقول النموذج (سحب وإفلات)' : 'Form Fields (Drag & Drop)'}
                                        </span>
                                        <button
                                            type="button"
                                            onClick={addField}
                                            className="rounded-md bg-amber-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-amber-700"
                                        >
                                            + {isAr ? 'إضافة حقل' : 'Add Field'}
                                        </button>
                                    </div>
                                    <div className="space-y-1.5">
                                        {fields.map((field, idx) => (
                                            <div
                                                key={`${field.name}-${idx}`}
                                                draggable
                                                onDragStart={() => setDragIndex(idx)}
                                                onDragOver={(e) => e.preventDefault()}
                                                onDrop={() => {
                                                    if (dragIndex !== null) moveField(dragIndex, idx);
                                                    setDragIndex(null);
                                                }}
                                                onClick={() => setSelectedFieldIdx(idx)}
                                                className={`flex cursor-pointer items-center justify-between rounded-lg border px-3 py-2 text-start text-sm ${
                                                    idx === selectedFieldIdx
                                                        ? 'border-amber-500 bg-amber-50/70 dark:bg-amber-950/30'
                                                        : 'border-zinc-200 hover:bg-zinc-50 dark:border-zinc-800 dark:hover:bg-zinc-800/50'
                                                }`}
                                            >
                                                <div className="min-w-0">
                                                    <div className="truncate font-medium text-zinc-900 dark:text-zinc-100">
                                                        {field.label || field.name}
                                                    </div>
                                                    <div className="text-[11px] text-zinc-500">
                                                        {field.name} · {field.kind}
                                                        {field.computed ? ' · computed' : ''}
                                                        {field.relation ? ` · ${field.relation.target}` : ''}
                                                    </div>
                                                </div>
                                                <div className="ms-2 flex shrink-0 items-center gap-1">
                                                    <button
                                                        type="button"
                                                        onClick={(e) => {
                                                            e.stopPropagation();
                                                            moveField(idx, idx - 1);
                                                        }}
                                                        className="rounded px-1.5 py-0.5 text-xs text-zinc-500 hover:bg-zinc-200 dark:hover:bg-zinc-700"
                                                        aria-label="Move up"
                                                    >
                                                        ↑
                                                    </button>
                                                    <button
                                                        type="button"
                                                        onClick={(e) => {
                                                            e.stopPropagation();
                                                            moveField(idx, idx + 1);
                                                        }}
                                                        className="rounded px-1.5 py-0.5 text-xs text-zinc-500 hover:bg-zinc-200 dark:hover:bg-zinc-700"
                                                        aria-label="Move down"
                                                    >
                                                        ↓
                                                    </button>
                                                    <button
                                                        type="button"
                                                        onClick={(e) => {
                                                            e.stopPropagation();
                                                            removeField(idx);
                                                        }}
                                                        className="rounded px-1.5 py-0.5 text-xs text-rose-600 hover:bg-rose-100 dark:hover:bg-rose-950"
                                                        aria-label="Remove field"
                                                    >
                                                        ×
                                                    </button>
                                                </div>
                                            </div>
                                        ))}
                                    </div>
                                </div>

                                {/* Field Property Inspector */}
                                <div className="rounded-xl border border-zinc-200 bg-white p-4 md:col-span-7 dark:border-zinc-800 dark:bg-zinc-900">
                                    {!selectedField ? (
                                        <p className="text-sm text-zinc-400">
                                            {isAr ? 'اختر حقلاً لتعديل خصائصه.' : 'Select a field to inspect its properties.'}
                                        </p>
                                    ) : (
                                        <div className="space-y-3 text-start">
                                            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                                                <label className="block text-xs">
                                                    <span className="font-medium text-zinc-600 dark:text-zinc-400">
                                                        {isAr ? 'الاسم البرمجي (name)' : 'Field Name'}
                                                    </span>
                                                    <input
                                                        type="text"
                                                        value={selectedField.name}
                                                        onChange={(e) => updateField(selectedFieldIdx, { name: e.target.value })}
                                                        className="mt-1 w-full rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-950"
                                                    />
                                                </label>
                                                <label className="block text-xs">
                                                    <span className="font-medium text-zinc-600 dark:text-zinc-400">
                                                        {isAr ? 'العنوان (label)' : 'Label'}
                                                    </span>
                                                    <input
                                                        type="text"
                                                        value={selectedField.label}
                                                        onChange={(e) => updateField(selectedFieldIdx, { label: e.target.value })}
                                                        className="mt-1 w-full rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-950"
                                                    />
                                                </label>
                                                <label className="block text-xs">
                                                    <span className="font-medium text-zinc-600 dark:text-zinc-400">
                                                        {isAr ? 'النوع (kind)' : 'Kind'}
                                                    </span>
                                                    <select
                                                        value={selectedField.kind}
                                                        onChange={(e) =>
                                                            updateField(selectedFieldIdx, { kind: e.target.value as FieldKind })
                                                        }
                                                        className="mt-1 w-full rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-950"
                                                    >
                                                        {DESIGNER_FIELD_KINDS.map((kind) => (
                                                            <option key={kind} value={kind}>
                                                                {kind}
                                                            </option>
                                                        ))}
                                                    </select>
                                                </label>
                                                <label className="block text-xs">
                                                    <span className="font-medium text-zinc-600 dark:text-zinc-400">
                                                        {isAr ? 'امتداد الأعمدة' : 'Column Span'}
                                                    </span>
                                                    <input
                                                        type="number"
                                                        min={1}
                                                        max={12}
                                                        value={selectedField.columnSpan}
                                                        onChange={(e) =>
                                                            updateField(selectedFieldIdx, {
                                                                columnSpan: Math.max(1, Number(e.target.value) || 1),
                                                            })
                                                        }
                                                        className="mt-1 w-full rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-950"
                                                    />
                                                </label>
                                            </div>

                                            <div className="flex flex-wrap gap-4 pt-1 text-xs">
                                                <label className="flex items-center gap-1.5">
                                                    <input
                                                        type="checkbox"
                                                        checked={selectedField.required}
                                                        onChange={(e) =>
                                                            updateField(selectedFieldIdx, { required: e.target.checked })
                                                        }
                                                    />
                                                    <span>{isAr ? 'إلزامي' : 'Required'}</span>
                                                </label>
                                                <label className="flex items-center gap-1.5">
                                                    <input
                                                        type="checkbox"
                                                        checked={Boolean(selectedField.indexed)}
                                                        onChange={(e) =>
                                                            updateField(selectedFieldIdx, { indexed: e.target.checked })
                                                        }
                                                    />
                                                    <span>{isAr ? 'مفهرس (indexed)' : 'Indexed'}</span>
                                                </label>
                                                <label className="flex items-center gap-1.5">
                                                    <input
                                                        type="checkbox"
                                                        checked={Boolean(selectedField.readOnly)}
                                                        onChange={(e) =>
                                                            updateField(selectedFieldIdx, { readOnly: e.target.checked })
                                                        }
                                                    />
                                                    <span>{isAr ? 'للقراءة فقط' : 'Read-only'}</span>
                                                </label>
                                            </div>

                                            {/* Hybrid Relation Configurator */}
                                            {selectedField.kind === 'select' && (
                                                <div className="rounded-lg border border-zinc-200 p-3 dark:border-zinc-800">
                                                    <div className="mb-2 text-xs font-semibold text-zinc-600 dark:text-zinc-400">
                                                        {isAr ? 'علاقة هجينة (Hybrid Relation)' : 'Hybrid Relation (Optional)'}
                                                    </div>
                                                    <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                                                        <select
                                                            value={selectedField.relation?.target ?? ''}
                                                            onChange={(e) => {
                                                                const val = e.target.value;
                                                                if (val === 'dynamic') {
                                                                    updateField(selectedFieldIdx, {
                                                                        relation: {
                                                                            target: 'dynamic',
                                                                            schema_key: modules[0]?.key ?? 'suppliers',
                                                                            title_field: 'name',
                                                                        },
                                                                    });
                                                                } else if (val === 'table') {
                                                                    updateField(selectedFieldIdx, {
                                                                        relation: {
                                                                            target: 'table',
                                                                            table: relationTables[0]?.table ?? 'users',
                                                                            value_column: relationTables[0]?.primaryKey ?? 'id',
                                                                            title_column: 'name',
                                                                        },
                                                                    });
                                                                } else {
                                                                    updateField(selectedFieldIdx, { relation: undefined });
                                                                }
                                                            }}
                                                            className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                                        >
                                                            <option value="">{isAr ? 'خيارات ثابتة' : 'Static Options'}</option>
                                                            <option value="dynamic">
                                                                {isAr ? 'وحدة ديناميكية' : 'Dynamic Module'}
                                                            </option>
                                                            <option value="table">
                                                                {isAr ? 'جدول SQL / Eloquent' : 'SQL / Eloquent Table'}
                                                            </option>
                                                        </select>
                                                        {selectedField.relation?.target === 'dynamic' && (
                                                            <>
                                                                <input
                                                                    type="text"
                                                                    placeholder="schema_key"
                                                                    value={selectedField.relation.schema_key}
                                                                    onChange={(e) =>
                                                                        updateField(selectedFieldIdx, {
                                                                            relation: {
                                                                                target: 'dynamic',
                                                                                schema_key: e.target.value,
                                                                                title_field:
                                                                                    selectedField.relation?.target === 'dynamic'
                                                                                        ? selectedField.relation.title_field
                                                                                        : 'name',
                                                                            },
                                                                        })
                                                                    }
                                                                    className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                                                />
                                                                <input
                                                                    type="text"
                                                                    placeholder="title_field"
                                                                    value={selectedField.relation.title_field}
                                                                    onChange={(e) =>
                                                                        updateField(selectedFieldIdx, {
                                                                            relation: {
                                                                                target: 'dynamic',
                                                                                schema_key:
                                                                                    selectedField.relation?.target === 'dynamic'
                                                                                        ? selectedField.relation.schema_key
                                                                                        : '',
                                                                                title_field: e.target.value,
                                                                            },
                                                                        })
                                                                    }
                                                                    className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                                                />
                                                            </>
                                                        )}
                                                        {selectedField.relation?.target === 'table' && (
                                                            <>
                                                                <input
                                                                    type="text"
                                                                    placeholder="table"
                                                                    value={selectedField.relation.table}
                                                                    onChange={(e) =>
                                                                        updateField(selectedFieldIdx, {
                                                                            relation: {
                                                                                target: 'table',
                                                                                table: e.target.value,
                                                                                value_column:
                                                                                    selectedField.relation?.target === 'table'
                                                                                        ? selectedField.relation.value_column
                                                                                        : 'id',
                                                                                title_column:
                                                                                    selectedField.relation?.target === 'table'
                                                                                        ? selectedField.relation.title_column
                                                                                        : 'name',
                                                                            },
                                                                        })
                                                                    }
                                                                    className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                                                />
                                                                <input
                                                                    type="text"
                                                                    placeholder="title_column"
                                                                    value={selectedField.relation.title_column}
                                                                    onChange={(e) =>
                                                                        updateField(selectedFieldIdx, {
                                                                            relation: {
                                                                                target: 'table',
                                                                                table:
                                                                                    selectedField.relation?.target === 'table'
                                                                                        ? selectedField.relation.table
                                                                                        : 'users',
                                                                                value_column: 'id',
                                                                                title_column: e.target.value,
                                                                            },
                                                                        })
                                                                    }
                                                                    className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                                                />
                                                            </>
                                                        )}
                                                    </div>
                                                </div>
                                            )}

                                            {/* Computed Expression AST Quick Builder */}
                                            <div className="rounded-lg border border-zinc-200 p-3 dark:border-zinc-800">
                                                <div className="mb-1.5 flex items-center justify-between">
                                                    <span className="text-xs font-semibold text-zinc-600 dark:text-zinc-400">
                                                        {isAr ? 'حقل محسوب (Expression AST آمن)' : 'Computed Field (Safe Expression AST)'}
                                                    </span>
                                                    {selectedField.computed ? (
                                                        <button
                                                            type="button"
                                                            onClick={() => updateField(selectedFieldIdx, { computed: undefined })}
                                                            className="text-xs text-rose-600 hover:underline"
                                                        >
                                                            {isAr ? 'إزالة المعادلة' : 'Clear AST'}
                                                        </button>
                                                    ) : (
                                                        <button
                                                            type="button"
                                                            onClick={() => {
                                                                const otherNames = fields
                                                                    .filter((_, i) => i !== selectedFieldIdx)
                                                                    .map((f) => f.name);
                                                                const ast: ExprNode = {
                                                                    op: 'mul',
                                                                    args: [
                                                                        { op: 'field', name: otherNames[0] ?? 'quantity' },
                                                                        { op: 'field', name: otherNames[1] ?? 'unit_price' },
                                                                    ],
                                                                };
                                                                updateField(selectedFieldIdx, { computed: ast, readOnly: true });
                                                            }}
                                                            className="text-xs text-amber-600 hover:underline"
                                                        >
                                                            + {isAr ? 'إضافة معادلة AST' : 'Attach AST'}
                                                        </button>
                                                    )}
                                                </div>
                                                {selectedField.computed && (
                                                    <textarea
                                                        rows={4}
                                                        value={JSON.stringify(selectedField.computed, null, 2)}
                                                        onChange={(e) => {
                                                            try {
                                                                const parsed = JSON.parse(e.target.value) as ExprNode;
                                                                updateField(selectedFieldIdx, { computed: parsed });
                                                            } catch {
                                                                // Let user finish editing JSON.
                                                            }
                                                        }}
                                                        className="w-full rounded-md border border-zinc-300 bg-zinc-50 p-2 font-mono text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                                    />
                                                )}
                                            </div>
                                        </div>
                                    )}
                                </div>
                            </div>
                        )}

                        {/* Tab: Table Columns */}
                        {tab === 'table' && (
                            <div className="space-y-3 rounded-xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                                <div className="flex items-center justify-between">
                                    <h3 className="text-sm font-semibold">
                                        {isAr ? 'أعمدة الجدول' : 'Table Columns'}
                                    </h3>
                                    <button
                                        type="button"
                                        onClick={syncColumnsFromFields}
                                        className="rounded-lg border border-zinc-300 px-3 py-1.5 text-xs font-medium hover:bg-zinc-50 dark:border-zinc-700 dark:hover:bg-zinc-800"
                                    >
                                        {isAr ? 'مزامنة من حقول النموذج' : 'Sync Columns from Form Fields'}
                                    </button>
                                </div>
                                <div className="space-y-2">
                                    {columns.map((col, idx) => (
                                        <div
                                            key={`${col.name}-${idx}`}
                                            className="grid grid-cols-1 items-center gap-2 rounded-lg border border-zinc-200 p-2.5 sm:grid-cols-5 dark:border-zinc-800"
                                        >
                                            <input
                                                type="text"
                                                value={col.name}
                                                onChange={(e) => {
                                                    const next = columns.map((c, i) =>
                                                        i === idx ? { ...c, name: e.target.value } : c,
                                                    );
                                                    setSchema((prev) => ({
                                                        ...prev,
                                                        table: { ...prev.table, columns: next },
                                                    }));
                                                }}
                                                className="rounded border border-zinc-300 px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                            />
                                            <input
                                                type="text"
                                                value={col.label}
                                                onChange={(e) => {
                                                    const next = columns.map((c, i) =>
                                                        i === idx ? { ...c, label: e.target.value } : c,
                                                    );
                                                    setSchema((prev) => ({
                                                        ...prev,
                                                        table: { ...prev.table, columns: next },
                                                    }));
                                                }}
                                                className="rounded border border-zinc-300 px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                            />
                                            <select
                                                value={col.format.type}
                                                onChange={(e) => {
                                                    const type = e.target.value as (typeof ALLOWED_COLUMN_FORMATS)[number];
                                                    const format: Column['format'] =
                                                        type === 'money'
                                                            ? { type: 'money', currency: 'USD' }
                                                            : type === 'number'
                                                              ? { type: 'number', decimals: 2 }
                                                              : type === 'badge'
                                                                ? { type: 'badge', colors: [] }
                                                                : type === 'image'
                                                                  ? { type: 'image', circular: false, size: 40 }
                                                                  : ({ type } as Column['format']);
                                                    const next = columns.map((c, i) =>
                                                        i === idx ? { ...c, format } : c,
                                                    );
                                                    setSchema((prev) => ({
                                                        ...prev,
                                                        table: { ...prev.table, columns: next },
                                                    }));
                                                }}
                                                className="rounded border border-zinc-300 px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                            >
                                                {ALLOWED_COLUMN_FORMATS.map((fmt) => (
                                                    <option key={fmt} value={fmt}>
                                                        {fmt}
                                                    </option>
                                                ))}
                                            </select>
                                            <label className="flex items-center gap-1.5 text-xs">
                                                <input
                                                    type="checkbox"
                                                    checked={col.searchable}
                                                    onChange={(e) => {
                                                        const next = columns.map((c, i) =>
                                                            i === idx ? { ...c, searchable: e.target.checked } : c,
                                                        );
                                                        setSchema((prev) => ({
                                                            ...prev,
                                                            table: { ...prev.table, columns: next },
                                                        }));
                                                    }}
                                                />
                                                <span>{isAr ? 'قابل للبحث' : 'Searchable'}</span>
                                            </label>
                                            <label className="flex items-center gap-1.5 text-xs">
                                                <input
                                                    type="checkbox"
                                                    checked={col.sortable}
                                                    onChange={(e) => {
                                                        const next = columns.map((c, i) =>
                                                            i === idx ? { ...c, sortable: e.target.checked } : c,
                                                        );
                                                        setSchema((prev) => ({
                                                            ...prev,
                                                            table: { ...prev.table, columns: next },
                                                        }));
                                                    }}
                                                />
                                                <span>{isAr ? 'قابل للفرز' : 'Sortable'}</span>
                                            </label>
                                        </div>
                                    ))}
                                </div>
                            </div>
                        )}

                        {/* Tab: Workflow State Machine */}
                        {tab === 'workflow' && (
                            <div className="space-y-3 rounded-xl border border-zinc-200 bg-white p-4 text-start dark:border-zinc-800 dark:bg-zinc-900">
                                <div className="flex items-center justify-between">
                                    <div>
                                        <h3 className="text-sm font-semibold">
                                            {isAr ? 'آلة حالات سير العمل (Workflows)' : 'Declarative Workflow State Machine'}
                                        </h3>
                                        <p className="text-xs text-zinc-500">
                                            {isAr
                                                ? 'كل انتقال يتحول تلقائياً إلى زر Action ويتم التحقق منه على السيرفر.'
                                                : 'Each transition renders as a record action and is enforced strictly on the server.'}
                                        </p>
                                    </div>
                                    <button
                                        type="button"
                                        onClick={addTransition}
                                        className="rounded-md bg-amber-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-amber-700"
                                    >
                                        + {isAr ? 'إضافة انتقال' : 'Add Transition'}
                                    </button>
                                </div>

                                {schema.workflows && (
                                    <div className="space-y-3">
                                        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                                            <label className="text-xs">
                                                <span className="font-medium text-zinc-600 dark:text-zinc-400">
                                                    {isAr ? 'حقل الحالة' : 'State Field'}
                                                </span>
                                                <input
                                                    type="text"
                                                    value={schema.workflows.field}
                                                    onChange={(e) =>
                                                        setSchema((prev) => ({
                                                            ...prev,
                                                            workflows: prev.workflows
                                                                ? { ...prev.workflows, field: e.target.value }
                                                                : undefined,
                                                        }))
                                                    }
                                                    className="mt-1 w-full rounded-lg border border-zinc-300 px-2.5 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-950"
                                                />
                                            </label>
                                            <label className="text-xs">
                                                <span className="font-medium text-zinc-600 dark:text-zinc-400">
                                                    {isAr ? 'الحالة الابتدائية' : 'Initial State'}
                                                </span>
                                                <input
                                                    type="text"
                                                    value={schema.workflows.initial ?? ''}
                                                    onChange={(e) =>
                                                        setSchema((prev) => ({
                                                            ...prev,
                                                            workflows: prev.workflows
                                                                ? { ...prev.workflows, initial: e.target.value }
                                                                : undefined,
                                                        }))
                                                    }
                                                    className="mt-1 w-full rounded-lg border border-zinc-300 px-2.5 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-950"
                                                />
                                            </label>
                                        </div>

                                        {schema.workflows.transitions.map((tr, idx) => (
                                            <div
                                                key={idx}
                                                className="grid grid-cols-1 gap-2 rounded-lg border border-zinc-200 p-2.5 sm:grid-cols-4 dark:border-zinc-800"
                                            >
                                                <input
                                                    type="text"
                                                    placeholder="name"
                                                    value={tr.name}
                                                    onChange={(e) =>
                                                        setSchema((prev) => ({
                                                            ...prev,
                                                            workflows: prev.workflows
                                                                ? {
                                                                      ...prev.workflows,
                                                                      transitions: prev.workflows.transitions.map((tItem, i) =>
                                                                          i === idx ? { ...tItem, name: e.target.value } : tItem,
                                                                      ),
                                                                  }
                                                                : undefined,
                                                        }))
                                                    }
                                                    className="rounded border border-zinc-300 px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                                />
                                                <input
                                                    type="text"
                                                    placeholder="label"
                                                    value={tr.label}
                                                    onChange={(e) =>
                                                        setSchema((prev) => ({
                                                            ...prev,
                                                            workflows: prev.workflows
                                                                ? {
                                                                      ...prev.workflows,
                                                                      transitions: prev.workflows.transitions.map((tItem, i) =>
                                                                          i === idx ? { ...tItem, label: e.target.value } : tItem,
                                                                      ),
                                                                  }
                                                                : undefined,
                                                        }))
                                                    }
                                                    className="rounded border border-zinc-300 px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                                />
                                                <input
                                                    type="text"
                                                    placeholder="from (comma separated)"
                                                    value={tr.from.join(',')}
                                                    onChange={(e) =>
                                                        setSchema((prev) => ({
                                                            ...prev,
                                                            workflows: prev.workflows
                                                                ? {
                                                                      ...prev.workflows,
                                                                      transitions: prev.workflows.transitions.map((tItem, i) =>
                                                                          i === idx
                                                                              ? {
                                                                                    ...tItem,
                                                                                    from: e.target.value
                                                                                        .split(',')
                                                                                        .map((s) => s.trim())
                                                                                        .filter(Boolean),
                                                                                }
                                                                              : tItem,
                                                                      ),
                                                                  }
                                                                : undefined,
                                                        }))
                                                    }
                                                    className="rounded border border-zinc-300 px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                                />
                                                <input
                                                    type="text"
                                                    placeholder="to state"
                                                    value={tr.to}
                                                    onChange={(e) =>
                                                        setSchema((prev) => ({
                                                            ...prev,
                                                            workflows: prev.workflows
                                                                ? {
                                                                      ...prev.workflows,
                                                                      transitions: prev.workflows.transitions.map((tItem, i) =>
                                                                          i === idx ? { ...tItem, to: e.target.value } : tItem,
                                                                      ),
                                                                  }
                                                                : undefined,
                                                        }))
                                                    }
                                                    className="rounded border border-zinc-300 px-2 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                                                />
                                            </div>
                                        ))}
                                    </div>
                                )}
                            </div>
                        )}

                        {/* Tab: Live Sandbox Preview */}
                        {tab === 'preview' && (
                            <div className="space-y-4 rounded-xl border border-zinc-200 bg-white p-4 text-start dark:border-zinc-800 dark:bg-zinc-900">
                                <div className="flex items-center justify-between">
                                    <h3 className="text-sm font-semibold">
                                        {isAr ? 'معاينة حيّة (visibleWhen + computed AST)' : 'Live Sandbox Preview'}
                                    </h3>
                                    <button
                                        type="button"
                                        disabled={busy}
                                        onClick={() => void runServerPreview()}
                                        className="rounded-lg bg-zinc-900 px-3 py-1.5 text-xs font-medium text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900"
                                    >
                                        {isAr ? 'اختبار التحقق على السيرفر' : 'Run Server Dry-Run'}
                                    </button>
                                </div>
                                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                                    {fields
                                        .filter((f) => shows(f, computedPreview))
                                        .map((field) => (
                                            <label key={field.name} className="block text-xs">
                                                <span className="font-medium text-zinc-700 dark:text-zinc-300">
                                                    {field.label}
                                                    {field.required ? ' *' : ''}
                                                    {field.computed ? ' (computed)' : ''}
                                                </span>
                                                <input
                                                    type={field.kind === 'number' ? 'number' : 'text'}
                                                    readOnly={Boolean(field.computed || field.readOnly)}
                                                    value={String(computedPreview[field.name] ?? '')}
                                                    onChange={(e) =>
                                                        setPreviewValues((prev) => ({
                                                            ...prev,
                                                            [field.name]:
                                                                field.kind === 'number'
                                                                    ? Number(e.target.value)
                                                                    : e.target.value,
                                                        }))
                                                    }
                                                    className="mt-1 w-full rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-sm read-only:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-950 dark:read-only:bg-zinc-800"
                                                />
                                            </label>
                                        ))}
                                </div>

                                {schema.workflows && (
                                    <div className="flex flex-wrap items-center gap-2 border-t border-zinc-100 pt-3 dark:border-zinc-800">
                                        <span className="text-xs text-zinc-500">
                                            {isAr ? 'انتقالات سير العمل المتاحة:' : 'Available Workflow Actions:'}
                                        </span>
                                        {availableTransitions(schema.workflows, computedPreview).map((tr) => (
                                            <button
                                                key={tr.name}
                                                type="button"
                                                onClick={() =>
                                                    setPreviewValues((prev) => ({
                                                        ...prev,
                                                        [schema.workflows!.field]: tr.to,
                                                    }))
                                                }
                                                className="rounded-md bg-amber-100 px-2.5 py-1 text-xs font-medium text-amber-900 hover:bg-amber-200 dark:bg-amber-950 dark:text-amber-200"
                                            >
                                                {tr.label} → {tr.to}
                                            </button>
                                        ))}
                                    </div>
                                )}

                                {serverPreview && (
                                    <pre className="overflow-x-auto rounded-lg bg-zinc-950 p-3 font-mono text-xs text-emerald-300">
                                        {serverPreview}
                                    </pre>
                                )}
                            </div>
                        )}

                        {/* Tab: Canonical JSON */}
                        {tab === 'json' && (
                            <div className="rounded-xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                                <pre className="max-h-[32rem] overflow-auto rounded-lg bg-zinc-950 p-4 font-mono text-xs text-zinc-100">
                                    {JSON.stringify(schema, null, 2)}
                                </pre>
                            </div>
                        )}
                    </section>
                </div>
            </div>
        </Layout>
    );
}
