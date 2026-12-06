import { router, useForm } from '@inertiajs/react';
import { type FormEvent, useEffect, useRef, useState } from 'react';

import type { Field, FormSchema, ListQuery, Paginator, RecordData, RelationGroupSchema, RelationManagerSchema } from '../types';
import { Button } from './Button';
import { Combobox } from './combobox';
import { countActive, FilterPanel } from './filters';
import { shows, withDependentsCleared, withOptionsFor } from './conditions';
import { alignment, CellValue, cellTooltip, get, pageLabel } from './format';
import { FieldInput } from './fields';
import { Emphasis, useLanguage, useT } from './i18n';
import { Icon } from './Icon';
import { useKeys } from './keys';
import { ConfirmModal, useModal } from './Modal';
import { Components } from './Schema';
import { useWizard, WizardContext } from './wizard';
import { type FormEndpoint, FormContext, withoutFiles } from './endpoint';
import { LiveContext, useLive } from './live';

type FormValue = string | number | boolean | null | string[] | number[] | Record<string, string>[] | Record<string, string>;

type Listing = { records: Paginator; query: ListQuery };

type Editing = { key: unknown; values: RecordData } | 'new';

type ManagerTab = { key: string; label: string; icon: string | null; managers: RelationManagerSchema[] };

/** Each relation manager's tab, with a group's managers sharing one, where the group's first one is. */
function tabsOf(managers: RelationManagerSchema[], groups: RelationGroupSchema[]): ManagerTab[] {
    const tabs: ManagerTab[] = [];
    for (const manager of managers) {
        const group = groups.find((candidate) => candidate.managers.includes(manager.name));
        if (!group) {
            tabs.push({ key: manager.name, label: manager.title, icon: null, managers: [manager] });
            continue;
        }
        const key = `group:${group.label}`;
        const tab = tabs.find((candidate) => candidate.key === key);
        if (tab) {
            tab.managers.push(manager);
        } else {
            tabs.push({ key, label: group.label, icon: group.icon, managers: [manager] });
        }
    }
    // A group's managers in the order the group names them.
    for (const tab of tabs) {
        const group = groups.find((candidate) => `group:${candidate.label}` === tab.key);
        if (group) tab.managers.sort((a, b) => group.managers.indexOf(a.name) - group.managers.indexOf(b.name));
    }
    return tabs;
}

/**
 * The owner record's relation managers, below its form or infolist: tabs when there's more than
 * one, or a relation group, whose managers share one tab.
 */
export function RelationManagers({ managers, groups = [], readOnly = false }: { managers?: RelationManagerSchema[]; groups?: RelationGroupSchema[]; readOnly?: boolean }) {
    const t = useT();
    const [active, setActive] = useState(0);
    if (!managers?.length) return null;
    const tabs = tabsOf(managers, groups);
    const tab = tabs[Math.min(active, tabs.length - 1)];
    const showTabs = tabs.length > 1 || tab.managers.length > 1;

    return (
        <section className="mt-8 space-y-4">
            {showTabs && (
                <div role="tablist" className="flex gap-1 overflow-x-auto rounded-xl bg-surface p-1 shadow-sm ring-1 ring-gray-950/5">
                    {tabs.map((candidate, index) => (
                        <button
                            key={candidate.key}
                            type="button"
                            role="tab"
                            aria-selected={candidate === tab}
                            onClick={() => setActive(index)}
                            className={`flex items-center gap-2 rounded-lg px-3 py-2 text-sm font-medium whitespace-nowrap ${candidate === tab ? 'bg-gray-100 text-(--polypanel-primary-600)' : 'text-gray-500 hover:text-gray-700'}`}
                        >
                            {candidate.icon && <Icon name={candidate.icon} className="size-4" />}
                            {t(candidate.label)}
                        </button>
                    ))}
                </div>
            )}
            <div role={showTabs ? 'tabpanel' : undefined} className="space-y-6">
                {tab.managers.map((manager) => (
                    <RelationManager key={manager.name} manager={manager} readOnly={readOnly} />
                ))}
            </div>
        </section>
    );
}

/** One relation manager's table, with its create, edit, attach, and delete forms. */
export function RelationManager({ manager, readOnly }: { manager: RelationManagerSchema; readOnly: boolean }) {
    const t = useT();
    const { locale } = useLanguage();
    const lower = (text: string) => (locale === 'en' ? text.toLowerCase() : text);
    const table = manager.table;
    const label = t(manager.label);
    const title = t(manager.title);

    const [query, setQuery] = useState<ListQuery>({ search: '', sort: '', direction: 'asc', perPage: 0, filters: {} });
    const [page, setPage] = useState(1);
    const [listing, setListing] = useState<Listing | null>(null);
    const [version, setVersion] = useState(0);
    const [search, setSearch] = useState('');
    const [filtersOpen, setFiltersOpen] = useState(false);
    const [editing, setEditing] = useState<Editing | null>(null);
    const [pendingDelete, setPendingDelete] = useState<RecordData | null>(null);
    const [deleting, setDeleting] = useState(false);
    const [attaching, setAttaching] = useState(false);
    const [pendingDetach, setPendingDetach] = useState<RecordData | null>(null);
    const [associating, setAssociating] = useState(false);
    /** Records to dissociate: one row's, or the selected rows'. */
    const [pendingDissociate, setPendingDissociate] = useState<RecordData[] | null>(null);
    const [selected, setSelected] = useState<unknown[]>([]);
    const firstRender = useRef(true);

    const reload = () => setVersion((current) => current + 1);

    useEffect(() => {
        const params = new URLSearchParams();
        if (query.search) params.set('search', query.search);
        if (query.sort) params.set('sort', query.sort);
        if (query.sort) params.set('direction', query.direction);
        if (query.perPage) params.set('per_page', String(query.perPage));
        if (page > 1) params.set('page', String(page));
        for (const [name, value] of Object.entries(query.filters)) if (value) params.set(`filters[${name}]`, value);
        const controller = new AbortController();
        fetch(`${manager.url}?${params.toString()}`, { headers: { Accept: 'application/json' }, credentials: 'same-origin', signal: controller.signal })
            .then((response) => (response.ok ? (response.json() as Promise<Listing>) : null))
            .then((body) => {
                if (!body) return;
                // A page past the end after a delete: go back to the last one.
                if (body.records.data.length === 0 && body.records.current_page > 1) setPage(body.records.last_page);
                setListing(body);
            })
            .catch(() => {});
        return () => controller.abort();
    }, [manager.url, query, page, version]);

    useEffect(() => {
        if (firstRender.current) {
            firstRender.current = false;
            return;
        }
        const timer = setTimeout(() => {
            setPage(1);
            setQuery((current) => ({ ...current, search }));
        }, 350);
        return () => clearTimeout(timer);
    }, [search]);

    const shown = listing?.query ?? query;
    const records = listing?.records;
    const activeFilters = countActive(table.filters, query.filters);
    const key = manager.primaryKey;

    function sortBy(name: string) {
        const direction = shown.sort === name && shown.direction === 'asc' ? 'desc' : 'asc';
        setQuery((current) => ({ ...current, sort: name, direction }));
    }

    function edit(record: RecordData) {
        fetch(`${manager.url}/${String(record[key])}`, { headers: { Accept: 'application/json' }, credentials: 'same-origin' })
            .then((response) => (response.ok ? (response.json() as Promise<{ record: RecordData }>) : null))
            .then((body) => body && setEditing({ key: record[key], values: body.record }))
            .catch(() => {});
    }

    function confirmDelete() {
        if (!pendingDelete) return;
        setDeleting(true);
        router.delete(`${manager.url}/${String(pendingDelete[key])}`, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: reload,
            onFinish: () => {
                setDeleting(false);
                setPendingDelete(null);
            },
        });
    }

    function confirmDissociate() {
        if (!pendingDissociate) return;
        setDeleting(true);
        router.post(
            `${manager.url}/dissociate`,
            { records: pendingDissociate.map((record) => record[key]) as never[] },
            {
                preserveScroll: true,
                preserveState: true,
                onSuccess: () => {
                    setSelected([]);
                    reload();
                },
                onFinish: () => {
                    setDeleting(false);
                    setPendingDissociate(null);
                },
            },
        );
    }

    function confirmDetach() {
        if (!pendingDetach) return;
        setDeleting(true);
        router.post(
            `${manager.url}/detach`,
            { records: [pendingDetach[key]] as never[] },
            {
                preserveScroll: true,
                preserveState: true,
                onSuccess: reload,
                onFinish: () => {
                    setDeleting(false);
                    setPendingDetach(null);
                },
            },
        );
    }

    // Rows that can be dissociated have a checkbox, to dissociate several at once.
    const dissociable = (record: RecordData) => Boolean((record._can as { dissociate?: boolean } | undefined)?.dissociate);
    const selectable = !readOnly && Boolean(records?.data.some(dissociable));
    const selectedRecords = records?.data.filter((record) => selected.includes(record[key])) ?? [];
    const allSelected = selectable && records!.data.filter(dissociable).every((record) => selected.includes(record[key]));

    const recordTitle = (record: RecordData) => String(get(record, table.columns[0]?.name ?? key) ?? record[key]);

    return (
        <div className="overflow-hidden rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-gray-200 px-4 py-3">
                <h2 className="text-base font-semibold text-gray-950">{title}</h2>
                <div className="relative flex items-center gap-2">
                    {table.searchable && (
                        <label className="relative">
                            <span className="sr-only">{t('Search')}</span>
                            <Icon name="magnifying-glass" className="pointer-events-none absolute top-2.5 start-3 size-4 text-gray-400" />
                            <input
                                type="search"
                                value={search}
                                onChange={(event) => setSearch(event.target.value)}
                                placeholder={t('Search')}
                                className="w-56 rounded-lg border-0 py-2 pe-3 ps-9 text-sm ring-1 ring-gray-300 ring-inset focus:ring-2 focus:ring-(--polypanel-primary-600)"
                            />
                        </label>
                    )}
                    {table.filters.length > 0 && (
                        <button type="button" onClick={() => setFiltersOpen(!filtersOpen)} className="relative rounded-lg p-2 text-gray-500 hover:bg-gray-100">
                            <span className="sr-only">{t('Filters')}</span>
                            <Icon name="funnel" />
                            {activeFilters > 0 && (
                                <span className="absolute -top-1 -end-1 grid size-4 place-items-center rounded-full bg-(--polypanel-primary-600) text-[10px] font-bold text-white">{activeFilters}</span>
                            )}
                        </button>
                    )}
                    {selectedRecords.length > 0 && (
                        <Button variant="secondary" icon="x-mark" onClick={() => setPendingDissociate(selectedRecords)}>
                            {t('Dissociate selected (:count)', { count: selectedRecords.length })}
                        </Button>
                    )}
                    {manager.canAssociate && !readOnly && (
                        <Button variant="secondary" icon="link" onClick={() => setAssociating(true)}>
                            {t('Associate')}
                        </Button>
                    )}
                    {manager.canAttach && !readOnly && (
                        <Button variant="secondary" icon="link" onClick={() => setAttaching(true)}>
                            {t('Attach')}
                        </Button>
                    )}
                    {manager.canCreate && !readOnly && (
                        <Button icon="plus" onClick={() => setEditing('new')}>
                            {t('New :label', { label: lower(label) })}
                        </Button>
                    )}
                    {filtersOpen && (
                        <FilterPanel
                            filters={table.filters}
                            values={query.filters}
                            onChange={(filters) => {
                                setPage(1);
                                setQuery((current) => ({ ...current, filters }));
                            }}
                            onReset={() => {
                                setPage(1);
                                setQuery((current) => ({ ...current, filters: {} }));
                            }}
                        />
                    )}
                </div>
            </div>

            <div className="overflow-x-auto">
                <table className="min-w-full divide-y divide-gray-200 text-sm">
                    <thead className="bg-gray-50">
                        <tr>
                            {selectable && (
                                <th scope="col" className="w-10 px-4 py-3">
                                    <input
                                        type="checkbox"
                                        aria-label={t('Select all')}
                                        checked={allSelected}
                                        onChange={() => setSelected(allSelected ? [] : records!.data.filter(dissociable).map((record) => record[key]))}
                                        className="size-4 rounded border-gray-300 text-(--polypanel-primary-600)"
                                    />
                                </th>
                            )}
                            {table.columns.map((column) => (
                                <th key={column.name} scope="col" className={`px-4 py-3 font-semibold whitespace-nowrap text-gray-950 ${alignment(column).text}`}>
                                    {column.sortable ? (
                                        <button type="button" onClick={() => sortBy(column.name)} className="group inline-flex items-center gap-1">
                                            {t(column.label)}
                                            <Icon
                                                name={shown.sort === column.name ? (shown.direction === 'asc' ? 'chevron-up' : 'chevron-down') : 'chevron-up-down'}
                                                className={`size-4 ${shown.sort === column.name ? 'text-gray-900' : 'text-gray-400 group-hover:text-gray-600'}`}
                                            />
                                        </button>
                                    ) : (
                                        t(column.label)
                                    )}
                                </th>
                            ))}
                            {!readOnly && (
                                <th className="px-4 py-3">
                                    <span className="sr-only">{t('Actions')}</span>
                                </th>
                            )}
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-gray-200">
                        {records && records.data.length === 0 && (
                            <tr>
                                <td colSpan={table.columns.length + (selectable ? 2 : 1)} className="px-4 py-12 text-center">
                                    <Icon name="x-mark" className="mx-auto size-8 rounded-full bg-gray-100 p-1.5 text-gray-500" />
                                    <p className="mt-3 font-semibold text-gray-950">{t('No :label', { label: lower(title) })}</p>
                                    {(query.search || activeFilters > 0) && <p className="mt-1 text-gray-500">{t('Try changing your search or filters.')}</p>}
                                </td>
                            </tr>
                        )}
                        {records?.data.map((record) => {
                            const can = (record._can as { edit: boolean; delete: boolean; detach?: boolean; dissociate?: boolean } | undefined) ?? { edit: false, delete: false };
                            return (
                                <tr key={String(record[key])} className="hover:bg-gray-50">
                                    {selectable && (
                                        <td className="w-10 px-4 py-3">
                                            {can.dissociate && (
                                                <input
                                                    type="checkbox"
                                                    aria-label={t('Select :title', { title: recordTitle(record) })}
                                                    checked={selected.includes(record[key])}
                                                    onChange={() => setSelected((current) => (current.includes(record[key]) ? current.filter((value) => value !== record[key]) : [...current, record[key]]))}
                                                    className="size-4 rounded border-gray-300 text-(--polypanel-primary-600)"
                                                />
                                            )}
                                        </td>
                                    )}
                                    {table.columns.map((column) => (
                                        <td key={column.name} title={cellTooltip(column, get(record, column.name), t)} className={`px-4 py-3 whitespace-nowrap text-gray-700 ${alignment(column).text}`}>
                                            <div className={`text-gray-950 ${alignment(column).flex}`}>
                                                <CellValue column={column} value={get(record, column.name)} record={record} />
                                            </div>
                                            {column.description && <div className="text-xs text-gray-500">{String(get(record, column.description) ?? '')}</div>}
                                        </td>
                                    ))}
                                    {!readOnly && (
                                        <td className="px-4 py-3 text-end whitespace-nowrap">
                                            <div className="inline-flex items-center gap-3">
                                                {can.edit && (
                                                    <button type="button" onClick={() => edit(record)} className="inline-flex items-center gap-1 font-medium text-(--polypanel-primary-600) hover:text-(--polypanel-primary-500)">
                                                        <Icon name="pencil-square" className="size-4" />
                                                        {t('Edit')}
                                                        <span className="sr-only">{recordTitle(record)}</span>
                                                    </button>
                                                )}
                                                {can.detach && (
                                                    <button type="button" onClick={() => setPendingDetach(record)} className="inline-flex items-center gap-1 font-medium text-gray-600 hover:text-gray-900">
                                                        <Icon name="x-mark" className="size-4" />
                                                        {t('Detach')}
                                                        <span className="sr-only">{recordTitle(record)}</span>
                                                    </button>
                                                )}
                                                {can.dissociate && (
                                                    <button type="button" onClick={() => setPendingDissociate([record])} className="inline-flex items-center gap-1 font-medium text-gray-600 hover:text-gray-900">
                                                        <Icon name="x-mark" className="size-4" />
                                                        {t('Dissociate')}
                                                        <span className="sr-only">{recordTitle(record)}</span>
                                                    </button>
                                                )}
                                                {can.delete && (
                                                    <button type="button" onClick={() => setPendingDelete(record)} className="inline-flex items-center gap-1 font-medium text-rose-600 hover:text-rose-500">
                                                        <Icon name="trash" className="size-4" />
                                                        {t('Delete')}
                                                        <span className="sr-only">{recordTitle(record)}</span>
                                                    </button>
                                                )}
                                            </div>
                                        </td>
                                    )}
                                </tr>
                            );
                        })}
                    </tbody>
                </table>
            </div>

            {records && records.total > 0 && (
                <div className="flex flex-wrap items-center justify-between gap-3 border-t border-gray-200 px-4 py-3 text-sm text-gray-700">
                    <p>{t('Showing :from to :to of :total results', { from: records.from ?? 0, to: records.to ?? 0, total: records.total })}</p>
                    {records.last_page > 1 && (
                        <nav className="isolate inline-flex -space-x-px rounded-lg shadow-sm">
                            {records.links.map((link, index) => (
                                <button
                                    key={`${link.label}-${index}`}
                                    type="button"
                                    disabled={!link.url || link.active}
                                    onClick={() => link.page && setPage(link.page)}
                                    className={`px-3 py-1.5 ring-1 ring-gray-300 ring-inset first:rounded-s-lg last:rounded-e-lg disabled:cursor-default ${
                                        link.active ? 'z-10 bg-(--polypanel-primary-600) text-white ring-(--polypanel-primary-600)' : 'bg-surface hover:bg-gray-50 disabled:text-gray-400'
                                    }`}
                                >
                                    {pageLabel(link.label, t)}
                                </button>
                            ))}
                        </nav>
                    )}
                </div>
            )}

            {editing && (
                <RelatedForm
                    schema={editing === 'new' ? manager.form : manager.editForm}
                    values={editing === 'new' ? manager.defaults : editing.values}
                    heading={t(editing === 'new' ? 'New :label' : 'Edit :label', { label: lower(label) })}
                    submitLabel={t(editing === 'new' ? 'Create' : 'Save changes')}
                    action={editing === 'new' ? manager.url : `${manager.url}/${String(editing.key)}`}
                    method={editing === 'new' ? 'post' : 'put'}
                    endpoint={{ url: manager.url, record: editing === 'new' ? undefined : editing.key }}
                    onClose={() => setEditing(null)}
                    onSaved={() => {
                        setEditing(null);
                        reload();
                    }}
                />
            )}

            {attaching && (
                <AttachModal
                    url={manager.url}
                    heading={t('Attach :label', { label: lower(title) })}
                    label={title}
                    onClose={() => setAttaching(false)}
                    onAttached={() => {
                        setAttaching(false);
                        reload();
                    }}
                />
            )}

            {associating && (
                <AttachModal
                    url={manager.url}
                    action="associate"
                    heading={t('Associate :label', { label: lower(title) })}
                    label={title}
                    onClose={() => setAssociating(false)}
                    onAttached={() => {
                        setAssociating(false);
                        reload();
                    }}
                />
            )}

            {pendingDissociate && (
                <ConfirmModal
                    title={t('Dissociate :label', { label: lower(pendingDissociate.length === 1 ? label : title) })}
                    confirmLabel={t('Dissociate')}
                    processing={deleting}
                    onConfirm={confirmDissociate}
                    onCancel={() => setPendingDissociate(null)}
                >
                    {pendingDissociate.length === 1 ? (
                        <Emphasis text={t('Dissociate :name? The record itself is kept.')} name={recordTitle(pendingDissociate[0])} />
                    ) : (
                        t('Dissociate :count records? The records themselves are kept.', { count: pendingDissociate.length })
                    )}
                </ConfirmModal>
            )}

            {pendingDetach && (
                <ConfirmModal title={t('Detach :label', { label: lower(label) })} confirmLabel={t('Detach')} processing={deleting} onConfirm={confirmDetach} onCancel={() => setPendingDetach(null)}>
                    <Emphasis text={t('Detach :name? The record itself is kept.')} name={recordTitle(pendingDetach)} />
                </ConfirmModal>
            )}

            {pendingDelete && (
                <ConfirmModal title={t('Delete :label', { label: lower(label) })} confirmLabel={t('Delete')} processing={deleting} onConfirm={confirmDelete} onCancel={() => setPendingDelete(null)}>
                    <Emphasis text={t("Are you sure you want to delete :name? This can't be undone.")} name={recordTitle(pendingDelete)} />
                </ConfirmModal>
            )}
        </div>
    );
}

type FormProps = {
    schema: FormSchema;
    values: RecordData;
    heading: string;
    submitLabel: string;
    action: string;
    method: 'post' | 'put';
    /** Where upload fields and selects reach the server, and the related record's key when editing. */
    endpoint: FormEndpoint;
    onClose: () => void;
    onSaved: () => void;
};

/** The modal form that creates or edits a related record. */
function RelatedForm({ schema, values, heading, submitLabel, action, method, endpoint, onClose, onSaved }: FormProps) {
    const t = useT();
    const layer = useModal(onClose);
    const element = useRef<HTMLFormElement>(null);
    useKeys(['mod+s'], () => element.current?.requestSubmit(), layer);
    const [initial, files] = withoutFiles(values);
    const form = useForm<Record<string, FormValue>>(initial as Record<string, FormValue>);
    const latest = useRef(form.data);
    latest.current = form.data;
    const errors = form.errors as Record<string, string | undefined>;
    const live = useLive({
        url: `${endpoint.url}/form-state`,
        data: () => latest.current,
        apply: (changes) => {
            latest.current = { ...latest.current, ...(changes as Record<string, FormValue>) };
            form.setData(latest.current);
        },
        extra: { record: endpoint.record ?? null },
    });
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

    function submit(event: FormEvent) {
        if (wizard.advance(event)) return;
        event.preventDefault();
        form.submit(method, action, { preserveScroll: true, preserveState: true, onSuccess: onSaved });
    }

    return (
        <div className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto p-4 sm:items-center" role="dialog" aria-modal="true" aria-labelledby="polypanel-relation-heading">
            <div className="fixed inset-0 bg-black/50" onClick={onClose} />
            <form ref={element} onSubmit={submit} noValidate className="relative w-full max-w-2xl rounded-2xl bg-surface p-6 shadow-xl">
                <h3 id="polypanel-relation-heading" className="text-base font-semibold text-gray-950">
                    {heading}
                </h3>
                <div className="mt-5">
                    <FormContext.Provider value={{ ...endpoint, files }}>
                        <LiveContext.Provider value={live}>
                            <WizardContext.Provider value={wizard.control}>
                                <Components
                                    fields={schema.fields}
                                    columns={schema.columns}
                                    errors={errors}
                                    visible={(field) => shows(field, form.data)}
                                    render={(field) => (
                                        <FieldInput
                                            field={withOptionsFor(field, form.data)}
                                            idPrefix="related"
                                            value={form.data[field.name]}
                                            error={errors[field.name]}
                                            errors={errors}
                                            onChange={(value) => {
                                                latest.current = withDependentsCleared(schema.fields, { ...latest.current, [field.name]: value as FormValue }, field.name) as Record<string, FormValue>;
                                                form.setData(latest.current);
                                            }}
                                        />
                                    )}
                                />
                            </WizardContext.Provider>
                        </LiveContext.Provider>
                    </FormContext.Provider>
                </div>
                <div className="mt-6 flex justify-end gap-3">
                    <Button variant="secondary" onClick={onClose}>
                        {t('Cancel')}
                    </Button>
                    {wizard.showSubmit && (
                        <Button type="submit" disabled={form.processing}>
                            {form.processing ? t('Saving…') : submitLabel}
                        </Button>
                    )}
                </div>
            </form>
        </div>
    );
}

type AttachProps = { url: string; action?: 'attach' | 'associate'; heading: string; label: string; onClose: () => void; onAttached: () => void };

/**
 * A modal that searches the records not attached yet (or, to associate, that belong to no owner),
 * and attaches or associates the chosen ones.
 */
function AttachModal({ url, action = 'attach', heading, label, onClose, onAttached }: AttachProps) {
    const t = useT();
    useModal(onClose);
    const [chosen, setChosen] = useState<string[]>([]);
    const [error, setError] = useState<string | undefined>();
    const [processing, setProcessing] = useState(false);
    const field: Field = {
        name: 'records',
        kind: 'select',
        label,
        required: true,
        numericOptions: false,
        columnSpan: 1,
        disabled: false,
        collapsible: false,
        collapsed: false,
        inline: false,
        searchable: true,
        multiple: true,
        remote: true,
        placeholder: 'Search…',
    };

    function submit(event: FormEvent) {
        event.preventDefault();
        setProcessing(true);
        router.post(`${url}/${action}`, { records: chosen } as never, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: onAttached,
            onError: (errors) => setError(errors.records),
            onFinish: () => setProcessing(false),
        });
    }

    return (
        <div className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto p-4 sm:items-center" role="dialog" aria-modal="true" aria-labelledby="polypanel-attach-heading">
            <div className="fixed inset-0 bg-black/50" onClick={onClose} />
            <form onSubmit={submit} noValidate className="relative w-full max-w-lg rounded-2xl bg-surface p-6 shadow-xl">
                <h3 id="polypanel-attach-heading" className="text-base font-semibold text-gray-950">
                    {heading}
                </h3>
                <div className="mt-5">
                    <label htmlFor="attach-records" className="mb-2 block text-sm font-medium text-gray-950">
                        {label}
                    </label>
                    <Combobox
                        id="attach-records"
                        field={field}
                        value={chosen}
                        url={`${url}/attachable`}
                        invalid={Boolean(error)}
                        describedBy={error ? 'attach-records-error' : undefined}
                        onChange={(value) => setChosen(Array.isArray(value) ? value.map(String) : [])}
                    />
                    {error && (
                        <p id="attach-records-error" className="mt-2 text-sm text-rose-600">
                            {error}
                        </p>
                    )}
                </div>
                <div className="mt-6 flex justify-end gap-3">
                    <Button variant="secondary" onClick={onClose}>
                        {t('Cancel')}
                    </Button>
                    <Button type="submit" disabled={processing || chosen.length === 0}>
                        {t(action === 'attach' ? 'Attach' : 'Associate')}
                    </Button>
                </div>
            </form>
        </div>
    );
}
