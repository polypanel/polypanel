<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Key-value dictionary input stored as JSON object.
 */
class KeyValue extends Field
{
    public static function make(string $name): static
    {
        return new static($name, 'key_value');
    }

    public function getDefault(): mixed
    {
        return $this->hasDefault ? $this->default : (object) [];
    }

    protected function kindValidationRules(): array
    {
        return ['array'];
    }
}
