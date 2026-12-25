<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

use PolyPanel\Support\Str;

/**
 * A single step inside a `Wizard` layout.
 */
class Step extends Field
{
    /** @var array<int, Field> */
    private array $schema = [];

    private int $columns = 1;

    private ?string $description = null;

    private ?string $icon = null;

    public static function make(string $label): static
    {
        $step = new static(Str::slug($label), 'step');
        $step->label = $label;

        return $step;
    }

    public function description(string $description): static
    {
        $this->description = $description;

        return $this;
    }

    public function icon(string $icon): static
    {
        $this->icon = $icon;

        return $this;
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
        if ($this->description !== null) {
            $data['description'] = $this->description;
        }
        if ($this->icon !== null) {
            $data['icon'] = $this->icon;
        }

        return $data;
    }
}
