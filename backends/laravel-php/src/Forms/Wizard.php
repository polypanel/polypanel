<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Multi-step wizard layout container holding `Step` children.
 */
class Wizard extends Field
{
    /** @var array<int, Step> */
    private array $steps = [];

    private bool $skippable = false;

    public static function make(string $name = 'wizard'): static
    {
        $wizard = new static($name, 'wizard');
        $wizard->columnSpan = 12;

        return $wizard;
    }

    /**
     * @param  array<int, Step>  $steps
     */
    public function steps(array $steps): static
    {
        $this->steps = array_values($steps);

        return $this;
    }

    public function skippable(bool $skippable = true): static
    {
        $this->skippable = $skippable;

        return $this;
    }

    public function getChildFields(): array
    {
        return $this->steps;
    }

    public function toArray(): array
    {
        $data = parent::toArray();
        $data['schema'] = array_map(static fn (Step $step): array => $step->toArray(), $this->steps);
        if ($this->skippable) {
            $data['skippable'] = true;
        }

        return $data;
    }
}
