import { ariaKeys, formatBinding, isMac, matchesBinding, worksWhileTyping } from '@polypanel/core';
import { useEffect, useRef, useState } from 'react';

export { ariaKeys, formatBinding, isMac };

/**
 * Keyboard shortcuts, such as `mod+s` or `mod+shift+p`. `mod` is ⌘ on a Mac and Ctrl elsewhere.
 *
 * Shortcuts reach one layer at a time: the page, or the modal on top of it. A modal opens a layer
 * with `useLayer`, and passes it to `useKeys`, so Escape closes only the topmost modal and Ctrl+S
 * saves only the form in front.
 */

const layers: symbol[] = [];

function top(): symbol | null {
    return layers.at(-1) ?? null;
}

/** Open a layer for as long as the component is mounted: its shortcuts win over those beneath. */
export function useLayer(): symbol {
    const [layer] = useState(() => Symbol('layer'));
    useEffect(() => {
        layers.push(layer);
        return () => {
            const index = layers.lastIndexOf(layer);
            if (index !== -1) layers.splice(index, 1);
        };
    }, [layer]);
    return layer;
}

/** Whether `event` presses `binding`. */
export function matches(event: KeyboardEvent, binding: string): boolean {
    return matchesBinding(event, binding);
}

function typing(target: EventTarget | null): boolean {
    return target instanceof HTMLElement && (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));
}

/**
 * Run `handler` when one of `bindings` is pressed and `layer` is on top: a modal's layer, or
 * `null` for the page when no modal is open.
 */
export function useKeys(bindings: string[] | undefined, handler: (event: KeyboardEvent) => void, layer: symbol | null = null, enabled = true) {
    const latest = useRef(handler);
    latest.current = handler;
    const list = (bindings ?? []).join(' ');
    useEffect(() => {
        if (!enabled || !list) return;
        const wanted = list.split(' ');
        function listen(event: KeyboardEvent) {
            if (event.defaultPrevented || event.isComposing || top() !== layer) return;
            const binding = wanted.find((candidate) => matches(event, candidate));
            if (!binding || (typing(event.target) && !worksWhileTyping(binding))) return;
            event.preventDefault();
            latest.current(event);
        }
        window.addEventListener('keydown', listen);
        return () => window.removeEventListener('keydown', listen);
    }, [list, layer, enabled]);
}
