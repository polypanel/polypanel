<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Multi-line textarea form field.
 */
class Textarea extends Field
{
    private ?int $rows = null;

    private ?int $minLength = null;

    private ?int $maxLength = null;

    public static function make(string $name): static
    {
        return new static($name, 'textarea');
    }

    public function rows(int $rows): static
    {
        $this->rows = max(1, $rows);

        return $this;
    }

    public function minLength(int $length): static
    {
        $this->minLength = $length;

        return $this;
    }

    public function maxLength(int $length): static
    {
        $this->maxLength = $length;

        return $this;
    }

    protected function kindValidationRules(): array
    {
        $rules = ['string'];
        if ($this->minLength !== null) {
            $rules[] = 'min:'.$this->minLength;
        }
        if ($this->maxLength !== null) {
            $rules[] = 'max:'.$this->maxLength;
        }

        return $rules;
    }

    public function toArray(): array
    {
        $data = parent::toArray();

        if ($this->rows !== null) {
            $data['rows'] = $this->rows;
        }
        if ($this->minLength !== null) {
            $data['minLength'] = $this->minLength;
        }
        if ($this->maxLength !== null) {
            $data['maxLength'] = $this->maxLength;
        }

        return $data;
    }
}
