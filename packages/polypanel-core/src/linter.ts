import type { FieldKind, LayoutKind } from './types';

export const ALLOWED_FIELD_KINDS: readonly FieldKind[] = [
    'text',
    'email',
    'password',
    'number',
    'textarea',
    'select',
    'toggle',
    'checkbox',
    'radio',
    'checkbox_list',
    'date',
    'date_time',
    'time',
    'tags_input',
    'key_value',
    'color_picker',
    'markdown_editor',
    'rich_editor',
    'repeater',
    'builder',
    'file_upload',
    'slider',
    'toggle_buttons',
    'code_editor',
    'one_time_code',
    'morph_to_select',
    'hidden',
    'placeholder',
    'entry',
    'custom',
    'callout',
    'text_block',
    'html',
    'image',
    'empty_state',
    'relation_table',
    'section',
    'grid',
    'flex',
    'fieldset',
    'tabs',
    'tab',
    'wizard',
    'step',
] as const;

export const LAYOUT_KINDS: readonly LayoutKind[] = [
    'section',
    'grid',
    'flex',
    'fieldset',
    'tabs',
    'tab',
    'wizard',
    'step',
] as const;

export const ALLOWED_COLUMN_FORMATS = [
    'text',
    'boolean',
    'badge',
    'date',
    'date_time',
    'money',
    'number',
    'image',
    'custom',
    'toggle',
    'checkbox',
    'color',
    'select',
    'text_input',
] as const;

export const FORBIDDEN_PATTERNS: readonly RegExp[] = [
    /<script\b/i,
    /javascript\s*:/i,
    /\beval\s*\(/i,
    /\bnew\s+Function\s*\(/i,
];

const ALLOWED_FIELD_KIND_SET = new Set<string>(ALLOWED_FIELD_KINDS);
const LAYOUT_KIND_SET = new Set<string>(LAYOUT_KINDS);
const ALLOWED_COLUMN_FORMAT_SET = new Set<string>(ALLOWED_COLUMN_FORMATS);

export type LintResult = {
    ok: boolean;
    errors: string[];
};

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function scanForUnsafeStrings(value: unknown, path: string, errors: string[]): void {
    if (typeof value === 'string') {
        for (const pattern of FORBIDDEN_PATTERNS) {
            if (pattern.test(value)) {
                errors.push(`${path} contains forbidden executable pattern.`);
                break;
            }
        }
        return;
    }

    if (Array.isArray(value)) {
        value.forEach((item, index) => {
            scanForUnsafeStrings(item, `${path}[${index}]`, errors);
        });
        return;
    }

    if (isRecord(value)) {
        for (const [key, nested] of Object.entries(value)) {
            scanForUnsafeStrings(nested, `${path}.${key}`, errors);
        }
    }
}

function lintFields(
    fields: unknown[],
    basePath: string,
    leafNames: Set<string>,
    conditions: Array<[string, string]>,
    errors: string[],
): void {
    fields.forEach((field, index) => {
        const path = `${basePath}[${index}]`;
        if (!isRecord(field)) {
            errors.push(`${path} must be an object.`);
            return;
        }

        const kind = typeof field.kind === 'string' ? field.kind : '';
        if (!ALLOWED_FIELD_KIND_SET.has(kind)) {
            errors.push(`${path}.kind has unsupported field kind [${kind}].`);
            return;
        }

        if (LAYOUT_KIND_SET.has(kind)) {
            if (Array.isArray(field.schema)) {
                lintFields(field.schema, `${path}.schema`, leafNames, conditions, errors);
            }
            return;
        }

        const name = typeof field.name === 'string' ? field.name.trim() : '';
        if (name === '') {
            errors.push(`${path}.name must be a non-empty string.`);
        } else if (leafNames.has(name)) {
            errors.push(`${path}.name duplicates existing field [${name}].`);
        } else {
            leafNames.add(name);
        }

        if (isRecord(field.visibleWhen)) {
            const target = typeof field.visibleWhen.field === 'string' ? field.visibleWhen.field.trim() : '';
            if (target === '') {
                errors.push(`${path}.visibleWhen.field must be a non-empty string.`);
            } else {
                conditions.push([path, target]);
            }
        }
    });
}

/**
 * Validate a PolyPanel Canonical JSON Schema against declarative safety invariants,
 * mirroring the Rust and PHP `SchemaLinter` implementations.
 */
export function lintSchema(schema: unknown): LintResult {
    const errors: string[] = [];

    if (!isRecord(schema)) {
        return { ok: false, errors: ['$ must be a JSON object.'] };
    }

    scanForUnsafeStrings(schema, '$', errors);

    if (isRecord(schema.form) && Array.isArray(schema.form.fields)) {
        const leafNames = new Set<string>();
        const conditions: Array<[string, string]> = [];
        lintFields(schema.form.fields, 'form.fields', leafNames, conditions, errors);

        for (const [path, target] of conditions) {
            if (!leafNames.has(target)) {
                errors.push(`${path}.visibleWhen.field references unknown field [${target}].`);
            }
        }
    }

    if (isRecord(schema.table) && Array.isArray(schema.table.columns)) {
        schema.table.columns.forEach((column, index) => {
            if (!isRecord(column)) {
                errors.push(`table.columns[${index}] must be an object.`);
                return;
            }
            const name = typeof column.name === 'string' ? column.name.trim() : '';
            if (name === '') {
                errors.push(`table.columns[${index}].name must be a non-empty string.`);
            }
            const formatType = isRecord(column.format) && typeof column.format.type === 'string' ? column.format.type : '';
            if (!ALLOWED_COLUMN_FORMAT_SET.has(formatType)) {
                errors.push(`table.columns[${index}].format.type has unsupported format [${formatType}].`);
            }
        });
    }

    return { ok: errors.length === 0, errors };
}

/** Assert that `schema` passes `lintSchema()`, throwing an Error listing all violations otherwise. */
export function assertValidSchema(key: string, schema: unknown): void {
    const result = lintSchema(schema);
    if (!result.ok) {
        throw new Error(`schema "${key}" failed lint checks:\n- ${result.errors.join('\n- ')}`);
    }
}
