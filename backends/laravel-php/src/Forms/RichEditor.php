<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Rich HTML editor with server-side sanitization keeping safe formatting tags only.
 */
class RichEditor extends Field
{
    /** @var array<int, string> */
    private array $toolbarButtons = [];

    private const ALLOWED_TAGS = '<p><br><strong><b><em><i><u><s><h1><h2><h3><h4><ul><ol><li><blockquote><a><code><pre><hr>';

    public static function make(string $name): static
    {
        return new static($name, 'rich_editor');
    }

    /**
     * @param  array<int, string>  $buttons
     */
    public function toolbarButtons(array $buttons): static
    {
        $this->toolbarButtons = array_values($buttons);

        return $this;
    }

    /**
     * Strips dangerous tags, event handler attributes, and `javascript:` URLs server-side.
     */
    public static function sanitize(string $html): string
    {
        // Remove <script> and <style> blocks with their contents first.
        $clean = (string) preg_replace('/<(script|style|iframe|object|embed)\b[^>]*>.*?<\/\1>/is', '', $html);
        $clean = strip_tags($clean, self::ALLOWED_TAGS);
        // Strip inline event handlers (onclick=, onerror=, etc.) and javascript: URIs.
        $clean = (string) preg_replace('/\s+on[a-z]+\s*=\s*(?:"[^"]*"|\'[^\']*\'|[^\s>]+)/i', '', $clean);
        $clean = (string) preg_replace('/href\s*=\s*(["\'])\s*javascript:[^"\']*\1/i', 'href="#"', $clean);

        return $clean;
    }

    protected function kindValidationRules(): array
    {
        return ['string'];
    }

    public function toArray(): array
    {
        $data = parent::toArray();
        if ($this->toolbarButtons !== []) {
            $data['toolbarButtons'] = $this->toolbarButtons;
        }

        return $data;
    }
}
