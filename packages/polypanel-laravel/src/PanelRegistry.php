<?php

declare(strict_types=1);

namespace PolyPanel;

use InvalidArgumentException;

/**
 * Holds all PolyPanel panels registered in the Laravel application.
 */
class PanelRegistry
{
    /** @var array<string, Panel> */
    private array $panels = [];

    public function register(Panel $panel): void
    {
        if (isset($this->panels[$panel->id()])) {
            throw new InvalidArgumentException("A PolyPanel panel with id [{$panel->id()}] is already registered.");
        }

        foreach ($this->panels as $existing) {
            if ($existing->getPath() === $panel->getPath()) {
                throw new InvalidArgumentException("Two PolyPanel panels cannot share the path [{$panel->getPath()}].");
            }
        }

        $this->panels[$panel->id()] = $panel;
    }

    public function get(string $id): Panel
    {
        if (! isset($this->panels[$id])) {
            throw new InvalidArgumentException("PolyPanel panel [{$id}] is not registered.");
        }

        return $this->panels[$id];
    }

    /**
     * @return array<string, Panel>
     */
    public function all(): array
    {
        return $this->panels;
    }
}
