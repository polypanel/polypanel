<?php

declare(strict_types=1);

namespace PolyPanel\Infolists;

/**
 * Infolist entry rendering an uploaded image from `_files`.
 */
class ImageEntry extends Entry
{
    private string $disk = 'public';

    private bool $circular = false;

    private int $size = 80;

    public static function make(string $name): static
    {
        return new static($name);
    }

    public function disk(string $disk): static
    {
        $this->disk = $disk;

        return $this;
    }

    public function getDisk(): string
    {
        return $this->disk;
    }

    public function circular(bool $circular = true): static
    {
        $this->circular = $circular;

        return $this;
    }

    public function size(int $pixels): static
    {
        $this->size = max(16, $pixels);

        return $this;
    }

    protected function entryFormat(): array
    {
        return [
            'type' => 'image',
            'circular' => $this->circular,
            'size' => $this->size,
        ];
    }
}
