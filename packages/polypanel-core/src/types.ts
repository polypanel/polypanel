export type Color = 'primary' | 'success' | 'warning' | 'danger' | 'info' | 'gray';

export type NavigationItem = {
    label: string;
    icon: string;
    group: string | null;
    url: string;
    active: boolean;
    /** A link outside the panel, opened with a full page load. */
    external: boolean;
    newTab?: boolean;
    /** A short text next to the item, such as a count. */
    badge?: NavigationBadge | null;
};

/** A link in a cluster's or a record's sub-navigation. */
export type SubNavigationItem = { label: string; icon: string; url: string; active: boolean };

export type Breadcrumb = { label: string; url?: string };

/** Relation managers shown together under one tab. */
export type RelationGroupSchema = { label: string; icon: string | null; managers: string[] };

export type NavigationBadge = { text: string; color: string; tooltip?: string | null };

/** The panel's logo and favicon. */
export type Brand = { logo: string | null; darkLogo: string | null; logoHeight: string; favicon: string | null };

export type UserMenuItem = { label: string; icon: string; url: string; external: boolean; newTab: boolean };

export type Language = {
    locale: string;
    direction: 'ltr' | 'rtl';
    /** The languages to switch to, when there's more than one. */
    locales: { code: string; label: string }[];
    localeUrl: string;
    translations: Record<string, string>;
};

export type NotificationsConfig = {
    url: string;
    unread: number;
    /** Seconds between checks for new notifications, or `null` for none. */
    polling: number | null;
    /** The server-sent event stream that pushes new notifications, when the panel broadcasts them. */
    stream?: string | null;
};

export type DatabaseNotification = {
    id: string;
    title: string;
    body: string | null;
    icon: string | null;
    color: string | null;
    /** Values for `:name` placeholders in the title and body. */
    params: Record<string, string | number>;
    read: boolean;
    createdAt: string;
    actions: {
        name: string;
        label?: string;
        url?: string;
        newTab?: boolean;
        color?: string;
        button?: boolean;
        markAsRead?: boolean;
        markAsUnread?: boolean;
    }[];
};

/** The current tenant, and the others the user can switch to. */
export type TenantMenu = {
    /** What a tenant is called, such as "Team". */
    label: string;
    name: string;
    url: string;
    /** Isolation strategy configured on the backend (`single_database` or `multi_database`). */
    mode?: 'single_database' | 'multi_database';
    /** A tenant on its own domain has a URL with that domain, as `//cairo.example.com/...`. */
    tenants: { name: string; url: string; current: boolean }[];
    /** Where to register a new tenant, when users can. */
    registerUrl?: string | null;
    /** Where to edit the current tenant, when members can. */
    profileUrl?: string | null;
    /** Where the current tenant manages its subscription. */
    billingUrl?: string | null;
};

export type PanelProps = {
    language?: Language;
    id: string;
    brandName: string;
    brand?: Brand;
    primaryColor: string;
    /** The panel's font, stylesheets, and CSS variables. */
    theme?: PanelTheme;
    layout?: { sidebarCollapsible: boolean; topNavigation: boolean; unsavedChangesAlerts?: boolean };
    dashboardUrl: string;
    dashboardActive: boolean;
    navigation: NavigationItem[];
    /** The current cluster's resources and pages. */
    subNavigation?: { label: string; items: SubNavigationItem[] } | null;
    searchUrl: string | null;
    account: { name: string | null; email: string | null; profileUrl: string; logoutUrl: string; items?: UserMenuItem[] } | null;
    /** The bell of database notifications, when the panel has them and someone is signed in. */
    notifications?: NotificationsConfig | null;
    /** The tenant menu, in a panel whose records belong to tenants. */
    tenant?: TenantMenu | null;
    /** The components to show at each render hook, such as `topbar.end`. */
    hooks?: Record<string, { component: string; props: Record<string, unknown> }[]>;
};

export type ResourceProps = {
    slug: string;
    label: string;
    pluralLabel: string;
    primaryKey: string;
    url: string;
    canView: boolean;
    canCreate: boolean;
    canReorder: boolean;
    canRestore: boolean;
    canForceDelete: boolean;
    trashed: boolean;
    softDeletes: boolean;
    canEdit: boolean;
    canDelete: boolean;
    /** Whether records are created and edited in modals on the list page. */
    simple?: boolean;
    /** The breadcrumbs before the resource's own: its cluster's, or its parent record's. */
    breadcrumbs?: Breadcrumb[];
};

export type ColumnFormat =
    | { type: 'text' }
    | { type: 'boolean' }
    | { type: 'badge'; colors: [string, string][] }
    | { type: 'date' }
    | { type: 'date_time' }
    | { type: 'money'; currency: string }
    | { type: 'number'; decimals: number }
    /** The file's image, from the record's `_files`; `size` is its height in pixels. */
    | { type: 'image'; circular: boolean; size: number }
    /** Drawn by a component registered with `registerColumn` (or a plugin's `columns`). */
    | { type: 'custom'; component: string }
    /** A switch that saves the row's value when clicked. */
    | { type: 'toggle' }
    /** A checkbox that saves the row's value when clicked. */
    | { type: 'checkbox' }
    /** A swatch of the color the column holds, and its code. */
    | { type: 'color' }
    /** A select that saves the row's value when changed. */
    | { type: 'select'; options: SelectOption[] }
    /** An input that saves the row's value on blur or Enter. */
    | { type: 'text_input'; input_type: string };

export type Column = {
    name: string;
    label: string;
    sortable: boolean;
    searchable: boolean;
    format: ColumnFormat;
    limit?: number;
    toggleable: boolean;
    description?: string;
    /** Settings for a custom column's component. */
    props?: Record<string, unknown>;
    /** Shown when the pointer rests on a cell; `:value` is the cell's value. */
    tooltip?: string;
    alignment?: 'start' | 'center' | 'end';
    /** A date shown as the time since it, such as "3 hours ago". */
    since?: boolean;
    /** The heading shared with the next columns of the same group. */
    group?: string;
    /** A search box of its own, under the heading. */
    searchableIndividually?: boolean;
    /** The screen width the column starts showing at, in the table layout. */
    visibleFrom?: Breakpoint;
};

/** `parent`: for a select that depends on another field, the value that field must have. */
export type SelectOption = { value: string; label: string; parent?: string };

export type Filter =
    | { name: string; column: string; label: string; type: 'select'; options: SelectOption[]; placeholder?: string; multiple?: boolean }
    /** Rules on its constraints, sent as JSON: groups joined by "or", each a list of rules joined by "and". */
    | { name: string; column: string; label: string; type: 'query_builder'; constraints: QueryConstraint[] }
    | { name: string; column: string; label: string; type: 'ternary' }
    /** Fields of its own, sent as `filters[{name}.{field}]`. */
    | { name: string; column: string; label: string; type: 'form'; form: FormSchema };

/** A column a query builder filter writes rules about. */
export type QueryConstraint = { name: string; label: string; kind: 'text' | 'number' | 'date' | 'boolean' | 'select'; operators: string[]; options?: SelectOption[] };

/** One rule of a query builder filter. */
export type QueryRule = { constraint: string; operator: string; value?: string | string[] };

/** A chip over the table for an active filter, and the `filters` keys removing it clears. */
export type FilterIndicator = { label: string; remove: string[] };

export type TableGroup = { column: string; label: string; date: boolean; collapsible: boolean };

export type EmptyState = { heading: string | null; description: string | null; icon: string | null; actions: ActionSchema[] };

export type ActionSchema = {
    name: string;
    label: string;
    icon: string | null;
    color: string;
    requiresConfirmation: boolean;
    modalHeading: string;
    modalDescription: string | null;
    modalSubmitLabel: string;
    deselect: boolean;
    form: FormSchema | null;
    /** Shortcuts that run the action, such as `mod+shift+p`. */
    keyBindings?: string[];
    /** Whether the action copies the record, so its form starts with the record's values. */
    replicate?: boolean;
    /** How the action shows; a record action with a style shows in its row instead of the "more" menu. */
    style?: 'button' | 'link' | 'icon' | null;
    /** Open the confirmation or form in a panel that slides in from the side. */
    slideOver?: boolean;
    modalWidth?: ModalWidth | null;
    /** Shown as a select: choosing an option runs the action with `value`. */
    select?: boolean;
    /** The menu button the action is behind, shared by the actions of one group. */
    group?: ActionGroupSchema | null;
};

export type ModalWidth = 'sm' | 'md' | 'lg' | 'xl' | '2xl' | '3xl' | '4xl' | '5xl' | '6xl' | '7xl' | 'screen';

export type ActionGroupSchema = { id: number; label: string; icon: string; color: string; button: boolean };

/** A column an import fills, matched to one of the uploaded file's columns. */
export type ImporterColumn = { name: string; label: string; required: boolean; guesses: string[] };

/** A table's CSV import. */
export type Importer = { columns: ImporterColumn[]; maxRows: number | null };

export type TableSchema = {
    columns: Column[];
    filters: Filter[];
    searchable: boolean;
    /** Some columns have a search box of their own. */
    searchableIndividually?: boolean;
    perPageOptions: number[];
    bulkDelete: boolean;
    striped: boolean;
    exportable: boolean;
    /** Exports of more rows than this are queued, and the user is notified when they're ready. */
    queueExportsOver?: number | null;
    importer?: Importer | null;
    reorderColumn: string | null;
    actions: ActionSchema[];
    bulkActions: ActionSchema[];
    headerActions: ActionSchema[];
    groups?: TableGroup[];
    defaultGroup?: string | null;
    /** Where clicking a row goes: its view or edit page, the row's own `_url`, or nowhere. */
    recordUrls?: 'default' | 'custom' | 'none';
    emptyState?: EmptyState;
    /** Keep the table's search, sort, filters, and grouping between visits, in the tab's session storage. */
    persistState?: boolean;
    /** How the rows are laid out: rows and columns, cards below a breakpoint (`split`), or always cards (`stack`). */
    layout?: TableLayout;
    /** How many cards sit side by side, from each breakpoint up. */
    contentGrid?: Partial<Record<Breakpoint, number>>;
    /** The rows load right after the page, as a deferred prop. */
    deferLoading?: boolean;
    /** Reload the rows every this many seconds. */
    poll?: number | null;
};

export type Breakpoint = 'sm' | 'md' | 'lg' | 'xl';

export type TableLayout = { type: 'table' } | { type: 'split'; from: Breakpoint } | { type: 'stack' };

export type LayoutKind = 'section' | 'grid' | 'flex' | 'fieldset' | 'tabs' | 'tab' | 'wizard' | 'step';

/** Components that only show something, in forms and infolists, and hold no value. */
export type DecorationKind = 'callout' | 'text_block' | 'html' | 'image' | 'empty_state' | 'relation_table';

export type FieldKind =
    | 'text'
    | 'email'
    | 'password'
    | 'number'
    | 'textarea'
    | 'select'
    | 'toggle'
    | 'date'
    | 'date_time'
    | 'time'
    | 'checkbox'
    | 'radio'
    | 'checkbox_list'
    | 'tags_input'
    | 'key_value'
    | 'color_picker'
    | 'markdown_editor'
    | 'rich_editor'
    | 'repeater'
    | 'builder'
    | 'hidden'
    | 'placeholder'
    | 'entry'
    | 'custom'
    | 'file_upload'
    | 'slider'
    | 'toggle_buttons'
    | 'code_editor'
    | 'one_time_code'
    | 'morph_to_select'
    | DecorationKind
    | LayoutKind;

export type EntryFormat =
    | ColumnFormat
    | { type: 'color' }
    | { type: 'markdown' }
    /** HTML from a rich editor. */
    | { type: 'html' }
    /** A builder's blocks, each shown with its kind's entries. */
    | { type: 'blocks' }
    | { type: 'list' }
    | { type: 'key_value' }
    | { type: 'repeatable' }
    /** Links to the files, from the record's `_files`. */
    | { type: 'files' }
    /** Code, or JSON shown indented, in a monospace block. */
    | { type: 'code'; language?: string };

export type EntrySpec = { format: EntryFormat; placeholder?: string; copyable: boolean; limit?: number; props?: Record<string, unknown> };

export type Field = {
    name: string;
    kind: FieldKind;
    label: string;
    required: boolean;
    placeholder?: string;
    helperText?: string;
    options?: SelectOption[];
    numericOptions: boolean;
    minLength?: number;
    maxLength?: number;
    min?: number;
    max?: number;
    step?: number;
    rows?: number;
    prefix?: string;
    suffix?: string;
    /** Text beside the label, and an icon before it. */
    hint?: string;
    hintIcon?: string;
    /** Icons inside the input, at its start and end. */
    prefixIcon?: string;
    suffixIcon?: string;
    /** Shown in a read-only input; never saved. */
    readOnly?: boolean;
    autofocus?: boolean;
    /** Shapes text as it's typed: `9` a digit, `a` a letter, `*` either, anything else itself. */
    mask?: string;
    autocomplete?: string;
    /** A password field with a button that shows what was typed. */
    revealable?: boolean;
    /** A repeater whose items can be copied. */
    cloneable?: boolean;
    /** A repeater item's title, with `:name` placeholders for the item's values. */
    itemLabel?: string;
    /** A repeater shown as a table. */
    table?: boolean;
    columnSpan: number;
    disabled: boolean;
    description?: string;
    columns?: number;
    collapsible: boolean;
    collapsed: boolean;
    /** A wizard whose steps users may go to in any order. */
    skippable?: boolean;
    /** A wizard step's icon. */
    icon?: string;
    inline: boolean;
    content?: string;
    minItems?: number;
    maxItems?: number;
    addActionLabel?: string;
    entry?: EntrySpec;
    visibleWhen?: Condition;
    /** Send the form's state to the server on each change or when the field loses focus. */
    live?: 'change' | 'blur';
    /** The field whose value picks this select's options. */
    dependsOn?: string;
    /** A select with a search box. */
    searchable?: boolean;
    /** A select that takes several options; its value is a list. */
    multiple?: boolean;
    /** A select that searches the server for its options as the user types. */
    remote?: boolean;
    /** Set in the browser: the value of the field a remote select depends on. */
    parentValue?: string;
    /** The fields of the modal that creates a related row from this select. */
    createOptionForm?: FormSchema;
    /** A custom field's component, registered with `registerField` (or a plugin's `fields`). */
    component?: string;
    /** Settings for a custom component. */
    props?: Record<string, unknown>;
    /** A file upload's settings; `maxSize` is in kilobytes. */
    upload?: { multiple: boolean; image: boolean; accept?: string[]; maxSize?: number };
    schema?: Field[];
    /** A builder's kinds of block. */
    blocks?: BlockSchema[];
    /** The buttons a rich editor's toolbar shows, when not all of them. */
    toolbarButtons?: string[];
    /** The value the field starts with on a new record, or in a new repeater item or block. */
    default?: unknown;
    /** A code editor's language, such as `json`. */
    language?: string;
    /** How many digits a one-time code takes. */
    length?: number;
    /** A morph-to select's tables, each with its rows as options. */
    morphTypes?: MorphTypeSchema[];
    /** A table select's columns, shown for each row of its modal. */
    tableColumns?: { name: string; label: string }[];
    /** Toggle buttons' icons and colors, by option value. */
    optionIcons?: Record<string, string>;
    optionColors?: Record<string, string>;
    /** Whether a dynamic field is indexed in `dynamic_record_indexes`. */
    indexed?: boolean;
    /** Safe declarative Expression AST used to compute this field's value without `eval`. */
    computed?: ExprNode;
    /** Hybrid relation target (`dynamic ↔ dynamic` or `dynamic ↔ SQL table`). */
    relation?: HybridRelation;
    /** Field-level role-based access control (`view` and `edit` role allow-lists). */
    permissions?: FieldPermissions;
};

/** Declarative Field-Level RBAC allow-lists enforced on the server and mirrored in the UI. */
export type FieldPermissions = {
    view?: string[];
    edit?: string[];
};

/** Immutable audit trail entry recorded in `dynamic_record_revisions`. */
export type DynamicRecordRevision = {
    id: number;
    record_id: number;
    schema_key: string;
    schema_version: number;
    tenant_id?: string | null;
    action: string;
    actor_id?: string | null;
    actor_name?: string | null;
    before_payload?: Record<string, unknown> | null;
    after_payload?: Record<string, unknown> | null;
    changed_fields: string[];
    created_at: string;
};

/** Declarative JSON Expression AST node evaluated identically in Core, PHP, and Rust. */
export type ExprNode = {
    op:
        | 'literal'
        | 'field'
        | 'add'
        | 'sub'
        | 'mul'
        | 'div'
        | 'round'
        | 'min'
        | 'max'
        | 'concat'
        | 'eq'
        | 'neq'
        | 'gt'
        | 'gte'
        | 'lt'
        | 'lte'
        | 'and'
        | 'or'
        | 'not'
        | 'if'
        | 'coalesce';
    value?: unknown;
    name?: string;
    args?: ExprNode[];
    precision?: number;
    separator?: string;
    cond?: ExprNode;
    then?: ExprNode;
    else?: ExprNode;
};

/** Hybrid relation definition for dynamic module select fields. */
export type HybridRelation =
    | { target: 'dynamic'; schema_key: string; title_field: string }
    | { target: 'table'; table: string; value_column?: string; title_column: string };

/** One declarative state-machine transition enforced on the server and rendered as a record action. */
export type WorkflowTransition = {
    name: string;
    label: string;
    from: string[];
    to: string;
    color?: Color | string;
    icon?: string | null;
    requiresConfirmation?: boolean;
    modalDescription?: string | null;
};

/** Declarative workflow state machine attached to a dynamic module. */
export type WorkflowSchema = {
    field: string;
    initial?: string;
    transitions: WorkflowTransition[];
};

/** Declarative schema-evolution rule automatically upcasting older records on read. */
export type UpcastRule = {
    from_version: number;
    rename?: Record<string, string>;
    copy?: Record<string, string>;
    defaults?: Record<string, unknown>;
};

/** Canonical module schema managed by the Visual Module Builder and SchemaEngine. */
export type DynamicModuleSchema = {
    schema_version?: number;
    schema_key?: string;
    resource?: {
        slug: string;
        label: string;
        pluralLabel: string;
        icon?: string | null;
        navigationGroup?: string | null;
        primaryKey?: string;
        recordTitleAttribute?: string | null;
        softDeletes?: boolean;
        simple?: boolean;
    };
    form?: FormSchema;
    table?: Partial<TableSchema> & { columns: Column[] };
    infolist?: FormSchema;
    workflows?: WorkflowSchema;
    upcast?: UpcastRule[];
    indexes?: string[];
};

/** One of the tables a morph-to select picks a row of. */
export type MorphTypeSchema = { value: string; label: string; options: SelectOption[] };

/** A morph-to select's value. */
export type MorphValue = { type: string; id: string | number };

/** One kind of block a builder offers. */
export type BlockSchema = { name: string; label: string; icon: string | null; columns: number; schema: Field[] };

/** When a field shows, from another field's value: one of `values`, or `filled`; `negate` flips it. */
export type Condition = { field: string; values?: unknown[]; filled: boolean; negate: boolean };

export type FormSchema = { columns: number; fields: Field[] };

export type RecordData = Record<string, unknown>;

/** A table of the owner record's related records, with the form that creates and edits them. */
export type RelationManagerSchema = {
    name: string;
    title: string;
    label: string;
    primaryKey: string;
    /** Lists the related records as JSON; creates one on POST, and `{url}/{key}` edits or deletes one. */
    url: string;
    canCreate: boolean;
    /** A many-to-many relationship, through a pivot table. */
    pivot: boolean;
    /** Whether the viewer may attach existing records: `{url}/attachable` searches them, `{url}/attach` and `{url}/detach` link and unlink them. */
    canAttach: boolean;
    /** Whether existing records that belong to no owner can be associated with this one. */
    canAssociate?: boolean;
    form: FormSchema;
    editForm: FormSchema;
    defaults: RecordData;
    table: TableSchema;
};

export type PaginationLink = { url: string | null; label: string; page?: number; active: boolean };

export type Paginator = {
    data: RecordData[];
    current_page: number;
    last_page: number;
    per_page: number;
    from: number | null;
    to: number | null;
    total: number;
    links: PaginationLink[];
};

export type ListQuery = {
    search: string;
    sort: string;
    direction: 'asc' | 'desc';
    perPage: number;
    filters: Record<string, string>;
    /** What each column's own search box holds, by column name. */
    columnSearch?: Record<string, string>;
    /** The column rows are grouped by, if any. */
    group?: string | null;
    groupDirection?: 'asc' | 'desc';
};

export type ChartWidget = {
    type: 'chart';
    chartType: 'bar' | 'line' | 'pie' | 'doughnut' | 'radar' | 'polar_area' | 'scatter' | 'bubble';
    heading: string;
    description: string | null;
    color: string;
    span: 'half' | 'full';
    period: 'day' | 'month' | null;
    labels: string[];
    data: number[];
    /** A scatter or bubble chart's points; `r` sizes a bubble. */
    points?: { x: number; y: number; r?: number; label?: string }[];
    /** A scatter or bubble chart's axis labels. */
    axes?: { x: string; y: string };
};

export type TableWidget = {
    type: 'table';
    heading: string;
    span: 'half' | 'full';
    url: string;
    columns: Column[];
    records: RecordData[];
};

export type CustomWidget = {
    type: 'custom';
    /** The name the component is registered under with `registerWidget`. */
    component: string;
    heading: string | null;
    span: 'half' | 'full';
    /** Its fixed props, then what its `data` closure returned. */
    props: Record<string, unknown>;
};

/** Every widget has its place on the dashboard, which polling asks for it by. */
export type WidgetMeta = { id: number; polling: number | null };

export type Widget = ((Stat & { type: 'stat' }) | ChartWidget | TableWidget | CustomWidget) & WidgetMeta;

/** The dashboard's filter form and its values, when the panel has dashboard filters. */
export type DashboardFilters = { form: FormSchema; values: Record<string, string | null> };

export type Stat = {
    label: string;
    value: number;
    description: string | null;
    color: Color;
    icon: string | null;
    prefix: string | null;
};

export type Notification = { type: 'success' | 'warning' | 'danger'; message: string };

/** The profile page's authenticator app section. */
export type AppAuthentication = {
    enabled: boolean;
    required: boolean;
    setup: { secret: string; uri: string; qrCode: string } | null;
    recoveryCodes: string[] | null;
    recoveryCodesLeft: number;
    url: string;
    recoveryCodesUrl: string;
};

/** The profile page's section for codes sent by email. */
export type EmailAuthentication = {
    enabled: boolean;
    url: string;
    sendUrl: string;
};

/** The panel's theme beyond its primary color: `.font(..)`, `.stylesheet(..)`, `.css_variable(..)`. */
export type PanelTheme = {
    font: { family: string; url: string } | null;
    stylesheets: string[];
    variables: Record<string, string>;
};
