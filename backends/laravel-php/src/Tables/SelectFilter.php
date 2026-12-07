<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

use Illuminate\Database\Eloquent\Builder;

/**
 * Dropdown select filter for single or multiple option values.
 */
class SelectFilter extends Filter
{
    /** @var array<int, array{value: string, label: string}> */
    private array $options = [];

    private ?string $placeholder = null;

    private bool $multiple = false;

    public static function make(string $name): static
    {
        return new static($name);
    }

    /**
     * @param  array<string|int, string>  $options
     */
    public function options(array $options): static
    {
        $this->options = [];
        foreach ($options as $value => $label) {
            $this->options[] = ['value' => (string) $value, 'label' => (string) $label];
        }

        return $this;
    }

    public function placeholder(string $placeholder): static
    {
        $this->placeholder = $placeholder;

        return $this;
    }

    public function multiple(bool $multiple = true): static
    {
        $this->multiple = $multiple;

        return $this;
    }

    public function apply(Builder $query, string $value): void
    {
        if ($this->multiple) {
            $values = array_values(array_filter(explode(',', $value), static fn (string $v): bool => $v !== ''));
            if ($values !== []) {
                $query->whereIn($this->column, $values);
            }

            return;
        }

        $query->where($this->column, $value);
    }

    public function indicator(string $value): ?string
    {
        $labels = [];
        foreach ($this->options as $opt) {
            $labels[$opt['value']] = $opt['label'];
        }

        if ($this->multiple) {
            $selected = array_map(
                static fn (string $v): string => $labels[$v] ?? $v,
                array_filter(explode(',', $value), static fn (string $v): bool => $v !== '')
            );

            return "{$this->label}: ".implode(', ', $selected);
        }

        $display = $labels[$value] ?? $value;

        return "{$this->label}: {$display}";
    }

    public function toArray(): array
    {
        $data = [
            'name' => $this->name,
            'column' => $this->column,
            'label' => $this->label,
            'type' => 'select',
            'options' => $this->options,
        ];

        if ($this->placeholder !== null) {
            $data['placeholder'] = $this->placeholder;
        }
        if ($this->multiple) {
            $data['multiple'] = true;
        }

        return $data;
    }
}
