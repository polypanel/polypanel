import { router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import type { Importer, ImporterColumn } from '../types';
import { Button } from './Button';
import { inputClasses } from './fields';
import { useT } from './i18n';
import { Icon } from './Icon';
import { FormDialog } from './Modal';

/** Read CSV text into rows of fields, leaving out blank lines, as the server does. */
export function parseCsv(text: string): string[][] {
    const rows: string[][] = [];
    let row: string[] = [];
    let field = '';
    let quoted = false;
    const source = text.startsWith('﻿') ? text.slice(1) : text;
    for (let index = 0; index < source.length; index++) {
        const character = source[index];
        if (quoted) {
            if (character === '"' && source[index + 1] === '"') {
                field += '"';
                index++;
            } else if (character === '"') {
                quoted = false;
            } else {
                field += character;
            }
        } else if (character === '"' && field === '') {
            quoted = true;
        } else if (character === ',') {
            row.push(field);
            field = '';
        } else if (character === '\r' && source[index + 1] === '\n') {
            continue;
        } else if (character === '\n' || character === '\r') {
            row.push(field);
            rows.push(row);
            row = [];
            field = '';
        } else {
            field += character;
        }
    }
    if (field !== '' || row.length > 0) {
        row.push(field);
        rows.push(row);
    }
    return rows.filter((fields) => fields.some((value) => value.trim() !== ''));
}

const normalize = (text: string) => text.toLowerCase().replace(/[\s_.-]+/g, '');

/** The file's header each column most likely is: its name, its label, or one of its guesses. */
function guess(columns: ImporterColumn[], headers: string[], translate: (text: string) => string): Record<string, string> {
    const chosen: Record<string, string> = {};
    for (const column of columns) {
        const names = [column.name, column.label, translate(column.label), ...column.guesses].map(normalize);
        const header = headers.find((header) => names.includes(normalize(header)));
        if (header !== undefined) chosen[column.name] = header.trim();
    }
    return chosen;
}

type Props = {
    importer: Importer;
    /** The resource's URL. */
    url: string;
    /** The resource's plural label. */
    label: string;
};

/** The list page's Import button, and its dialog: a CSV file, then a column of it for each field. */
export function ImportButton({ importer, url, label }: Props) {
    const t = useT();
    const [open, setOpen] = useState(false);
    return (
        <>
            <Button variant="secondary" icon="arrow-up-tray" onClick={() => setOpen(true)}>
                {t('Import')}
            </Button>
            {open && <ImportDialog importer={importer} url={url} label={label} onClose={() => setOpen(false)} />}
        </>
    );
}

function ImportDialog({ importer, url, label, onClose }: Props & { onClose: () => void }) {
    const t = useT();
    const [file, setFile] = useState<File | null>(null);
    const [headers, setHeaders] = useState<string[]>([]);
    const [rows, setRows] = useState(0);
    const [columns, setColumns] = useState<Record<string, string>>({});
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [processing, setProcessing] = useState(false);

    async function choose(chosen: File | null) {
        setFile(chosen);
        setErrors({});
        setHeaders([]);
        setColumns({});
        if (!chosen) return;
        try {
            const [header = [], ...records] = parseCsv(await chosen.text());
            const names = header.map((name) => name.trim()).filter((name) => name !== '');
            setHeaders(names);
            setRows(records.length);
            setColumns(guess(importer.columns, names, t));
        } catch {
            setErrors({ file: t("The file couldn't be read.") });
        }
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        if (!file) return;
        setProcessing(true);
        router.post(
            `${url}/import`,
            { file, columns: JSON.stringify(columns) },
            {
                forceFormData: true,
                preserveScroll: true,
                onError: (failed) => setErrors(failed as Record<string, string>),
                onSuccess: () => onClose(),
                onFinish: () => setProcessing(false),
            },
        );
    }

    return (
        <FormDialog title={t('Import :label', { label })} onClose={onClose}>
            {() => (
                <form onSubmit={submit} className="space-y-6">
                    <div>
                        <div className="flex flex-wrap items-baseline justify-between gap-2">
                            <label htmlFor="polypanel-import-file" className="text-sm font-medium text-gray-950">
                                {t('CSV file')}
                                <span className="ms-0.5 text-rose-600">*</span>
                            </label>
                            <a href={`${url}/import/example`} className="text-sm font-medium text-(--polypanel-primary-600) hover:underline">
                                <Icon name="arrow-down-tray" className="me-1 inline size-4 align-[-3px]" />
                                {t('Download example CSV')}
                            </a>
                        </div>
                        <input
                            id="polypanel-import-file"
                            type="file"
                            accept=".csv,text/csv,.txt"
                            aria-describedby="polypanel-import-file-help"
                            aria-invalid={errors.file ? true : undefined}
                            onChange={(event) => choose(event.target.files?.[0] ?? null)}
                            className="mt-2 block w-full text-sm text-gray-700 file:me-3 file:rounded-lg file:border-0 file:bg-gray-100 file:px-3 file:py-2 file:text-sm file:font-semibold file:text-gray-700 hover:file:bg-gray-200"
                        />
                        <p id="polypanel-import-file-help" className="mt-1.5 text-sm text-gray-500">
                            {t('Choose a CSV file. Its first row names its columns.')}
                            {headers.length > 0 && <> · {t(':count rows', { count: rows })}</>}
                        </p>
                        {errors.file && <p className="mt-2 text-sm text-rose-600">{errors.file}</p>}
                    </div>

                    {headers.length > 0 && (
                        <fieldset>
                            <legend className="text-sm font-medium text-gray-950">{t('Columns')}</legend>
                            <p className="mt-1 text-sm text-gray-500">{t('Match each field to a column of the file.')}</p>
                            <div className="mt-3 divide-y divide-gray-100 rounded-lg ring-1 ring-gray-200">
                                {importer.columns.map((column) => {
                                    const error = errors[`columns.${column.name}`];
                                    const id = `polypanel-import-column-${column.name}`;
                                    return (
                                        <div key={column.name} className="grid items-center gap-2 px-3 py-2.5 sm:grid-cols-2">
                                            <label htmlFor={id} className="text-sm text-gray-700">
                                                {t(column.label)}
                                                {column.required && <span className="ms-0.5 text-rose-600">*</span>}
                                            </label>
                                            <div>
                                                <select
                                                    id={id}
                                                    className={inputClasses}
                                                    value={columns[column.name] ?? ''}
                                                    aria-invalid={error ? true : undefined}
                                                    onChange={(event) => setColumns((current) => ({ ...current, [column.name]: event.target.value }))}
                                                >
                                                    <option value="">{t("Don't import")}</option>
                                                    {headers.map((header) => (
                                                        <option key={header} value={header}>
                                                            {header}
                                                        </option>
                                                    ))}
                                                </select>
                                                {error && <p className="mt-1 text-sm text-rose-600">{error}</p>}
                                            </div>
                                        </div>
                                    );
                                })}
                            </div>
                        </fieldset>
                    )}

                    <div className="flex justify-end gap-3">
                        <Button type="button" variant="secondary" onClick={onClose}>
                            {t('Cancel')}
                        </Button>
                        <Button type="submit" icon="arrow-up-tray" disabled={!file || headers.length === 0 || processing}>
                            {t('Start import')}
                        </Button>
                    </div>
                </form>
            )}
        </FormDialog>
    );
}
