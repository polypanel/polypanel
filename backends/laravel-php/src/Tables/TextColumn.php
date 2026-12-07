<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

/**
 * Displays text, badges, money, numbers, or dates in a table column.
 */
class TextColumn extends Column
{
    /** @var array<string, mixed> */
    private array $columnFormat = ['type' => 'text'];

    public static function make(string $name): static
    {
        return new static($name);
    }

    public function money(string $currency = 'USD'): static
    {
        $this->columnFormat = ['type' => 'money', 'currency' => $currency];

        return $this;
    }

    public function numeric(int $decimals = 0): static
    {
        $this->columnFormat = ['type' => 'number', 'decimals' => $decimals];

        return $this;
    }

    public function date(): static
    {
        $this->columnFormat = ['type' => 'date'];

        return $this;
    }

    public function dateTime(): static
    {
        $this->columnFormat = ['type' => 'date_time'];

        return $this;
    }

    public function since(): static
    {
        $this->columnFormat = ['type' => 'date_time'];
        $this->since = true;

        return $this;
    }

    /**
     * @param  array<string, string>  $colors
     */
    public function colors(array $colors): static
    {
        $pairs = [];
        foreach ($colors as $value => $color) {
            $pairs[] = [(string) $value, (string) $color];
        }
        $this->columnFormat = ['type' => 'badge', 'colors' => $pairs];

        return $this;
    }

    public function badge(): static
    {
        if (($this->columnFormat['type'] ?? null) !== 'badge') {
            $this->columnFormat = ['type' => 'badge', 'colors' => []];
        }

        return $this;
    }

    protected function format(): array
    {
        return $this->columnFormat;
    }
}
