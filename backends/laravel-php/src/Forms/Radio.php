<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

use Illuminate\Validation\Rule;

/**
 * Radio button group field.
 */
class Radio extends Field
{
    /** @var array<int, array{value: string, label: string}> */
    private array $options = [];

    private bool $inline = false;

    public static function make(string $name): static
    {
        return new static($name, 'radio');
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

    public function inline(bool $inline = true): static
    {
        $this->inline = $inline;

        return $this;
    }

    protected function kindValidationRules(): array
    {
        $values = array_map(static fn (array $opt): string => $opt['value'], $this->options);

        return $values !== [] ? [Rule::in($values)] : [];
    }

    public function toArray(): array
    {
        $data = parent::toArray();
        $data['options'] = $this->options;
        $data['inline'] = $this->inline;

        return $data;
    }
}
