<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Fixtures;

use Illuminate\Database\Eloquent\Model;
use PolyPanel\Actions\Action;
use PolyPanel\Actions\ActionContext;
use PolyPanel\Actions\ActionGroup;
use PolyPanel\Forms\Block;
use PolyPanel\Forms\Builder;
use PolyPanel\Forms\CheckboxList;
use PolyPanel\Forms\ColorPicker;
use PolyPanel\Forms\FileUpload;
use PolyPanel\Forms\Form;
use PolyPanel\Forms\KeyValue;
use PolyPanel\Forms\MarkdownEditor;
use PolyPanel\Forms\Radio;
use PolyPanel\Forms\Repeater;
use PolyPanel\Forms\RichEditor;
use PolyPanel\Forms\Select;
use PolyPanel\Forms\Step;
use PolyPanel\Forms\Tab;
use PolyPanel\Forms\Tabs;
use PolyPanel\Forms\TagsInput;
use PolyPanel\Forms\TextInput;
use PolyPanel\Forms\Wizard;
use PolyPanel\Infolists\ImageEntry;
use PolyPanel\Infolists\Infolist;
use PolyPanel\Infolists\TextEntry;
use PolyPanel\RelationManagers\RelationManager;
use PolyPanel\Resource;
use PolyPanel\Tables\ImageColumn;
use PolyPanel\Tables\SelectFilter;
use PolyPanel\Tables\Table;
use PolyPanel\Tables\TextColumn;

class ShopProductResource extends Resource
{
    public static int $headerActionRuns = 0;

    public function model(): string
    {
        return ShopProduct::class;
    }

    public function slug(): string
    {
        return 'shop-products';
    }

    public function recordTitleAttribute(): ?string
    {
        return 'name';
    }

    public function globallySearchableAttributes(): array
    {
        return ['name', 'category.name'];
    }

    public function globalSearchDetails(Model $record): array
    {
        return ['Status' => (string) $record->getAttribute('status')];
    }

    public function form(Form $form): Form
    {
        return $form->columns(2)->schema([
            Tabs::make('Product Tabs')->tabs([
                Tab::make('General')->columns(2)->schema([
                    TextInput::make('name')->required()->maxLength(255),
                    Select::make('category_id')
                        ->label('Category')
                        ->relationship(Category::class, 'name')
                        ->createOptionForm([
                            TextInput::make('name')->required(),
                        ]),
                    Select::make('tag_ids')
                        ->label('Tags')
                        ->relationship(Tag::class, 'name')
                        ->pivot('tags'),
                    Select::make('status')
                        ->options(['draft' => 'Draft', 'published' => 'Published'])
                        ->default('draft')
                        ->required(),
                    FileUpload::make('cover_image')->image()->disk('public')->directory('covers'),
                    RichEditor::make('body'),
                ]),
                Tab::make('Advanced')->columns(2)->schema([
                    MarkdownEditor::make('summary'),
                    ColorPicker::make('accent_color'),
                    Radio::make('visibility')->options(['public' => 'Public', 'private' => 'Private'])->inline(),
                    CheckboxList::make('flags')->options(['new' => 'New', 'sale' => 'Sale'])->columns(2),
                    TagsInput::make('tags_list'),
                    KeyValue::make('metadata'),
                    Repeater::make('specs')->schema([
                        TextInput::make('key')->required(),
                        TextInput::make('value')->required(),
                    ])->cloneable(),
                    Builder::make('blocks')->blocks([
                        Block::make('heading')->schema([
                            TextInput::make('text')->required(),
                        ]),
                    ]),
                    Wizard::make('onboarding')->steps([
                        Step::make('Info')->schema([
                            TextInput::make('wizard_note'),
                        ]),
                    ])->skippable(),
                ]),
            ]),
        ]);
    }

    public function table(Table $table): Table
    {
        return $table
            ->columns([
                ImageColumn::make('cover_image')->disk('public')->circular()->size(36),
                TextColumn::make('name')->searchable()->sortable(),
                TextColumn::make('category.name')->label('Category')->searchable(),
                TextColumn::make('status')->badge(),
                TextColumn::make('price')->money('USD')->sortable(),
            ])
            ->filters([
                SelectFilter::make('category_id')->relationship(Category::class, 'name'),
            ])
            ->exportable()
            ->actions([
                Action::make('publish')
                    ->requiresConfirmation()
                    ->visible(static fn (Model $record): bool => $record->getAttribute('status') !== 'published')
                    ->action(static function (ActionContext $ctx): void {
                        $ctx->record?->forceFill(['status' => 'published'])->save();
                    }),
                ActionGroup::make([
                    Action::make('reprice')
                        ->slideOver()
                        ->form([
                            TextInput::make('price')->numeric()->required()->minValue(1),
                        ])
                        ->action(static function (ActionContext $ctx): void {
                            $ctx->record?->forceFill(['price' => $ctx->get('price')])->save();
                        }),
                    Action::replicate('duplicate')
                        ->form([
                            TextInput::make('name')->required(),
                        ]),
                ])->label('More'),
            ])
            ->bulkActions([
                Action::make('bulk_publish')
                    ->action(static function (ActionContext $ctx): void {
                        foreach ($ctx->records as $record) {
                            $record->forceFill(['status' => 'published'])->save();
                        }
                    }),
            ])
            ->headerActions([
                Action::make('recalculate')
                    ->keyBindings(['mod+shift+r'])
                    ->action(static function (): void {
                        self::$headerActionRuns++;
                    }),
            ]);
    }

    public function infolist(Infolist $infolist): ?Infolist
    {
        return $infolist->columns(2)->schema([
            ImageEntry::make('cover_image')->disk('public')->size(80),
            TextEntry::make('name'),
            TextEntry::make('category.name')->label('Category'),
        ]);
    }

    public function relations(): array
    {
        return [
            RelationManager::make('notes')
                ->title('Product Notes')
                ->formUsing(static fn (Form $form): Form => $form->schema([
                    TextInput::make('body')->required(),
                ]))
                ->tableUsing(static fn (Table $table): Table => $table->columns([
                    TextColumn::make('body')->searchable(),
                ])),
            RelationManager::make('tags')
                ->title('Tags')
                ->attachable()
                ->recordTitleAttribute('name')
                ->formUsing(static fn (Form $form): Form => $form->schema([
                    TextInput::make('name')->required(),
                ]))
                ->tableUsing(static fn (Table $table): Table => $table->columns([
                    TextColumn::make('name')->searchable(),
                ])),
        ];
    }
}
