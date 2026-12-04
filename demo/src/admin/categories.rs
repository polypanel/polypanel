use frs::prelude::*;

pub struct CategoryResource;

impl Resource for CategoryResource {
    fn model_table(&self) -> &str {
        "categories"
    }

    fn navigation_icon(&self) -> &str {
        "tag"
    }

    fn navigation_group(&self) -> Option<&str> {
        Some("Shop")
    }

    fn navigation_sort(&self) -> i32 {
        1
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("name")
    }

    fn form(&self, form: Form) -> Form {
        form.schema([
            TextInput::make("name").required().max_length(120),
            TextInput::make("slug")
                .required()
                .max_length(120)
                .unique()
                .helper_text("Used in storefront URLs."),
            Textarea::make("description").column_span_full(),
            Toggle::make("is_visible")
                .label("Visible to customers")
                .default(true),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("name").searchable().sortable(),
                TextColumn::make("slug").searchable(),
                IconColumn::make("is_visible").label("Visible").boolean(),
                TextColumn::make("updated_at")
                    .label("Last updated")
                    .date_time()
                    .sortable(),
            ])
            .filters([TernaryFilter::make("is_visible").label("Visibility")])
    }
}
