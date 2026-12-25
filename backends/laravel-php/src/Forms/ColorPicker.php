<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Hex color picker input.
 */
class ColorPicker extends Field
{
    public static function make(string $name): static
    {
        return new static($name, 'color_picker');
    }

    protected function kindValidationRules(): array
    {
        return ['string', 'max:32'];
    }
}
