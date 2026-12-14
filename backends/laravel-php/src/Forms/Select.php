<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

use Illuminate\Validation\Rule;

/**
 * Dropdown select field with static or Eloquent-loaded options.
 */
class Select extends Field
{
    /** @var array<int, array{value: string, label: string}> */
    private array $options = [];

    private bool $numericOptions = false;

    private bool $searchable = false;

    private bool $multiple = false;

    public static function make(string $name): static
    {
        return new static($name, 'select');
    }

    /**
     * @param  array<string|int, string>  $options
     */
    public function options(array $options): static
    {
        $this->options = [];
        $allNumeric = $options !== [];

        foreach ($options as $value => $label) {
            if (! is_int($value)) {
                $allNumeric = false;
            }
            $this->options[] = [
                'value' => (string) $value,
                'label' => (string) $label,
            ];
        }

        $this->numericOptions = $allNumeric;

        return $this;
    }

    /**
     * @return array<int, array{value: string, label: string}>
     */
    public function getOptions(): array
    {
        return $this->options;
    }

    public function searchable(bool $searchable = true): static
    {
        $this->searchable = $searchable;

        return $this;
    }

    public function multiple(bool $multiple = true): static
    {
        $this->multiple = $multiple;

        return $this;
    }

    public function getDefault(): mixed
    {
        if ($this->hasDefault) {
            return $this->default;
        }

        return $this->multiple ? [] : '';
    }

    protected function kindValidationRules(): array
    {
        $values = array_map(static fn (array $opt): string => $opt['value'], $this->options);

        if ($this->multiple) {
            return ['array'];
        }

        if ($values !== []) {
            return [Rule::in($values)];
        }

        return [];
    }

    public function toArray(): array
    {
        $data = parent::toArray();
        $data['options'] = $this->options;
        $data['numericOptions'] = $this->numericOptions;

        if ($this->searchable) {
            $data['searchable'] = true;
        }
        if ($this->multiple) {
            $data['multiple'] = true;
        }

        return $data;
    }
}
