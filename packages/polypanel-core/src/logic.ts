import type { ExprNode, Field, UpcastRule, WorkflowSchema, WorkflowTransition } from './types';

export const ALLOWED_EXPRESSION_OPS = [
    'literal',
    'field',
    'add',
    'sub',
    'mul',
    'div',
    'round',
    'min',
    'max',
    'concat',
    'eq',
    'neq',
    'gt',
    'gte',
    'lt',
    'lte',
    'and',
    'or',
    'not',
    'if',
    'coalesce',
] as const;

export type ExpressionOp = (typeof ALLOWED_EXPRESSION_OPS)[number];

const MAX_DEPTH = 32;

function toNumber(value: unknown): number {
    if (typeof value === 'number') return Number.isFinite(value) ? value : 0;
    if (typeof value === 'boolean') return value ? 1 : 0;
    if (typeof value === 'string' && value.trim() !== '') {
        const parsed = Number(value);
        return Number.isFinite(parsed) ? parsed : 0;
    }
    return 0;
}

function toBool(value: unknown): boolean {
    if (typeof value === 'boolean') return value;
    if (typeof value === 'number') return value !== 0;
    if (typeof value === 'string') return value.trim() !== '' && value !== '0' && value.toLowerCase() !== 'false';
    if (Array.isArray(value)) return value.length > 0;
    return value !== null && value !== undefined;
}

function toText(value: unknown): string {
    if (value === null || value === undefined) return '';
    if (typeof value === 'string') return value;
    if (typeof value === 'object') return JSON.stringify(value);
    return String(value);
}

/**
 * Safely evaluate a declarative JSON Expression AST against `data` without ever using `eval` or `Function`.
 */
export function evaluateExpression(node: ExprNode, data: Record<string, unknown>, depth = 0): unknown {
    if (depth > MAX_DEPTH || !node || typeof node !== 'object') {
        return null;
    }

    const evalArg = (child: ExprNode | undefined): unknown =>
        child ? evaluateExpression(child, data, depth + 1) : null;
    const args = Array.isArray(node.args) ? node.args : [];

    switch (node.op) {
        case 'literal':
            return node.value ?? null;
        case 'field':
            return typeof node.name === 'string' ? (data[node.name] ?? null) : null;
        case 'add':
            return args.reduce<number>((acc, child) => acc + toNumber(evalArg(child)), 0);
        case 'sub': {
            if (args.length === 0) return 0;
            const first = toNumber(evalArg(args[0]));
            if (args.length === 1) return -first;
            return args.slice(1).reduce<number>((acc, child) => acc - toNumber(evalArg(child)), first);
        }
        case 'mul': {
            if (args.length === 0) return 0;
            return args.reduce<number>((acc, child) => acc * toNumber(evalArg(child)), 1);
        }
        case 'div': {
            if (args.length < 2) return 0;
            let acc = toNumber(evalArg(args[0]));
            for (const child of args.slice(1)) {
                const divisor = toNumber(evalArg(child));
                if (divisor === 0) return 0;
                acc /= divisor;
            }
            return acc;
        }
        case 'round': {
            const val = toNumber(evalArg(args[0]));
            const precision = typeof node.precision === 'number' ? Math.max(0, Math.min(10, Math.trunc(node.precision))) : 2;
            const factor = 10 ** precision;
            return Math.round((val + Number.EPSILON) * factor) / factor;
        }
        case 'min': {
            if (args.length === 0) return 0;
            return Math.min(...args.map((child) => toNumber(evalArg(child))));
        }
        case 'max': {
            if (args.length === 0) return 0;
            return Math.max(...args.map((child) => toNumber(evalArg(child))));
        }
        case 'concat': {
            const sep = typeof node.separator === 'string' ? node.separator : '';
            return args.map((child) => toText(evalArg(child))).join(sep);
        }
        case 'eq':
            return toText(evalArg(args[0])) === toText(evalArg(args[1]));
        case 'neq':
            return toText(evalArg(args[0])) !== toText(evalArg(args[1]));
        case 'gt':
            return toNumber(evalArg(args[0])) > toNumber(evalArg(args[1]));
        case 'gte':
            return toNumber(evalArg(args[0])) >= toNumber(evalArg(args[1]));
        case 'lt':
            return toNumber(evalArg(args[0])) < toNumber(evalArg(args[1]));
        case 'lte':
            return toNumber(evalArg(args[0])) <= toNumber(evalArg(args[1]));
        case 'and':
            return args.every((child) => toBool(evalArg(child)));
        case 'or':
            return args.some((child) => toBool(evalArg(child)));
        case 'not':
            return !toBool(evalArg(args[0]));
        case 'if':
            return toBool(evalArg(node.cond)) ? evalArg(node.then) : evalArg(node.else);
        case 'coalesce': {
            for (const child of args) {
                const value = evalArg(child);
                if (value !== null && value !== undefined && value !== '') return value;
            }
            return null;
        }
        default:
            return null;
    }
}

function collectLeafFields(fields: Field[]): Field[] {
    const out: Field[] = [];
    for (const field of fields) {
        if (field.schema && field.kind !== 'repeater' && field.kind !== 'builder') {
            out.push(...collectLeafFields(field.schema));
        } else {
            out.push(field);
        }
    }
    return out;
}

/**
 * Evaluate all fields carrying a declarative `computed` Expression AST in declaration order,
 * returning a new data object with computed values populated.
 */
export function applyComputedFields(fields: Field[], data: Record<string, unknown>): Record<string, unknown> {
    const next: Record<string, unknown> = { ...data };
    for (const field of collectLeafFields(fields)) {
        if (field.computed && field.name) {
            next[field.name] = evaluateExpression(field.computed, next);
        }
    }
    return next;
}

/**
 * Return the workflow transitions permitted from `data[workflow.field]`.
 */
export function availableTransitions(workflow: WorkflowSchema, data: Record<string, unknown>): WorkflowTransition[] {
    const current = toText(data[workflow.field] ?? workflow.initial ?? '');
    return workflow.transitions.filter((transition) => transition.from.includes('*') || transition.from.includes(current));
}

/**
 * Apply declarative `upcast` schema-evolution rules to upgrade an older record payload
 * (`fromVersion`) to the latest schema shape without mutating the input object.
 */
export function upcastRecord(
    record: Record<string, unknown>,
    fromVersion: number,
    rules: UpcastRule[] | undefined,
): Record<string, unknown> {
    if (!rules || rules.length === 0) return { ...record };

    const sorted = [...rules].sort((a, b) => a.from_version - b.from_version);
    const next: Record<string, unknown> = { ...record };

    for (const rule of sorted) {
        if (fromVersion > rule.from_version) continue;

        if (rule.rename) {
            for (const [oldName, newName] of Object.entries(rule.rename)) {
                if (Object.prototype.hasOwnProperty.call(next, oldName) && !Object.prototype.hasOwnProperty.call(next, newName)) {
                    next[newName] = next[oldName];
                    delete next[oldName];
                }
            }
        }

        if (rule.copy) {
            for (const [source, target] of Object.entries(rule.copy)) {
                if (Object.prototype.hasOwnProperty.call(next, source) && (next[target] === undefined || next[target] === null)) {
                    next[target] = next[source];
                }
            }
        }

        if (rule.defaults) {
            for (const [field, defaultValue] of Object.entries(rule.defaults)) {
                if (!Object.prototype.hasOwnProperty.call(next, field) || next[field] === undefined || next[field] === null) {
                    next[field] = defaultValue;
                }
            }
        }
    }

    return next;
}
