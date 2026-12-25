import { ALLOWED_EXPRESSION_OPS } from './logic';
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
const ALLOWED_EXPRESSION_OP_SET = new Set<string>(ALLOWED_EXPRESSION_OPS);
const SQL_IDENTIFIER_RE = /^[a-zA-Z_][a-zA-Z0-9_]*$/;

export type LintResult = {
    ok: boolean;
    errors: string[];
};

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function lintExpression(node: unknown, path: string, errors: string[], depth = 0): void {
    if (depth > 32) {
        errors.push(`${path} exceeds maximum expression depth of 32.`);
        return;
    }
    if (!isRecord(node)) {
        errors.push(`${path} must be an expression object.`);
        return;
    }
    const op = typeof node.op === 'string' ? node.op : '';
    if (!ALLOWED_EXPRESSION_OP_SET.has(op)) {
        errors.push(`${path}.op has unsupported expression operator [${op}].`);
        return;
    }
    if (op === 'field') {
        const name = typeof node.name === 'string' ? node.name.trim() : '';
        if (name === '') {
            errors.push(`${path}.name must be a non-empty string.`);
        }
    }
    if (Array.isArray(node.args)) {
        node.args.forEach((child, index) => {
            lintExpression(child, `${path}.args[${index}]`, errors, depth + 1);
        });
    }
    if (op === 'if') {
        if (node.cond !== undefined) lintExpression(node.cond, `${path}.cond`, errors, depth + 1);
        if (node.then !== undefined) lintExpression(node.then, `${path}.then`, errors, depth + 1);
        if (node.else !== undefined) lintExpression(node.else, `${path}.else`, errors, depth + 1);
    }
}

function lintRelation(relation: unknown, path: string, errors: string[]): void {
    if (!isRecord(relation)) {
        errors.push(`${path} must be an object.`);
        return;
    }
    const target = typeof relation.target === 'string' ? relation.target : '';
    if (target === 'dynamic') {
        const schemaKey = typeof relation.schema_key === 'string' ? relation.schema_key.trim() : '';
        const titleField = typeof relation.title_field === 'string' ? relation.title_field.trim() : '';
        if (schemaKey === '') errors.push(`${path}.schema_key must be a non-empty string.`);
        if (titleField === '') errors.push(`${path}.title_field must be a non-empty string.`);
    } else if (target === 'table') {
        const table = typeof relation.table === 'string' ? relation.table : '';
        const titleColumn = typeof relation.title_column === 'string' ? relation.title_column : '';
        const valueColumn = typeof relation.value_column === 'string' ? relation.value_column : 'id';
        if (!SQL_IDENTIFIER_RE.test(table)) errors.push(`${path}.table must be a valid SQL identifier.`);
        if (!SQL_IDENTIFIER_RE.test(titleColumn)) errors.push(`${path}.title_column must be a valid SQL identifier.`);
        if (!SQL_IDENTIFIER_RE.test(valueColumn)) errors.push(`${path}.value_column must be a valid SQL identifier.`);
    } else {
        errors.push(`${path}.target must be either [dynamic] or [table].`);
    }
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

function lintPermissions(permissions: unknown, path: string, errors: string[]): void {
    if (!isRecord(permissions)) {
        errors.push(`${path} must be an object.`);
        return;
    }
    for (const key of Object.keys(permissions)) {
        if (key !== 'view' && key !== 'edit') {
            errors.push(`${path}.${key} is not a supported permission scope (expected [view] or [edit]).`);
        }
    }
    for (const scope of ['view', 'edit'] as const) {
        const list = permissions[scope];
        if (list === undefined || list === null) {
            continue;
        }
        if (!Array.isArray(list) || !list.every((item) => typeof item === 'string' && item.trim() !== '')) {
            errors.push(`${path}.${scope} must be an array of non-empty role strings.`);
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

        if (field.permissions !== undefined && field.permissions !== null) {
            lintPermissions(field.permissions, `${path}.permissions`, errors);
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

        if (field.computed !== undefined) {
            lintExpression(field.computed, `${path}.computed`, errors);
        }

        if (field.relation !== undefined) {
            lintRelation(field.relation, `${path}.relation`, errors);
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

    const leafNames = new Set<string>();
    const hasFormFields = isRecord(schema.form) && Array.isArray(schema.form.fields);
    if (hasFormFields) {
        const conditions: Array<[string, string]> = [];
        lintFields((schema.form as Record<string, unknown>).fields as unknown[], 'form.fields', leafNames, conditions, errors);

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

    if (schema.workflows !== undefined) {
        if (!isRecord(schema.workflows)) {
            errors.push('workflows must be an object.');
        } else {
            const wfField = typeof schema.workflows.field === 'string' ? schema.workflows.field.trim() : '';
            if (wfField === '') {
                errors.push('workflows.field must be a non-empty string.');
            } else if (hasFormFields && !leafNames.has(wfField)) {
                errors.push(`workflows.field references unknown field [${wfField}].`);
            }
            if (!Array.isArray(schema.workflows.transitions) || schema.workflows.transitions.length === 0) {
                errors.push('workflows.transitions must be a non-empty array.');
            } else {
                schema.workflows.transitions.forEach((tr, idx) => {
                    if (!isRecord(tr)) {
                        errors.push(`workflows.transitions[${idx}] must be an object.`);
                        return;
                    }
                    if (typeof tr.name !== 'string' || tr.name.trim() === '') {
                        errors.push(`workflows.transitions[${idx}].name must be a non-empty string.`);
                    }
                    if (typeof tr.to !== 'string' || tr.to.trim() === '') {
                        errors.push(`workflows.transitions[${idx}].to must be a non-empty string.`);
                    }
                    if (!Array.isArray(tr.from) || tr.from.length === 0 || !tr.from.every((s) => typeof s === 'string' && s.trim() !== '')) {
                        errors.push(`workflows.transitions[${idx}].from must be a non-empty string array.`);
                    }
                });
            }
        }
    }

    if (schema.upcast !== undefined) {
        if (!Array.isArray(schema.upcast)) {
            errors.push('upcast must be an array.');
        } else {
            schema.upcast.forEach((rule, idx) => {
                if (!isRecord(rule) || typeof rule.from_version !== 'number' || !Number.isInteger(rule.from_version) || rule.from_version < 1) {
                    errors.push(`upcast[${idx}].from_version must be an integer >= 1.`);
                }
            });
        }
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
