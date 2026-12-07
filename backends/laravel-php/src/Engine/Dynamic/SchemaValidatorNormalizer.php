<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Dynamic;

use Illuminate\Support\Facades\Hash;
use Illuminate\Support\Facades\Validator;
use Illuminate\Validation\Rule;
use Illuminate\Validation\ValidationException;
use PolyPanel\Engine\SchemaRecord;

/**
 * Compiles Laravel validation rules from a stored `CanonicalJsonSchema`, strips unknown fields,
 * respects `visibleWhen` conditions, and normalizes typed values.
 */
class SchemaValidatorNormalizer
{
    private const LAYOUT_KINDS = [
        'section', 'grid', 'flex', 'fieldset', 'tabs', 'tab', 'wizard', 'step',
    ];

    /**
     * Validates and normalizes submitted input against the stored schema.
     *
     * @param  array<string, mixed>  $input
     * @param  array<string, mixed>|null  $existingPayload
     * @return array<string, mixed>
     *
     * @throws ValidationException
     */
    public function validateAndNormalize(
        SchemaRecord $schemaRecord,
        array $input,
        bool $isUpdate = false,
        ?array $existingPayload = null,
    ): array {
        $fields = $this->flattenFormFields($schemaRecord->schema);
        $rules = [];
        $activeFields = [];

        foreach ($fields as $field) {
            $name = (string) ($field['name'] ?? '');
            if ($name === '') {
                continue;
            }

            if (($field['disabled'] ?? false) === true || ($field['readOnly'] ?? false) === true) {
                continue;
            }

            if (! $this->isVisible($field, $input)) {
                continue;
            }

            $activeFields[$name] = $field;
            $rules[$name] = $this->rulesForField($field, $isUpdate);
        }

        $validated = Validator::make($input, $rules)->validate();

        $normalized = [];
        foreach ($activeFields as $name => $field) {
            if (! array_key_exists($name, $validated)) {
                if ($isUpdate && $existingPayload !== null && array_key_exists($name, $existingPayload)) {
                    $normalized[$name] = $existingPayload[$name];
                }

                continue;
            }

            $value = $validated[$name];
            $kind = (string) ($field['kind'] ?? 'text');

            if ($kind === 'password') {
                if ($isUpdate && ($value === null || $value === '')) {
                    if ($existingPayload !== null && array_key_exists($name, $existingPayload)) {
                        $normalized[$name] = $existingPayload[$name];
                    }

                    continue;
                }
                if (is_string($value) && $value !== '') {
                    $normalized[$name] = Hash::make($value);
                }

                continue;
            }

            $normalized[$name] = $this->normalizeValue($kind, $value);
        }

        return $normalized;
    }

    /**
     * Extracts default values for every leaf form field.
     *
     * @param  array<string, mixed>  $schema
     * @return array<string, mixed>
     */
    public function defaults(array $schema): array
    {
        $defaults = [];
        foreach ($this->flattenFormFields($schema) as $field) {
            $name = (string) ($field['name'] ?? '');
            if ($name === '') {
                continue;
            }

            if (array_key_exists('default', $field)) {
                $defaults[$name] = $field['default'];
            } else {
                $kind = (string) ($field['kind'] ?? 'text');
                $defaults[$name] = match ($kind) {
                    'toggle', 'checkbox' => false,
                    'checkbox_list', 'tags_input', 'repeater', 'builder' => [],
                    default => ($field['multiple'] ?? false) ? [] : '',
                };
            }
        }

        return $defaults;
    }

    /**
     * Returns all leaf field definitions in a schema's form.
     *
     * @param  array<string, mixed>  $schema
     * @return array<int, array<string, mixed>>
     */
    public function flattenFormFields(array $schema): array
    {
        $fields = $schema['form']['fields'] ?? [];
        if (! is_array($fields)) {
            return [];
        }

        return $this->flatten($fields);
    }

    /**
     * @param  array<int, mixed>  $fields
     * @return array<int, array<string, mixed>>
     */
    private function flatten(array $fields): array
    {
        $result = [];
        foreach ($fields as $field) {
            if (! is_array($field)) {
                continue;
            }
            $kind = (string) ($field['kind'] ?? '');
            if (in_array($kind, self::LAYOUT_KINDS, true)) {
                if (isset($field['schema']) && is_array($field['schema'])) {
                    $result = array_merge($result, $this->flatten($field['schema']));
                }

                continue;
            }
            $result[] = $field;
        }

        return $result;
    }

    /**
     * @param  array<string, mixed>  $field
     * @param  array<string, mixed>  $input
     */
    private function isVisible(array $field, array $input): bool
    {
        $cond = $field['visibleWhen'] ?? null;
        if (! is_array($cond) || ! isset($cond['field'])) {
            return true;
        }

        $actual = $input[(string) $cond['field']] ?? null;
        $filled = (bool) ($cond['filled'] ?? false);
        $negate = (bool) ($cond['negate'] ?? false);

        if ($filled) {
            $matches = $actual !== null && $actual !== '' && $actual !== [];
        } else {
            $values = is_array($cond['values'] ?? null) ? $cond['values'] : [];
            $matches = false;
            foreach ($values as $expected) {
                if ((string) $actual === (string) $expected || $actual === $expected) {
                    $matches = true;
                    break;
                }
            }
        }

        return $negate ? ! $matches : $matches;
    }

    /**
     * @param  array<string, mixed>  $field
     * @return array<int, mixed>
     */
    private function rulesForField(array $field, bool $isUpdate): array
    {
        $kind = (string) ($field['kind'] ?? 'text');
        $required = (bool) ($field['required'] ?? false);
        $rules = [];

        if ($kind === 'password' && $isUpdate) {
            $rules[] = 'nullable';
        } elseif ($required) {
            $rules[] = 'required';
        } else {
            $rules[] = 'nullable';
        }

        if ($kind === 'email') {
            $rules[] = 'email';
        } elseif ($kind === 'number' || $kind === 'slider') {
            $rules[] = 'numeric';
            if (isset($field['min']) && is_numeric($field['min'])) {
                $rules[] = 'min:'.$field['min'];
            }
            if (isset($field['max']) && is_numeric($field['max'])) {
                $rules[] = 'max:'.$field['max'];
            }

            return $rules;
        } elseif ($kind === 'toggle' || $kind === 'checkbox') {
            $rules[] = 'boolean';

            return $rules;
        } elseif ($kind === 'date' || $kind === 'date_time') {
            $rules[] = 'date';

            return $rules;
        } elseif ($kind === 'select' || $kind === 'radio' || $kind === 'toggle_buttons') {
            if (($field['multiple'] ?? false) === true) {
                $rules[] = 'array';

                return $rules;
            }
            $options = is_array($field['options'] ?? null) ? $field['options'] : [];
            $allowed = [];
            foreach ($options as $opt) {
                if (is_array($opt) && isset($opt['value'])) {
                    $allowed[] = (string) $opt['value'];
                }
            }
            if ($allowed !== []) {
                $rules[] = Rule::in($allowed);
            }

            return $rules;
        } elseif (in_array($kind, ['text', 'textarea', 'password', 'code_editor', 'markdown_editor', 'rich_editor'], true)) {
            $rules[] = 'string';
            if (isset($field['minLength']) && is_numeric($field['minLength'])) {
                $rules[] = 'min:'.$field['minLength'];
            }
            if (isset($field['maxLength']) && is_numeric($field['maxLength'])) {
                $rules[] = 'max:'.$field['maxLength'];
            }
        }

        return $rules;
    }

    private function normalizeValue(string $kind, mixed $value): mixed
    {
        if ($value === null) {
            return null;
        }

        return match ($kind) {
            'toggle', 'checkbox' => filter_var($value, FILTER_VALIDATE_BOOLEAN),
            'number', 'slider' => is_numeric($value) ? (str_contains((string) $value, '.') ? (float) $value : (int) $value) : $value,
            default => $value,
        };
    }
}
