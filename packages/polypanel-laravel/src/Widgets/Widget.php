<?php

declare(strict_types=1);

namespace PolyPanel\Widgets;

/**
 * Base class for dashboard widgets.
 */
abstract class Widget
{
    protected ?int $polling = null;

    public function polling(int $seconds): static
    {
        $this->polling = max(1, $seconds);

        return $this;
    }

    /**
     * Resolves the widget into the `Widget` contract in `types.ts`.
     *
     * @return array<string, mixed>
     */
    abstract public function resolve(int $id): array;
}
