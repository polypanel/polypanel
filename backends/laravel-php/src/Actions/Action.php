<?php

declare(strict_types=1);

namespace PolyPanel\Actions;

use Closure;
use Illuminate\Contracts\Auth\Authenticatable;
use Illuminate\Database\Eloquent\Model;
use PolyPanel\Forms\Field;
use PolyPanel\Forms\Form;
use PolyPanel\Support\Str;

/**
 * Declarative record, bulk, or header action with optional confirmation,
 * modal/slide-over form, keyboard shortcuts, and `Action::replicate()` support.
 */
class Action
{
    private string $name;

    private string $label;

    private ?string $icon = null;

    private string $color = 'primary';

    private bool $requiresConfirmation = false;

    private ?string $modalHeading = null;

    private ?string $modalDescription = null;

    private ?string $modalSubmitLabel = null;

    private bool $deselect = true;

    private ?Form $form = null;

    /** @var array<int, string> */
    private array $keyBindings = [];

    private bool $replicate = false;

    /** @var array<int, string> */
    private array $excludeAttributes = [];

    private ?string $style = null;

    private bool $slideOver = false;

    private ?string $modalWidth = null;

    private ?string $successNotification = null;

    private ?Closure $visibleCallback = null;

    private ?Closure $handler = null;

    /** @var array{id: int, label: string, icon: string, color: string, button: bool}|null */
    private ?array $groupMeta = null;

    private function __construct(string $name)
    {
        $this->name = $name;
        $this->label = Str::headline($name);
    }

    public static function make(string $name): static
    {
        return new static($name);
    }

    public static function replicate(string $name = 'replicate'): static
    {
        $action = new static($name);
        $action->replicate = true;
        $action->label = 'Replicate';
        $action->icon = 'document-duplicate';
        $action->color = 'gray';

        return $action;
    }

    public function getName(): string
    {
        return $this->name;
    }

    public function getLabel(): string
    {
        return $this->label;
    }

    public function isReplicate(): bool
    {
        return $this->replicate;
    }

    /**
     * @param  array<int, string>  $attributes
     */
    public function excludeAttributes(array $attributes): static
    {
        $this->excludeAttributes = $attributes;

        return $this;
    }

    /**
     * @return array<int, string>
     */
    public function getExcludeAttributes(): array
    {
        return $this->excludeAttributes;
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

    public function requiresConfirmation(bool $requires = true): static
    {
        $this->requiresConfirmation = $requires;

        return $this;
    }

    public function modalHeading(string $heading): static
    {
        $this->modalHeading = $heading;

        return $this;
    }

    public function modalDescription(string $description): static
    {
        $this->modalDescription = $description;

        return $this;
    }

    public function modalSubmitLabel(string $label): static
    {
        $this->modalSubmitLabel = $label;

        return $this;
    }

    public function deselectRecordsAfterCompletion(bool $deselect = true): static
    {
        $this->deselect = $deselect;

        return $this;
    }

    /**
     * @param  array<int, Field>|Form  $form
     */
    public function form(array|Form $form): static
    {
        $this->form = $form instanceof Form ? $form : Form::make()->schema($form);

        return $this;
    }

    public function getForm(): ?Form
    {
        return $this->form;
    }

    /**
     * @param  array<int, string>  $bindings
     */
    public function keyBindings(array $bindings): static
    {
        $this->keyBindings = array_values($bindings);

        return $this;
    }

    public function button(): static
    {
        $this->style = 'button';

        return $this;
    }

    public function link(): static
    {
        $this->style = 'link';

        return $this;
    }

    public function iconButton(): static
    {
        $this->style = 'icon';

        return $this;
    }

    public function slideOver(bool $slideOver = true): static
    {
        $this->slideOver = $slideOver;

        return $this;
    }

    public function modalWidth(string $width): static
    {
        $this->modalWidth = $width;

        return $this;
    }

    public function successNotification(string $message): static
    {
        $this->successNotification = $message;

        return $this;
    }

    public function getSuccessNotification(): string
    {
        return $this->successNotification ?? "{$this->label} completed.";
    }

    /**
     * @param  Closure(Model, ?Authenticatable): bool  $callback
     */
    public function visible(Closure $callback): static
    {
        $this->visibleCallback = $callback;

        return $this;
    }

    public function isVisible(?Model $record, ?Authenticatable $user): bool
    {
        if ($this->visibleCallback === null) {
            return true;
        }

        return (bool) ($this->visibleCallback)($record, $user);
    }

    /**
     * @param  Closure(ActionContext): mixed  $callback
     */
    public function action(Closure $callback): static
    {
        $this->handler = $callback;

        return $this;
    }

    public function getHandler(): ?Closure
    {
        return $this->handler;
    }

    /**
     * @param  array{id: int, label: string, icon: string, color: string, button: bool}  $meta
     * @internal
     */
    public function withGroupMeta(array $meta): static
    {
        $clone = clone $this;
        $clone->groupMeta = $meta;

        return $clone;
    }

    /**
     * Serializes into the `ActionSchema` contract in `types.ts`.
     *
     * @return array<string, mixed>
     */
    public function toArray(): array
    {
        $schema = [
            'name' => $this->name,
            'label' => $this->label,
            'icon' => $this->icon,
            'color' => $this->color,
            'requiresConfirmation' => $this->requiresConfirmation,
            'modalHeading' => $this->modalHeading ?? $this->label,
            'modalDescription' => $this->modalDescription,
            'modalSubmitLabel' => $this->modalSubmitLabel ?? ($this->requiresConfirmation ? 'Confirm' : $this->label),
            'deselect' => $this->deselect,
            'form' => $this->form?->toSchema(),
            'replicate' => $this->replicate,
            'style' => $this->style,
            'slideOver' => $this->slideOver,
            'modalWidth' => $this->modalWidth,
            'group' => $this->groupMeta,
        ];

        if ($this->keyBindings !== []) {
            $schema['keyBindings'] = $this->keyBindings;
        }

        return $schema;
    }
}
