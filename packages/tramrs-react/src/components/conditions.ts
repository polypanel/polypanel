import type { Condition, Field } from '../types';

/** A value as a form submits it, so `1` and `"1"` compare equal, as on the server. */
function text(value: unknown): string {
    if (value === null || value === undefined) return '';
    if (typeof value === 'string') return value;
    return typeof value === 'object' ? JSON.stringify(value) : String(value);
}

function filled(value: unknown): boolean {
    if (value === null || value === undefined || value === false) return false;
    if (typeof value === 'string') return value.trim() !== '';
    if (Array.isArray(value)) return value.length > 0;
    if (typeof value === 'object') return Object.keys(value).length > 0;
    return true;
}

/** Whether `condition` holds for `data`, the form's (or a repeater item's) values. */
export function matches(condition: Condition, data: Record<string, unknown>): boolean {
    const current = data[condition.field];
    const values = (condition.values ?? []).map(text);
    let holds: boolean;
    if (condition.filled) holds = filled(current);
    else if (Array.isArray(current)) holds = current.some((item) => values.includes(text(item)));
    else holds = values.includes(text(current));
    return holds !== condition.negate;
}

/** Whether `field` shows for `data`. */
export function shows(field: Field, data: Record<string, unknown>): boolean {
    return !field.visibleWhen || matches(field.visibleWhen, data);
}

/** The value fields of a form, through layouts (not into repeaters). */
export function valueFields(fields: Field[]): Field[] {
    return fields.flatMap((field) => (field.schema && field.kind !== 'repeater' ? valueFields(field.schema) : [field]));
}

/** `field` with only the options that belong to the value of the field it depends on. */
export function withOptionsFor(field: Field, data: Record<string, unknown>): Field {
    if (!field.dependsOn) return field;
    const parent = text(data[field.dependsOn]);
    if (field.remote || !field.options) return { ...field, parentValue: parent };
    return { ...field, parentValue: parent, options: field.options.filter((option) => option.parent === parent) };
}

/**
 * The form's values after `name` changed to `value`: selects that depend on it are cleared when
 * their selection no longer belongs, and so on down the chain.
 */
export function withDependentsCleared(fields: Field[], data: Record<string, unknown>, name: string): Record<string, unknown> {
    let next = data;
    for (const field of valueFields(fields)) {
        if (field.dependsOn !== name) continue;
        const current = next[field.name];
        if (current === null || current === undefined || current === '') continue;
        // A remote select can't tell which options still belong, so it starts over.
        const options = field.remote ? [] : (withOptionsFor(field, next).options ?? []);
        const belongs = (item: unknown) => options.some((option) => option.value === text(item));
        if (Array.isArray(current)) {
            const kept = current.filter(belongs);
            if (kept.length !== current.length) next = withDependentsCleared(fields, { ...next, [field.name]: kept }, field.name);
        } else if (!belongs(current)) {
            next = withDependentsCleared(fields, { ...next, [field.name]: null }, field.name);
        }
    }
    return next;
}
