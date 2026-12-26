<?php

declare(strict_types=1);

namespace PolyPanel\Infolists;

use PolyPanel\Forms\Field;

/**
 * Read-only infolist schema for ViewRecord pages.
 */
class Infolist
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
     * @param  array<int, Field>  $entries
     */
    public function schema(array $entries): static
    {
        $this->fields = $entries;

        return $this;
    }

    /**
     * @return array<int, Field>
     */
    public function getEntries(): array
    {
        return $this->fields;
    }

    /**
     * @return array<int, Field>
     */
    public function flattenEntries(): array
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
     * @return array{columns: int, fields: array<int, array<string, mixed>>}
     */
    public function toSchema(): array
    {
        return [
            'columns' => $this->columns,
            'fields' => array_map(static fn (Field $field): array => $field->toArray(), $this->fields),
        ];
    }
}
