<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Repeatable list of structured items stored as JSON.
 */
class Repeater extends Field
{
    /** @var array<int, Field> */
    private array $schema = [];

    private int $columns = 1;

    private ?int $minItems = null;

    private ?int $maxItems = null;

    private ?string $addActionLabel = null;

    private bool $cloneable = false;

    private ?string $itemLabel = null;

    private bool $table = false;

    public static function make(string $name): static
    {
        return new static($name, 'repeater');
    }

    /**
     * @param  array<int, Field>  $fields
     */
    public function schema(array $fields): static
    {
        $this->schema = $fields;

        return $this;
    }

    public function columns(int $columns): static
    {
        $this->columns = max(1, $columns);

        return $this;
    }

    public function minItems(int $min): static
    {
        $this->minItems = max(0, $min);

        return $this;
    }

    public function maxItems(int $max): static
    {
        $this->maxItems = max(1, $max);

        return $this;
    }

    public function addActionLabel(string $label): static
    {
        $this->addActionLabel = $label;

        return $this;
    }

    public function cloneable(bool $cloneable = true): static
    {
        $this->cloneable = $cloneable;

        return $this;
    }

    public function itemLabel(string $template): static
    {
        $this->itemLabel = $template;

        return $this;
    }

    public function table(bool $table = true): static
    {
        $this->table = $table;

        return $this;
    }

    public function getDefault(): mixed
    {
        return $this->hasDefault ? $this->default : [];
    }

    protected function kindValidationRules(): array
    {
        $rules = ['array'];
        if ($this->minItems !== null) {
            $rules[] = 'min:'.$this->minItems;
        }
        if ($this->maxItems !== null) {
            $rules[] = 'max:'.$this->maxItems;
        }

        return $rules;
    }

    public function toArray(): array
    {
        $data = parent::toArray();
        $data['columns'] = $this->columns;
        $data['schema'] = array_map(static fn (Field $field): array => $field->toArray(), $this->schema);

        if ($this->minItems !== null) {
            $data['minItems'] = $this->minItems;
        }
        if ($this->maxItems !== null) {
            $data['maxItems'] = $this->maxItems;
        }
        if ($this->addActionLabel !== null) {
            $data['addActionLabel'] = $this->addActionLabel;
        }
        if ($this->cloneable) {
            $data['cloneable'] = true;
        }
        if ($this->itemLabel !== null) {
            $data['itemLabel'] = $this->itemLabel;
        }
        if ($this->table) {
            $data['table'] = true;
        }

        return $data;
    }
}
