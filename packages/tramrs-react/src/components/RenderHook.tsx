import { type HookPanel, registry } from '../registry';

/** The components the panel registered for the render hook `name`, such as `topbar.end`. */
export function RenderHook({ name, panel }: { name: string; panel: HookPanel }) {
    const components = panel.hooks?.[name] ?? [];
    return (
        <>
            {components.map((entry, index) => {
                const Component = registry.component(entry.component);
                return Component ? <Component key={`${entry.component}-${index}`} panel={panel} props={entry.props} /> : null;
            })}
        </>
    );
}
