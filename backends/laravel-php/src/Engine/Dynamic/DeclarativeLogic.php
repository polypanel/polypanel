<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Dynamic;

/**
 * Safe, zero-eval declarative logic engine for PolyPanel dynamic modules.
 *
 * Implements 100% parity with `@polypanel/core/src/logic.ts` and Rust `DeclarativeLogic`:
 * - `computed` Expression AST evaluation
 * - `workflows` state-machine transition resolution & server-side enforcement
 * - `upcast` schema-evolution rules applied automatically on read
 */
class DeclarativeLogic
{
    public const ALLOWED_OPS = [
        'literal', 'field', 'add', 'sub', 'mul', 'div', 'round', 'min', 'max',
        'concat', 'eq', 'neq', 'gt', 'gte', 'lt', 'lte', 'and', 'or', 'not', 'if', 'coalesce',
    ];

    private const MAX_DEPTH = 32;

    /**
     * Safely evaluate a declarative Expression AST node against `$data`.
     *
     * @param  array<string, mixed>  $node
     * @param  array<string, mixed>  $data
     */
    public static function evaluateExpression(array $node, array $data, int $depth = 0): mixed
    {
        if ($depth > self::MAX_DEPTH) {
            return null;
        }

        $op = is_string($node['op'] ?? null) ? $node['op'] : '';
        $args = is_array($node['args'] ?? null) ? $node['args'] : [];

        $eval = static function (mixed $child) use ($data, $depth): mixed {
            return is_array($child) ? self::evaluateExpression($child, $data, $depth + 1) : null;
        };

        return match ($op) {
            'literal' => $node['value'] ?? null,
            'field' => is_string($node['name'] ?? null) ? ($data[$node['name']] ?? null) : null,
            'add' => array_reduce($args, static fn (float $acc, mixed $c): float => $acc + self::toNumber($eval($c)), 0.0),
            'sub' => self::evalSub($args, $eval),
            'mul' => $args === [] ? 0.0 : array_reduce($args, static fn (float $acc, mixed $c): float => $acc * self::toNumber($eval($c)), 1.0),
            'div' => self::evalDiv($args, $eval),
            'round' => round(
                self::toNumber($eval($args[0] ?? null)),
                max(0, min(10, is_numeric($node['precision'] ?? null) ? (int) $node['precision'] : 2)),
            ),
            'min' => $args === [] ? 0.0 : min(array_map(static fn (mixed $c): float => self::toNumber($eval($c)), $args)),
            'max' => $args === [] ? 0.0 : max(array_map(static fn (mixed $c): float => self::toNumber($eval($c)), $args)),
            'concat' => implode(
                is_string($node['separator'] ?? null) ? $node['separator'] : '',
                array_map(static fn (mixed $c): string => self::toText($eval($c)), $args),
            ),
            'eq' => self::toText($eval($args[0] ?? null)) === self::toText($eval($args[1] ?? null)),
            'neq' => self::toText($eval($args[0] ?? null)) !== self::toText($eval($args[1] ?? null)),
            'gt' => self::toNumber($eval($args[0] ?? null)) > self::toNumber($eval($args[1] ?? null)),
            'gte' => self::toNumber($eval($args[0] ?? null)) >= self::toNumber($eval($args[1] ?? null)),
            'lt' => self::toNumber($eval($args[0] ?? null)) < self::toNumber($eval($args[1] ?? null)),
            'lte' => self::toNumber($eval($args[0] ?? null)) <= self::toNumber($eval($args[1] ?? null)),
            'and' => self::evalAnd($args, $eval),
            'or' => self::evalOr($args, $eval),
            'not' => ! self::toBool($eval($args[0] ?? null)),
            'if' => self::toBool($eval($node['cond'] ?? null)) ? $eval($node['then'] ?? null) : $eval($node['else'] ?? null),
            'coalesce' => self::evalCoalesce($args, $eval),
            default => null,
        };
    }

    /**
     * Evaluate all declarative `computed` fields in `$schema` in order and merge into `$payload`.
     *
     * @param  array<string, mixed>  $schema
     * @param  array<string, mixed>  $payload
     * @return array<string, mixed>
     */
    public static function applyComputedFields(array $schema, array $payload): array
    {
        $fields = is_array($schema['form']['fields'] ?? null) ? $schema['form']['fields'] : [];
        $leaves = self::flattenLeafFields($fields);

        $next = $payload;
        foreach ($leaves as $field) {
            $name = is_string($field['name'] ?? null) ? trim($field['name']) : '';
            if ($name === '' || ! is_array($field['computed'] ?? null)) {
                continue;
            }
            $next[$name] = self::evaluateExpression($field['computed'], $next);
        }

        return $next;
    }

    /**
     * Apply declarative `upcast` schema-evolution rules to upgrade an older payload (`$fromVersion`).
     *
     * @param  array<string, mixed>  $schema
     * @param  array<string, mixed>  $payload
     * @return array<string, mixed>
     */
    public static function upcastPayload(array $schema, array $payload, int $fromVersion): array
    {
        $rules = $schema['upcast'] ?? null;
        if (! is_array($rules) || $rules === []) {
            return $payload;
        }

        usort($rules, static fn (mixed $a, mixed $b): int => ((int) ($a['from_version'] ?? 0)) <=> ((int) ($b['from_version'] ?? 0)));

        $next = $payload;
        foreach ($rules as $rule) {
            if (! is_array($rule)) {
                continue;
            }
            $ruleVersion = (int) ($rule['from_version'] ?? 0);
            if ($ruleVersion < 1 || $fromVersion > $ruleVersion) {
                continue;
            }

            if (is_array($rule['rename'] ?? null)) {
                foreach ($rule['rename'] as $oldName => $newName) {
                    if (is_string($oldName) && is_string($newName) && array_key_exists($oldName, $next) && ! array_key_exists($newName, $next)) {
                        $next[$newName] = $next[$oldName];
                        unset($next[$oldName]);
                    }
                }
            }

            if (is_array($rule['copy'] ?? null)) {
                foreach ($rule['copy'] as $source => $target) {
                    if (is_string($source) && is_string($target) && array_key_exists($source, $next) && ($next[$target] ?? null) === null) {
                        $next[$target] = $next[$source];
                    }
                }
            }

            if (is_array($rule['defaults'] ?? null)) {
                foreach ($rule['defaults'] as $field => $defaultValue) {
                    if (is_string($field) && (! array_key_exists($field, $next) || $next[$field] === null)) {
                        $next[$field] = $defaultValue;
                    }
                }
            }
        }

        return $next;
    }

    /**
     * Convert a module's `workflows` block into canonical PolyPanel `ActionSchema[]` definitions.
     *
     * @param  array<string, mixed>  $schema
     * @return array<int, array<string, mixed>>
     */
    public static function workflowActionSchemas(array $schema): array
    {
        $workflow = $schema['workflows'] ?? null;
        if (! is_array($workflow) || ! is_array($workflow['transitions'] ?? null)) {
            return [];
        }

        $actions = [];
        foreach ($workflow['transitions'] as $transition) {
            if (! is_array($transition)) {
                continue;
            }
            $name = trim((string) ($transition['name'] ?? ''));
            if ($name === '') {
                continue;
            }
            $label = trim((string) ($transition['label'] ?? $name));
            $actions[] = [
                'name' => 'workflow:'.$name,
                'label' => $label,
                'icon' => is_string($transition['icon'] ?? null) ? $transition['icon'] : null,
                'color' => is_string($transition['color'] ?? null) ? $transition['color'] : 'primary',
                'requiresConfirmation' => (bool) ($transition['requiresConfirmation'] ?? false),
                'modalHeading' => $label,
                'modalDescription' => is_string($transition['modalDescription'] ?? null) ? $transition['modalDescription'] : null,
                'modalSubmitLabel' => $label,
                'deselect' => false,
                'form' => null,
            ];
        }

        return $actions;
    }

    /**
     * Return action names (`workflow:{name}`) that must be hidden for `$record` based on its current workflow state.
     *
     * @param  array<string, mixed>  $schema
     * @param  array<string, mixed>  $record
     * @return array<int, string>
     */
    public static function hiddenWorkflowActions(array $schema, array $record): array
    {
        $workflow = $schema['workflows'] ?? null;
        if (! is_array($workflow) || ! is_array($workflow['transitions'] ?? null)) {
            return [];
        }

        $field = (string) ($workflow['field'] ?? '');
        $current = self::toText($record[$field] ?? ($workflow['initial'] ?? ''));

        $hidden = [];
        foreach ($workflow['transitions'] as $transition) {
            if (! is_array($transition)) {
                continue;
            }
            $name = trim((string) ($transition['name'] ?? ''));
            $from = is_array($transition['from'] ?? null) ? $transition['from'] : [];
            if ($name !== '' && ! in_array('*', $from, true) && ! in_array($current, $from, true)) {
                $hidden[] = 'workflow:'.$name;
            }
        }

        return $hidden;
    }

    /**
     * Validate and compute the next payload after applying workflow transition `$transitionName`.
     *
     * @param  array<string, mixed>  $schema
     * @param  array<string, mixed>  $record
     * @return array{ok: bool, error?: string, payload?: array<string, mixed>, label?: string}
     */
    public static function applyTransition(array $schema, array $record, string $transitionName): array
    {
        $workflow = $schema['workflows'] ?? null;
        if (! is_array($workflow) || ! is_array($workflow['transitions'] ?? null)) {
            return ['ok' => false, 'error' => 'This module does not define a workflow.'];
        }

        $cleanName = str_starts_with($transitionName, 'workflow:')
            ? substr($transitionName, strlen('workflow:'))
            : $transitionName;

        $field = (string) ($workflow['field'] ?? '');
        $current = self::toText($record[$field] ?? ($workflow['initial'] ?? ''));

        foreach ($workflow['transitions'] as $transition) {
            if (! is_array($transition) || ($transition['name'] ?? null) !== $cleanName) {
                continue;
            }
            $from = is_array($transition['from'] ?? null) ? $transition['from'] : [];
            if (! in_array('*', $from, true) && ! in_array($current, $from, true)) {
                return ['ok' => false, 'error' => "Transition [{$cleanName}] is not allowed from state [{$current}]."];
            }
            $to = (string) ($transition['to'] ?? '');
            $next = $record;
            $next[$field] = $to;
            $next = self::applyComputedFields($schema, $next);

            return [
                'ok' => true,
                'payload' => $next,
                'label' => (string) ($transition['label'] ?? $cleanName),
            ];
        }

        return ['ok' => false, 'error' => "Unknown workflow transition [{$cleanName}]."];
    }

    /**
     * @param  array<int, mixed>  $fields
     * @return array<int, array<string, mixed>>
     */
    private static function flattenLeafFields(array $fields): array
    {
        $out = [];
        foreach ($fields as $field) {
            if (! is_array($field)) {
                continue;
            }
            $kind = (string) ($field['kind'] ?? '');
            if (is_array($field['schema'] ?? null) && $kind !== 'repeater' && $kind !== 'builder') {
                array_push($out, ...self::flattenLeafFields($field['schema']));
            } else {
                $out[] = $field;
            }
        }

        return $out;
    }

    /**
     * @param  array<int, mixed>  $args
     * @param  callable(mixed): mixed  $eval
     */
    private static function evalSub(array $args, callable $eval): float
    {
        if ($args === []) {
            return 0.0;
        }
        $first = self::toNumber($eval($args[0]));
        if (count($args) === 1) {
            return -$first;
        }
        $acc = $first;
        for ($i = 1, $n = count($args); $i < $n; $i++) {
            $acc -= self::toNumber($eval($args[$i]));
        }

        return $acc;
    }

    /**
     * @param  array<int, mixed>  $args
     * @param  callable(mixed): mixed  $eval
     */
    private static function evalDiv(array $args, callable $eval): float
    {
        if (count($args) < 2) {
            return 0.0;
        }
        $acc = self::toNumber($eval($args[0]));
        for ($i = 1, $n = count($args); $i < $n; $i++) {
            $divisor = self::toNumber($eval($args[$i]));
            if ($divisor == 0.0) {
                return 0.0;
            }
            $acc /= $divisor;
        }

        return $acc;
    }

    /**
     * @param  array<int, mixed>  $args
     * @param  callable(mixed): mixed  $eval
     */
    private static function evalAnd(array $args, callable $eval): bool
    {
        foreach ($args as $child) {
            if (! self::toBool($eval($child))) {
                return false;
            }
        }

        return true;
    }

    /**
     * @param  array<int, mixed>  $args
     * @param  callable(mixed): mixed  $eval
     */
    private static function evalOr(array $args, callable $eval): bool
    {
        foreach ($args as $child) {
            if (self::toBool($eval($child))) {
                return true;
            }
        }

        return false;
    }

    /**
     * @param  array<int, mixed>  $args
     * @param  callable(mixed): mixed  $eval
     */
    private static function evalCoalesce(array $args, callable $eval): mixed
    {
        foreach ($args as $child) {
            $val = $eval($child);
            if ($val !== null && $val !== '') {
                return $val;
            }
        }

        return null;
    }

    private static function toNumber(mixed $value): float
    {
        if (is_int($value) || is_float($value)) {
            return is_finite((float) $value) ? (float) $value : 0.0;
        }
        if (is_bool($value)) {
            return $value ? 1.0 : 0.0;
        }
        if (is_string($value) && is_numeric(trim($value))) {
            return (float) trim($value);
        }

        return 0.0;
    }

    private static function toBool(mixed $value): bool
    {
        if (is_bool($value)) {
            return $value;
        }
        if (is_int($value) || is_float($value)) {
            return $value != 0;
        }
        if (is_string($value)) {
            $trimmed = strtolower(trim($value));

            return $trimmed !== '' && $trimmed !== '0' && $trimmed !== 'false';
        }
        if (is_array($value)) {
            return $value !== [];
        }

        return $value !== null;
    }

    private static function toText(mixed $value): string
    {
        if ($value === null) {
            return '';
        }
        if (is_bool($value)) {
            return $value ? 'true' : 'false';
        }
        if (is_scalar($value)) {
            return (string) $value;
        }

        return (string) json_encode($value, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
    }
}
