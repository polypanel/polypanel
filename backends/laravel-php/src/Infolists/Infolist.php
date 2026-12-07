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
