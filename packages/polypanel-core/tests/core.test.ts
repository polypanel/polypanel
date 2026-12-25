import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import {
    ALLOWED_COLUMN_FORMATS,
    ALLOWED_FIELD_KINDS,
    applyComputedFields,
    ariaKeys,
    assertValidSchema,
    availableTransitions,
    canEditField,
    canViewField,
    evaluateExpression,
    filterFieldsForRoles,
    filterTableForRoles,
    formatBinding,
    formatBindingForPlatform,
    isRtlLocale,
    lintSchema,
    localeDirection,
    matches,
    matchesBinding,
    parseBinding,
    redactRecordForRoles,
    shows,
    translate,
    upcastRecord,
    valueFields,
    withDependentsCleared,
    withOptionsFor,
    worksWhileTyping,
    type Column,
    type Field,
} from '../src/index';

const currentDir = dirname(fileURLToPath(import.meta.url));
const conformanceDir = resolve(currentDir, '../../../protocol/conformance');

function listJsonFiles(dir: string): string[] {
    return readdirSync(dir)
        .filter((name) => name.endsWith('.json'))
        .sort()
        .map((name) => join(dir, name));
}

function makeField(overrides: Partial<Field> & Pick<Field, 'name' | 'kind'>): Field {
    return {
        label: overrides.name,
        required: false,
        numericOptions: false,
        columnSpan: 1,
        disabled: false,
        collapsible: false,
        collapsed: false,
        inline: false,
        ...overrides,
    };
}

describe('@polypanel/core conditions', () => {
    it('evaluates scalar, array, filled, and negated conditions', () => {
        expect(matches({ field: 'status', values: ['approved'], filled: false, negate: false }, { status: 'approved' })).toBe(true);
        expect(matches({ field: 'status', values: [1], filled: false, negate: false }, { status: '1' })).toBe(true);
        expect(matches({ field: 'tags', values: ['vip'], filled: false, negate: false }, { tags: ['standard', 'vip'] })).toBe(true);
        expect(matches({ field: 'notes', filled: true, negate: false }, { notes: '  ' })).toBe(false);
        expect(matches({ field: 'notes', filled: true, negate: false }, { notes: 'ready' })).toBe(true);
        expect(matches({ field: 'status', values: ['draft'], filled: false, negate: true }, { status: 'approved' })).toBe(true);
    });

    it('evaluates shows() and extracts valueFields() through layouts without descending into repeaters', () => {
        const fields: Field[] = [
            makeField({
                name: 'sec',
                kind: 'section',
                schema: [
                    makeField({ name: 'status', kind: 'select' }),
                    makeField({
                        name: 'approved_at',
                        kind: 'date',
                        visibleWhen: { field: 'status', values: ['approved'], filled: false, negate: false },
                    }),
                    makeField({
                        name: 'items',
                        kind: 'repeater',
                        schema: [makeField({ name: 'sku', kind: 'text' })],
                    }),
                ],
            }),
        ];

        const flat = valueFields(fields);
        expect(flat.map((f) => f.name)).toEqual(['status', 'approved_at', 'items']);
        expect(shows(flat[1], { status: 'draft' })).toBe(false);
        expect(shows(flat[1], { status: 'approved' })).toBe(true);
    });

    it('filters dependent select options and cascades clearing down the chain', () => {
        const country = makeField({ name: 'country', kind: 'select' });
        const city = makeField({
            name: 'city',
            kind: 'select',
            dependsOn: 'country',
            options: [
                { value: 'cairo', label: 'Cairo', parent: 'eg' },
                { value: 'alex', label: 'Alexandria', parent: 'eg' },
                { value: 'riyadh', label: 'Riyadh', parent: 'sa' },
            ],
        });
        const district = makeField({
            name: 'district',
            kind: 'select',
            dependsOn: 'city',
            options: [
                { value: 'maadi', label: 'Maadi', parent: 'cairo' },
                { value: 'olaya', label: 'Olaya', parent: 'riyadh' },
            ],
        });

        const filtered = withOptionsFor(city, { country: 'eg' });
        expect(filtered.options?.map((o) => o.value)).toEqual(['cairo', 'alex']);

        const cleared = withDependentsCleared([country, city, district], { country: 'sa', city: 'cairo', district: 'maadi' }, 'country');
        expect(cleared).toEqual({ country: 'sa', city: null, district: null });
    });
});

describe('@polypanel/core i18n & RTL', () => {
    it('detects RTL locales including regional subtags', () => {
        expect(isRtlLocale('ar')).toBe(true);
        expect(isRtlLocale('ar-EG')).toBe(true);
        expect(isRtlLocale('ar_SA')).toBe(true);
        expect(isRtlLocale('he')).toBe(true);
        expect(isRtlLocale('fa')).toBe(true);
        expect(isRtlLocale('ur-PK')).toBe(true);
        expect(isRtlLocale('en')).toBe(false);
        expect(isRtlLocale('fr-FR')).toBe(false);
        expect(localeDirection('ar-EG')).toBe('rtl');
        expect(localeDirection('en-US')).toBe('ltr');
    });

    it('interpolates overlapping placeholder names longest-first', () => {
        const translations = { 'hello': 'مرحباً :name (:name_id) - :count' };
        expect(translate(translations, 'hello', { name: 'أحمد', name_id: 42, count: 3 })).toBe('مرحباً أحمد (42) - 3');
        expect(translate({}, 'Missing :key', { key: 'val' })).toBe('Missing val');
    });
});

describe('@polypanel/core keyboard shortcuts', () => {
    it('parses, formats, and generates ARIA shortcuts for Mac and non-Mac', () => {
        expect(parseBinding('mod+shift+esc')).toEqual({
            key: 'escape',
            mod: true,
            ctrl: false,
            meta: false,
            alt: false,
            shift: true,
        });
        expect(formatBindingForPlatform('mod+shift+p', true)).toBe('⇧⌘P');
        expect(formatBindingForPlatform('mod+shift+p', false)).toBe('Ctrl+Shift+P');
        expect(['mod+s', 'mod+k'].map(formatBinding)).toHaveLength(2);
        expect(ariaKeys(['mod+s', 'esc'], false)).toBe('Control+S Escape');
        expect(ariaKeys(['mod+s'], true)).toBe('Meta+S');
        expect(worksWhileTyping('mod+s')).toBe(true);
        expect(worksWhileTyping('escape')).toBe(true);
        expect(worksWhileTyping('j')).toBe(false);
    });

    it('matches keyboard events by physical code for Arabic keyboard layouts', () => {
        const arabicSaveEvent = {
            key: 'س',
            code: 'KeyS',
            ctrlKey: true,
            metaKey: false,
            altKey: false,
            shiftKey: false,
        };
        expect(matchesBinding(arabicSaveEvent, 'mod+s', false)).toBe(true);
        expect(matchesBinding(arabicSaveEvent, 'mod+s', true)).toBe(false);
    });
});

describe('@polypanel/core protocol conformance', () => {
    it('keeps schema.v1.json enum lists in exact sync with linter constants', () => {
        const schemaDoc = JSON.parse(readFileSync(join(conformanceDir, 'schema.v1.json'), 'utf8'));
        expect(schemaDoc.$defs.fieldKind.enum).toEqual([...ALLOWED_FIELD_KINDS]);
        expect(schemaDoc.$defs.columnFormatType.enum).toEqual([...ALLOWED_COLUMN_FORMATS]);
    });

    it('accepts every valid fixture in protocol/conformance/fixtures/valid', () => {
        const files = listJsonFiles(join(conformanceDir, 'fixtures/valid'));
        expect(files.length).toBeGreaterThanOrEqual(2);

        for (const file of files) {
            const parsed = JSON.parse(readFileSync(file, 'utf8'));
            const result = lintSchema(parsed);
            expect(result, `Expected ${file} to pass lintSchema()`).toEqual({ ok: true, errors: [] });
            expect(() => assertValidSchema(file, parsed)).not.toThrow();
        }
    });

    it('rejects every invalid fixture in protocol/conformance/fixtures/invalid', () => {
        const files = listJsonFiles(join(conformanceDir, 'fixtures/invalid'));
        expect(files.length).toBeGreaterThanOrEqual(8);

        for (const file of files) {
            const parsed = JSON.parse(readFileSync(file, 'utf8'));
            const result = lintSchema(parsed);
            expect(result.ok, `Expected ${file} to fail lintSchema()`).toBe(false);
            expect(result.errors.length).toBeGreaterThan(0);
            expect(() => assertValidSchema(file, parsed)).toThrow();
        }
    });
});

describe('@polypanel/core declarative logic (AST, workflows, upcast)', () => {
    it('evaluates arithmetic, division-by-zero safety, concat, and conditional expressions', () => {
        const data = { qty: 3, unit_price: 49.5, tax: 0.14, first: 'Poly', last: 'Panel' };
        expect(
            evaluateExpression(
                {
                    op: 'round',
                    precision: 2,
                    args: [
                        {
                            op: 'mul',
                            args: [
                                { op: 'mul', args: [{ op: 'field', name: 'qty' }, { op: 'field', name: 'unit_price' }] },
                                { op: 'add', args: [{ op: 'literal', value: 1 }, { op: 'field', name: 'tax' }] },
                            ],
                        },
                    ],
                },
                data,
            ),
        ).toBe(169.29);

        expect(evaluateExpression({ op: 'div', args: [{ op: 'literal', value: 10 }, { op: 'literal', value: 0 }] }, data)).toBe(0);
        expect(
            evaluateExpression(
                {
                    op: 'concat',
                    separator: ' ',
                    args: [{ op: 'field', name: 'first' }, { op: 'field', name: 'last' }],
                },
                data,
            ),
        ).toBe('Poly Panel');
        expect(
            evaluateExpression(
                {
                    op: 'if',
                    cond: { op: 'gte', args: [{ op: 'field', name: 'qty' }, { op: 'literal', value: 3 }] },
                    then: { op: 'literal', value: 'bulk' },
                    else: { op: 'literal', value: 'single' },
                },
                data,
            ),
        ).toBe('bulk');
    });

    it('applies computed fields, resolves workflow transitions, and upcasts older records', () => {
        const fields: Field[] = [
            makeField({ name: 'qty', kind: 'number' }),
            makeField({ name: 'unit_price', kind: 'number' }),
            makeField({
                name: 'total',
                kind: 'number',
                computed: { op: 'mul', args: [{ op: 'field', name: 'qty' }, { op: 'field', name: 'unit_price' }] },
            }),
        ];

        const computed = applyComputedFields(fields, { qty: 4, unit_price: 25 });
        expect(computed.total).toBe(100);

        const workflow = {
            field: 'status',
            initial: 'draft',
            transitions: [
                { name: 'approve', label: 'Approve', from: ['draft'], to: 'approved' },
                { name: 'archive', label: 'Archive', from: ['approved'], to: 'archived' },
            ],
        };
        expect(availableTransitions(workflow, { status: 'draft' }).map((t) => t.name)).toEqual(['approve']);
        expect(availableTransitions(workflow, { status: 'approved' }).map((t) => t.name)).toEqual(['archive']);

        const upcasted = upcastRecord({ amount: 500 }, 1, [
            { from_version: 1, rename: { amount: 'unit_price' }, defaults: { qty: 2, status: 'draft' } },
        ]);
        expect(upcasted).toEqual({ unit_price: 500, qty: 2, status: 'draft' });
    });
});

describe('@polypanel/core Field-Level RBAC', () => {
    const fields: Field[] = [
        makeField({ name: 'employee_name', kind: 'text' }),
        makeField({
            name: 'comp_section',
            kind: 'section',
            schema: [
                makeField({
                    name: 'salary',
                    kind: 'number',
                    permissions: { view: ['admin', 'hr'], edit: ['admin'] },
                }),
                makeField({
                    name: 'audit_notes',
                    kind: 'textarea',
                    permissions: { view: ['admin'], edit: ['admin'] },
                }),
            ],
        }),
    ];

    it('evaluates canViewField and canEditField accurately by role intersection', () => {
        const salaryField = fields[1].schema![0];
        expect(canViewField(salaryField, ['staff'])).toBe(false);
        expect(canEditField(salaryField, ['staff'])).toBe(false);

        expect(canViewField(salaryField, ['hr'])).toBe(true);
        expect(canEditField(salaryField, ['hr'])).toBe(false);

        expect(canViewField(salaryField, ['admin'])).toBe(true);
        expect(canEditField(salaryField, ['admin'])).toBe(true);
    });

    it('filters nested form fields, table columns, and redacts record payloads', () => {
        const staffFields = filterFieldsForRoles(fields, ['staff']);
        expect(staffFields[1].schema).toEqual([]);

        const hrFields = filterFieldsForRoles(fields, ['hr']);
        expect(hrFields[1].schema?.map((f) => ({ name: f.name, readOnly: f.readOnly }))).toEqual([
            { name: 'salary', readOnly: true },
        ]);

        const adminFields = filterFieldsForRoles(fields, ['admin']);
        expect(adminFields[1].schema?.map((f) => ({ name: f.name, readOnly: Boolean(f.readOnly) }))).toEqual([
            { name: 'salary', readOnly: false },
            { name: 'audit_notes', readOnly: false },
        ]);

        const columns: Column[] = [
            { name: 'employee_name', label: 'Employee', sortable: true, searchable: true, toggleable: false, format: { type: 'text' } },
            { name: 'salary', label: 'Salary', sortable: true, searchable: false, toggleable: false, format: { type: 'number', decimals: 0 } },
        ];
        expect(filterTableForRoles({ columns }, fields, ['staff']).columns.map((c) => c.name)).toEqual(['employee_name']);
        expect(filterTableForRoles({ columns }, fields, ['hr']).columns.map((c) => c.name)).toEqual(['employee_name', 'salary']);

        const record = { id: 1, employee_name: 'Nour', salary: 12000, audit_notes: 'Confidential' };
        expect(redactRecordForRoles(fields, record, ['staff'])).toEqual({ id: 1, employee_name: 'Nour' });
        expect(redactRecordForRoles(fields, record, ['hr'])).toEqual({ id: 1, employee_name: 'Nour', salary: 12000 });
        expect(redactRecordForRoles(fields, record, ['admin'])).toEqual(record);
    });
});
