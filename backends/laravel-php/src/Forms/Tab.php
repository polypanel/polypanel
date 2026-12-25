<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

use PolyPanel\Support\Str;

/**
 * Single tab container inside a `Tabs` layout.
 */
class Tab extends Field
{
    /** @var array<int, Field> */
    private array $schema = [];

    private int $columns = 1;

    private ?string $icon = null;

    public static function make(string $label): static
    {
        $tab = new static(Str::slug($label), 'tab');
        $tab->label = $label;

        return $tab;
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
        if ($this->icon !== null) {
            $data['icon'] = $this->icon;
        }

        return $data;
    }
}
