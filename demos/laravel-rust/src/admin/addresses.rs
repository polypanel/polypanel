use polypanel::prelude::*;

/// A customer's addresses: a resource nested under each customer, at
/// `/admin/customers/{customer}/addresses`. Its pages only see that customer's addresses, and new
/// ones are theirs.
pub struct AddressResource;

impl Resource for AddressResource {
    fn model_table(&self) -> &str {
        "addresses"
    }

    fn parent(&self) -> Option<ParentResource> {
        Some(ParentResource::make("customers", "customer_id"))
    }

    fn navigation_icon(&self) -> &str {
        "map-pin"
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("label")
    }

    fn form(&self, form: Form) -> Form {
        form.columns(2).schema([
            TextInput::make("label")
                .label("Name")
                .required()
                .max_length(60)
                .placeholder("Home"),
            TextInput::make("line").label("Street").required().max_length(255),
            TextInput::make("city").required().max_length(120),
            TextInput::make("country").max_length(2).placeholder("EG"),
            Toggle::make("is_default").label("Default address"),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("label").label("Name").searchable().sortable(),
                TextColumn::make("line").label("Street").searchable(),
                TextColumn::make("city").sortable(),
                IconColumn::make("is_default").label("Default").boolean(),
            ])
            .default_sort("label", false)
    }
}
