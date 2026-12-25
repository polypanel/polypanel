<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

/**
 * Table column rendering an uploaded image thumbnail from `_files`.
 */
class ImageColumn extends Column
{
    private string $disk = 'public';

    private bool $circular = false;

    private int $size = 40;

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

    protected function format(): array
    {
        return [
            'type' => 'image',
            'circular' => $this->circular,
            'size' => $this->size,
        ];
    }
}
