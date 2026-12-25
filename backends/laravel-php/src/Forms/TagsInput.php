<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Multi-tag string list input stored as JSON array.
 */
class TagsInput extends Field
{
    public static function make(string $name): static
    {
        return new static($name, 'tags_input');
    }

    public function getDefault(): mixed
    {
        return $this->hasDefault ? $this->default : [];
    }

    protected function kindValidationRules(): array
    {
        return ['array'];
    }
}
