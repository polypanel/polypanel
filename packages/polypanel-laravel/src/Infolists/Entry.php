<?php

declare(strict_types=1);

namespace PolyPanel\Infolists;

use PolyPanel\Forms\Field;

/**
 * Base class for read-only infolist entries on ViewRecord pages.
 */
abstract class Entry extends Field
{
    protected bool $copyable = false;

    protected ?int $limit = null;

    public function __construct(string $name)
    {
        parent::__construct($name, 'entry');
    }

    public function copyable(bool $copyable = true): static
    {
        $this->copyable = $copyable;

        return $this;
    }

    public function limit(int $limit): static
    {
        $this->limit = $limit;

        return $this;
    }

    /**
     * @return array<string, mixed>
     */
    abstract protected function entryFormat(): array;

    public function toArray(): array
    {
        $data = parent::toArray();

        $spec = [
            'format' => $this->entryFormat(),
            'copyable' => $this->copyable,
        ];
        if ($this->placeholder !== null) {
            $spec['placeholder'] = $this->placeholder;
        }
        if ($this->limit !== null) {
            $spec['limit'] = $this->limit;
        }

        $data['entry'] = $spec;

        return $data;
    }
}
