<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Compile;

use PolyPanel\Forms\Form;
use PolyPanel\Infolists\Infolist;
use PolyPanel\PanelRegistry;
use PolyPanel\Tables\Table;

/**
 * Scans all registered Panels and Resources and compiles each into a canonical JSON schema.
 */
class PanelResourceScanner implements SchemaScanner
{
    public function __construct(private readonly PanelRegistry $panels) {}

    public function name(): string
    {
        return 'Panel resources';
    }

    public function scan(): array
    {
        $compiled = [];

        foreach ($this->panels->all() as $panel) {
            foreach ($panel->getResources() as $resource) {
                $form = $resource->form(Form::make());
                $table = $resource->table(Table::make());
                $infolist = $resource->infolist(Infolist::make());

                $key = "{$panel->id()}.{$resource->slug()}";

                $compiled[$key] = [
                    'panel' => $panel->id(),
                    'resource' => [
                        'slug' => $resource->slug(),
                        'label' => $resource->label(),
                        'pluralLabel' => $resource->pluralLabel(),
                        'table' => $resource->tableName(),
                        'primaryKey' => $resource->primaryKey(),
                        'navigationIcon' => $resource->navigationIcon(),
                        'navigationGroup' => $resource->navigationGroup(),
                        'recordTitleAttribute' => $resource->recordTitleAttribute(),
                        'softDeletes' => $resource->softDeletes(),
                        'simple' => $resource->simple(),
                    ],
                    'form' => $form->toSchema(),
                    'table' => $table->toSchema($resource->softDeletes()),
                    'infolist' => $infolist !== null
                        ? $infolist->toSchema()
                        : $form->toMirroredInfolistSchema(),
                ];
            }
        }

        return $compiled;
    }
}
