<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Form schema definition: fields, layouts, defaults, and Laravel validation rule generation.
 */
class Form
{
    private int $columns = 1;

    /** @var array<int, Field> */
    private array $fields = [];

    public static function make(): static
    {
        return new static();
    }

    public function columns(int $columns): static
    {
        $this->columns = max(1, $columns);

        return $this;
    }

    /**
     * @param  array<int, Field>  $fields
     */
    public function schema(array $fields): static
    {
        $this->fields = $fields;

        return $this;
    }

    /**
     * A copy for a viewer with `$roles`: without the fields they can't view, and with the ones
     * they can't edit made read-only, so those are never validated or saved.
     *
     * @param  array<int, string>  $roles
     */
    public function forRoles(array $roles): static
    {
        $copy = clone $this;
        $copy->fields = self::restrict($this->fields, $roles);

        return $copy;
    }

    /**
     * @param  array<int, Field>  $fields
     * @param  array<int, string>  $roles
     * @return array<int, Field>
     */
    private static function restrict(array $fields, array $roles): array
    {
        $kept = [];
        foreach ($fields as $field) {
            if (! $field->isViewableBy($roles)) {
                continue;
            }
            $field = clone $field;
            if ($field->isLayout()) {
                $children = self::restrict($field->getChildFields(), $roles);
                match (true) {
                    $field instanceof Tabs => $field->tabs($children),
                    $field instanceof Wizard => $field->steps($children),
                    method_exists($field, 'schema') => $field->schema($children),
                    default => null,
                };
            } elseif (! $field->isEditableBy($roles)) {
                $field->readOnly();
            }
            $kept[] = $field;
        }

        return $kept;
    }

    /**
     * Returns all leaf (non-layout) fields recursively.
     *
     * @return array<int, Field>
     */
    public function flattenFields(): array
    {
        return self::flatten($this->fields);
    }

    /**
     * @param  array<int, Field>  $fields
     * @return array<int, Field>
     */
    private static function flatten(array $fields): array
    {
        $flat = [];
        foreach ($fields as $field) {
            if ($field->isLayout()) {
                $flat = array_merge($flat, self::flatten($field->getChildFields()));
            } else {
                $flat[] = $field;
            }
        }

        return $flat;
    }

    /**
     * Default record values for the create form.
     *
     * @return array<string, mixed>
     */
    public function defaults(): array
    {
        $defaults = [];
        foreach ($this->flattenFields() as $field) {
            $defaults[$field->getName()] = $field->getDefault();
        }

        return $defaults;
    }

    /**
     * Generates Laravel validation rules for visible, editable fields.
     *
     * @param  array<string, mixed>  $input
     * @return array<string, array<int, mixed>>
     */
    public function validationRules(
        array $input,
        string $table,
        string $primaryKey,
        mixed $ignoreId = null,
        bool $isUpdate = false,
    ): array {
        $rules = [];
        foreach ($this->flattenFields() as $field) {
            if ($field->isDisabled() || $field->isReadOnly() || ! $field->isVisibleFor($input)) {
                continue;
            }

            $fieldRules = $field->buildValidationRules($table, $primaryKey, $ignoreId, $isUpdate);
            if ($fieldRules !== []) {
                $rules[$field->getName()] = $fieldRules;
            }
        }

        return $rules;
    }

    /**
     * Serializes into the `FormSchema` contract in `types.ts`.
     *
     * @return array{columns: int, fields: array<int, array<string, mixed>>}
     */
    public function toSchema(): array
    {
        return [
            'columns' => $this->columns,
            'fields' => array_map(static fn (Field $field): array => $field->toArray(), $this->fields),
        ];
    }

    /**
     * Mirrors the form into a read-only infolist schema when a resource defines no explicit infolist.
     *
     * @return array{columns: int, fields: array<int, array<string, mixed>>}
     */
    public function toMirroredInfolistSchema(): array
    {
        return [
            'columns' => $this->columns,
            'fields' => self::mirrorFields($this->fields),
        ];
    }

    /**
     * @param  array<int, Field>  $fields
     * @return array<int, array<string, mixed>>
     */
    private static function mirrorFields(array $fields): array
    {
        $mirrored = [];
        foreach ($fields as $field) {
            if ($field->getKind() === 'password' || $field->getKind() === 'hidden') {
                continue;
            }

            $serialized = $field->toArray();

            if ($field->isLayout()) {
                $serialized['schema'] = self::mirrorFields($field->getChildFields());
                $mirrored[] = $serialized;

                continue;
            }

            $format = match ($field->getKind()) {
                'toggle', 'checkbox' => ['type' => 'boolean'],
                'date' => ['type' => 'date'],
                'date_time' => ['type' => 'date_time'],
                default => ['type' => 'text'],
            };

            $serialized['kind'] = 'entry';
            $serialized['entry'] = [
                'format' => $format,
                'copyable' => false,
            ];
            $mirrored[] = $serialized;
        }

        return $mirrored;
    }
}
