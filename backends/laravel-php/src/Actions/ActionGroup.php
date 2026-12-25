<?php

declare(strict_types=1);

namespace PolyPanel\Actions;

/**
 * Groups multiple `Action`s under a single dropdown menu button.
 */
class ActionGroup
{
    /** @var array<int, Action> */
    private array $actions;

    private string $label = 'Actions';

    private string $icon = 'ellipsis-vertical';

    private string $color = 'gray';

    private bool $button = false;

    /**
     * @param  array<int, Action>  $actions
     */
    private function __construct(array $actions)
    {
        $this->actions = array_values($actions);
    }

    /**
     * @param  array<int, Action>  $actions
     */
    public static function make(array $actions): static
    {
        return new static($actions);
    }

    public function label(string $label): static
    {
        $this->label = $label;

        return $this;
    }

    public function icon(string $icon): static
    {
        $this->icon = $icon;

        return $this;
    }

    public function color(string $color): static
    {
        $this->color = $color;

        return $this;
    }

    public function button(bool $button = true): static
    {
        $this->button = $button;

        return $this;
    }

    /**
     * Expands the group into individual actions tagged with shared `ActionGroupSchema` metadata.
     *
     * @return array<int, Action>
     */
    public function expand(int $groupId): array
    {
        $meta = [
            'id' => $groupId,
            'label' => $this->label,
            'icon' => $this->icon,
            'color' => $this->color,
            'button' => $this->button,
        ];

        return array_map(
            static fn (Action $action): Action => $action->withGroupMeta($meta),
            $this->actions
        );
    }
}
