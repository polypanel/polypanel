<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Single-line text, email, password, or numeric input field.
 */
class TextInput extends Field
{
    private ?int $minLength = null;

    private ?int $maxLength = null;

    private ?float $min = null;

    private ?float $max = null;

    private ?float $step = null;

    private ?string $prefix = null;

    private ?string $suffix = null;

    private ?string $prefixIcon = null;

    private ?string $suffixIcon = null;

    private bool $revealable = false;

    private ?string $mask = null;

    private ?string $autocomplete = null;

    public static function make(string $name): static
    {
        return new static($name, 'text');
    }

    public function email(): static
    {
        $this->kind = 'email';

        return $this;
    }

    public function password(): static
    {
        $this->kind = 'password';

        return $this;
    }

    public function numeric(): static
    {
        $this->kind = 'number';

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

    public function minValue(float|int $min): static
    {
        $this->min = (float) $min;

        return $this;
    }

    public function maxValue(float|int $max): static
    {
        $this->max = (float) $max;

        return $this;
    }

    public function step(float|int $step): static
    {
        $this->step = (float) $step;

        return $this;
    }

    public function prefix(string $prefix): static
    {
        $this->prefix = $prefix;

        return $this;
    }

    public function suffix(string $suffix): static
    {
        $this->suffix = $suffix;

        return $this;
    }

    public function prefixIcon(string $icon): static
    {
        $this->prefixIcon = $icon;

        return $this;
    }

    public function suffixIcon(string $icon): static
    {
        $this->suffixIcon = $icon;

        return $this;
    }

    public function revealable(bool $revealable = true): static
    {
        $this->revealable = $revealable;

        return $this;
    }

    public function mask(string $mask): static
    {
        $this->mask = $mask;

        return $this;
    }

    public function autocomplete(string $autocomplete): static
    {
        $this->autocomplete = $autocomplete;

        return $this;
    }

    protected function kindValidationRules(): array
    {
        $rules = [];

        if ($this->kind === 'email') {
            $rules[] = 'email';
        } elseif ($this->kind === 'number') {
            $rules[] = 'numeric';
            if ($this->min !== null) {
                $rules[] = 'min:'.$this->min;
            }
            if ($this->max !== null) {
                $rules[] = 'max:'.$this->max;
            }

            return $rules;
        } else {
            $rules[] = 'string';
        }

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

        if ($this->minLength !== null) {
            $data['minLength'] = $this->minLength;
        }
        if ($this->maxLength !== null) {
            $data['maxLength'] = $this->maxLength;
        }
        if ($this->min !== null) {
            $data['min'] = $this->min;
        }
        if ($this->max !== null) {
            $data['max'] = $this->max;
        }
        if ($this->step !== null) {
            $data['step'] = $this->step;
        }
        if ($this->prefix !== null) {
            $data['prefix'] = $this->prefix;
        }
        if ($this->suffix !== null) {
            $data['suffix'] = $this->suffix;
        }
        if ($this->prefixIcon !== null) {
            $data['prefixIcon'] = $this->prefixIcon;
        }
        if ($this->suffixIcon !== null) {
            $data['suffixIcon'] = $this->suffixIcon;
        }
        if ($this->revealable) {
            $data['revealable'] = true;
        }
        if ($this->mask !== null) {
            $data['mask'] = $this->mask;
        }
        if ($this->autocomplete !== null) {
            $data['autocomplete'] = $this->autocomplete;
        }

        return $data;
    }
}
