<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Multi-choice checkbox list field stored as JSON array.
 */
class CheckboxList extends Field
{
    /** @var array<int, array{value: string, label: string}> */
    private array $options = [];

    private int $columns = 1;

    public static function make(string $name): static
    {
        return new static($name, 'checkbox_list');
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

    public function columns(int $columns): static
    {
        $this->columns = max(1, $columns);

        return $this;
    }

    public function getDefault(): mixed
    {
        return $this->hasDefault ? $this->default : [];
    }

    protected function kindValidationRules(): array
    {
        return ['array'];
    }

    public function toArray(): array
    {
        $data = parent::toArray();
        $data['options'] = $this->options;
        $data['columns'] = $this->columns;

        return $data;
    }
}
