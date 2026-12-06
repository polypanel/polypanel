import type { ComponentType } from 'react';

import type { Column, Field, PanelProps, RecordData } from './types';

/** Settings a Rust `.prop(key, value)` passed to a custom component. */
export type Props = Record<string, unknown>;

/** What a custom form field receives. Put `id` on the control the label should point to. */
export type CustomFieldProps = {
    field: Field;
    value: unknown;
    onChange: (value: unknown) => void;
    props: Props;
    id: string;
    /** The id of the field's label, for `aria-labelledby` on a control that isn't an input. */
    labelId: string;
    /** The ids of the error or helper text, for `aria-describedby`. */
    describedBy?: string;
    error?: string;
    disabled: boolean;
};

/** What a custom table column receives for each row. */
export type CustomColumnProps = { column: Column; value: unknown; props: Props };

/** What a custom infolist entry receives on a view page. */
export type CustomEntryProps = { field: Field; value: unknown; record: RecordData; props: Props };

/** The panel props a render hook's component sees: all of them, except on the login page. */
export type HookPanel = Pick<PanelProps, 'brandName' | 'primaryColor'> & Partial<PanelProps>;

/** What a custom dashboard widget receives: its props, with what its `data` closure loaded. */
export type CustomWidgetProps = { props: Props; heading: string | null; filters: Record<string, string | null> };

/** What a component placed by a render hook receives. */
export type HookComponentProps = { panel: HookPanel; props: Props };

/**
 * A plugin's browser half: the components its Rust half names. Register it once, before
 * `createInertiaApp`, with {@link registerPlugin}.
 */
export type PolyPanelPlugin = {
    id: string;
    /** Form fields, by the name a Rust `CustomField::make(name, component)` gives. */
    fields?: Record<string, ComponentType<CustomFieldProps>>;
    /** Table columns, by the name a Rust `CustomColumn::make(name, component)` gives. */
    columns?: Record<string, ComponentType<CustomColumnProps>>;
    /** Infolist entries, by the name a Rust `CustomEntry::make(name, component)` gives. */
    entries?: Record<string, ComponentType<CustomEntryProps>>;
    /** Components for render hooks, by the name a Rust `render_hook(hook, component)` gives. */
    components?: Record<string, ComponentType<HookComponentProps>>;
    /** Dashboard widgets, by the name a Rust `CustomWidget::make(component)` gives. */
    widgets?: Record<string, ComponentType<CustomWidgetProps>>;
};

const fields = new Map<string, ComponentType<CustomFieldProps>>();
const columns = new Map<string, ComponentType<CustomColumnProps>>();
const entries = new Map<string, ComponentType<CustomEntryProps>>();
const components = new Map<string, ComponentType<HookComponentProps>>();
const widgets = new Map<string, ComponentType<CustomWidgetProps>>();
const plugins = new Set<string>();

export function registerField(name: string, component: ComponentType<CustomFieldProps>): void {
    fields.set(name, component);
}

export function registerColumn(name: string, component: ComponentType<CustomColumnProps>): void {
    columns.set(name, component);
}

export function registerEntry(name: string, component: ComponentType<CustomEntryProps>): void {
    entries.set(name, component);
}

export function registerComponent(name: string, component: ComponentType<HookComponentProps>): void {
    components.set(name, component);
}

export function registerWidget(name: string, component: ComponentType<CustomWidgetProps>): void {
    widgets.set(name, component);
}

/** Register every component a plugin brings. Registering the same plugin again does nothing. */
export function registerPlugin(plugin: PolyPanelPlugin): void {
    if (plugins.has(plugin.id)) return;
    plugins.add(plugin.id);
    for (const [name, component] of Object.entries(plugin.fields ?? {})) registerField(name, component);
    for (const [name, component] of Object.entries(plugin.columns ?? {})) registerColumn(name, component);
    for (const [name, component] of Object.entries(plugin.entries ?? {})) registerEntry(name, component);
    for (const [name, component] of Object.entries(plugin.components ?? {})) registerComponent(name, component);
    for (const [name, component] of Object.entries(plugin.widgets ?? {})) registerWidget(name, component);
}

/** Type a plugin's components where it's declared: `export default definePlugin({ ... })`. */
export function definePlugin(plugin: PolyPanelPlugin): PolyPanelPlugin {
    return plugin;
}

export const registry = {
    field: (name: string | undefined) => (name ? fields.get(name) : undefined),
    column: (name: string | undefined) => (name ? columns.get(name) : undefined),
    entry: (name: string | undefined) => (name ? entries.get(name) : undefined),
    component: (name: string | undefined) => (name ? components.get(name) : undefined),
    widget: (name: string | undefined) => (name ? widgets.get(name) : undefined),
};
