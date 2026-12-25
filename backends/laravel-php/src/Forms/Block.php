<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

use PolyPanel\Support\Str;

/**
 * A block type definition inside a `Builder` field.
 */
class Block
{
    private string $name;

    private string $label;

    private ?string $icon = null;

    private int $columns = 1;

    /** @var array<int, Field> */
    private array $schema = [];

    private function __construct(string $name)
    {
        $this->name = $name;
        $this->label = Str::headline($name);
    }

    public static function make(string $name): static
    {
        return new static($name);
    }

    public function label(string $label): static
    {
        $this->label = $label;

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

    /**
     * @return array<string, mixed>
     */
    public function toArray(): array
    {
        return [
            'name' => $this->name,
            'label' => $this->label,
            'icon' => $this->icon,
            'columns' => $this->columns,
            'schema' => array_map(static fn (Field $field): array => $field->toArray(), $this->schema),
        ];
    }
}
