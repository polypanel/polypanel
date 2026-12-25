<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Block-based content builder field stored as JSON.
 */
class Builder extends Field
{
    /** @var array<int, Block> */
    private array $blocks = [];

    private ?int $minItems = null;

    private ?int $maxItems = null;

    private ?string $addActionLabel = null;

    public static function make(string $name): static
    {
        return new static($name, 'builder');
    }

    /**
     * @param  array<int, Block>  $blocks
     */
    public function blocks(array $blocks): static
    {
        $this->blocks = array_values($blocks);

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
        $data['blocks'] = array_map(static fn (Block $block): array => $block->toArray(), $this->blocks);

        if ($this->minItems !== null) {
            $data['minItems'] = $this->minItems;
        }
        if ($this->maxItems !== null) {
            $data['maxItems'] = $this->maxItems;
        }
        if ($this->addActionLabel !== null) {
            $data['addActionLabel'] = $this->addActionLabel;
        }

        return $data;
    }
}
