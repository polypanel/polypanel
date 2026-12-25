import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import {
    ALLOWED_COLUMN_FORMATS,
    ALLOWED_FIELD_KINDS,
    ariaKeys,
    assertValidSchema,
    formatBinding,
    formatBindingForPlatform,
    isRtlLocale,
    lintSchema,
    localeDirection,
    matches,
    matchesBinding,
    parseBinding,
    shows,
    translate,
    valueFields,
    withDependentsCleared,
    withOptionsFor,
    worksWhileTyping,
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
