<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

use Illuminate\Database\Eloquent\Builder;

/**
 * Three-state boolean filter (all / yes / no).
 */
class TernaryFilter extends Filter
{
    public static function make(string $name): static
    {
        return new static($name);
    }

    public function apply(Builder $query, string $value): void
    {
        if ($value === 'true' || $value === '1') {
            $query->where($this->column, true);
        } elseif ($value === 'false' || $value === '0') {
            $query->where($this->column, false);
        }
    }

    public function indicator(string $value): ?string
    {
        if ($value === 'true' || $value === '1') {
            return "{$this->label}: Yes";
        }
        if ($value === 'false' || $value === '0') {
            return "{$this->label}: No";
        }

        return null;
    }

    public function toArray(): array
    {
        return [
            'name' => $this->name,
            'column' => $this->column,
            'label' => $this->label,
            'type' => 'ternary',
        ];
    }
}
