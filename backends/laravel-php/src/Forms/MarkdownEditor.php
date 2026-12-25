<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Markdown editor field.
 */
class MarkdownEditor extends Field
{
    public static function make(string $name): static
    {
        return new static($name, 'markdown_editor');
    }

    protected function kindValidationRules(): array
    {
        return ['string'];
    }
}
