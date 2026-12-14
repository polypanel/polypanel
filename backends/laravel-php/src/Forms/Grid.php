<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Multi-column grid layout component for forms and infolists.
 */
class Grid extends Field
{
    private int $columns;

    /** @var array<int, Field> */
    private array $schema = [];

    public static function make(int $columns = 2): static
    {
        $instance = new static('grid', 'grid');
        $instance->label = '';
        $instance->columns = max(1, $columns);
        $instance->columnSpan = 12;

        return $instance;
    }

    /**
     * @param  array<int, Field>  $fields
     */
    public function schema(array $fields): static
    {
        $this->schema = $fields;

        return $this;
    }

    public function getChildFields(): array
    {
        return $this->schema;
    }

    public function toArray(): array
    {
        $data = parent::toArray();
        $data['columns'] = $this->columns;
        $data['schema'] = array_map(static fn (Field $field): array => $field->toArray(), $this->schema);

        return $data;
    }
}
