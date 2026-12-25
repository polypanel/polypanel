<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * File and image upload field backed by Laravel's `Storage::disk()`.
 */
class FileUpload extends Field
{
    private string $disk = 'public';

    private string $directory = 'uploads';

    private bool $multiple = false;

    private bool $image = false;

    /** @var array<int, string> */
    private array $acceptedFileTypes = [];

    /** Maximum file size in kilobytes. */
    private ?int $maxSize = null;

    public static function make(string $name): static
    {
        return new static($name, 'file_upload');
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

    public function directory(string $directory): static
    {
        $this->directory = trim($directory, '/');

        return $this;
    }

    public function getDirectory(): string
    {
        return $this->directory;
    }

    public function multiple(bool $multiple = true): static
    {
        $this->multiple = $multiple;

        return $this;
    }

    public function isMultiple(): bool
    {
        return $this->multiple;
    }

    public function image(bool $image = true): static
    {
        $this->image = $image;
        if ($image && $this->acceptedFileTypes === []) {
            $this->acceptedFileTypes = ['image/*'];
        }

        return $this;
    }

    public function isImage(): bool
    {
        return $this->image;
    }

    /**
     * @param  array<int, string>  $types
     */
    public function acceptedFileTypes(array $types): static
    {
        $this->acceptedFileTypes = array_values($types);

        return $this;
    }

    /**
     * @return array<int, string>
     */
    public function getAcceptedFileTypes(): array
    {
        return $this->acceptedFileTypes;
    }

    /**
     * Maximum file size in kilobytes.
     */
    public function maxSize(int $kilobytes): static
    {
        $this->maxSize = max(1, $kilobytes);

        return $this;
    }

    public function getMaxSize(): ?int
    {
        return $this->maxSize;
    }

    public function getDefault(): mixed
    {
        if ($this->hasDefault) {
            return $this->default;
        }

        return $this->multiple ? [] : null;
    }

    protected function kindValidationRules(): array
    {
        return $this->multiple ? ['array'] : ['string'];
    }

    public function toArray(): array
    {
        $upload = [
            'multiple' => $this->multiple,
            'image' => $this->image,
        ];
        if ($this->acceptedFileTypes !== []) {
            $upload['accept'] = $this->acceptedFileTypes;
        }
        if ($this->maxSize !== null) {
            $upload['maxSize'] = $this->maxSize;
        }

        $data = parent::toArray();
        $data['upload'] = $upload;

        return $data;
    }
}
