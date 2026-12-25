<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

use PolyPanel\Support\Str;

/**
 * Tabbed layout container holding `Tab` children.
 */
class Tabs extends Field
{
    /** @var array<int, Tab> */
    private array $tabs = [];

    public static function make(string $label = 'Tabs'): static
    {
        $tabs = new static(Str::slug($label), 'tabs');
        $tabs->label = $label;
        $tabs->columnSpan = 12;

        return $tabs;
    }

    /**
     * @param  array<int, Tab>  $tabs
     */
    public function tabs(array $tabs): static
    {
        $this->tabs = array_values($tabs);

        return $this;
    }

    public function getChildFields(): array
    {
        return $this->tabs;
    }

    public function toArray(): array
    {
        $data = parent::toArray();
        $data['schema'] = array_map(static fn (Tab $tab): array => $tab->toArray(), $this->tabs);

        return $data;
    }
}
