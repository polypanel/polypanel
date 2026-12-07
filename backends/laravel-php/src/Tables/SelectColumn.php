<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

use Illuminate\Validation\Rule;

/**
 * Inline editable select column.
 */
class SelectColumn extends Column
{
    /** @var array<int, array{value: string, label: string}> */
    private array $options = [];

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

    public function isEditable(): bool
    {
        return true;
    }

    public function editableValidationRules(): array
    {
        $values = array_map(static fn (array $opt): string => $opt['value'], $this->options);

        return ['required', Rule::in($values)];
    }

    protected function format(): array
    {
        return ['type' => 'select', 'options' => $this->options];
    }
}
