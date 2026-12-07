<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Grouped section layout component for forms and infolists.
 */
class Section extends Field
{
    private ?string $description = null;

    private int $columns = 1;

    private bool $collapsible = false;

    private bool $collapsed = false;

    /** @var array<int, Field> */
    private array $schema = [];

    public static function make(string $heading = ''): static
    {
        $instance = new static($heading, 'section');
        $instance->label = $heading;
        $instance->columnSpan = 12;

        return $instance;
    }

    public function description(string $description): static
    {
        $this->description = $description;

        return $this;
    }

    public function columns(int $columns): static
    {
        $this->columns = max(1, $columns);

        return $this;
    }

    public function collapsible(bool $collapsible = true): static
    {
        $this->collapsible = $collapsible;

        return $this;
    }

    public function collapsed(bool $collapsed = true): static
    {
        $this->collapsed = $collapsed;
        if ($collapsed) {
            $this->collapsible = true;
        }

        return $this;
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
        $data['collapsible'] = $this->collapsible;
        $data['collapsed'] = $this->collapsed;
        $data['schema'] = array_map(static fn (Field $field): array => $field->toArray(), $this->schema);

        if ($this->description !== null) {
            $data['description'] = $this->description;
        }

        return $data;
    }
}
