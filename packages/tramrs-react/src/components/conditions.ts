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
