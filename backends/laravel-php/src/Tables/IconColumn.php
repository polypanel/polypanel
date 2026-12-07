<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

/**
 * Displays a boolean checkmark/cross icon in a table column.
 */
class IconColumn extends Column
{
    public static function make(string $name): static
    {
        return new static($name);
    }

    public function boolean(): static
    {
        return $this;
    }

    protected function format(): array
    {
        return ['type' => 'boolean'];
    }
}
