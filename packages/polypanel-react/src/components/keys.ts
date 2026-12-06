import { useEffect, useRef, useState } from 'react';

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

export function isMac(): boolean {
    return typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
}

type Binding = { key: string; mod: boolean; ctrl: boolean; meta: boolean; alt: boolean; shift: boolean };

function parse(binding: string): Binding {
    const parts = binding.toLowerCase().split('+');
    const key = parts.pop() ?? '';
    return {
        key: key === 'esc' ? 'escape' : key,
        mod: parts.includes('mod'),
        ctrl: parts.includes('ctrl'),
        meta: parts.includes('meta') || parts.includes('cmd'),
        alt: parts.includes('alt') || parts.includes('option'),
        shift: parts.includes('shift'),
    };
}

/** Whether `event` presses `binding`. */
export function matches(event: KeyboardEvent, binding: string): boolean {
    const wanted = parse(binding);
    const mac = isMac();
    const ctrl = wanted.ctrl || (wanted.mod && !mac);
    const meta = wanted.meta || (wanted.mod && mac);
    // `event.code` keeps the shortcut on the same key on other keyboard layouts, such as Arabic.
    const code = event.code.startsWith('Key') ? event.code.slice(3).toLowerCase() : event.code.startsWith('Digit') ? event.code.slice(5) : null;
    const key = event.key.toLowerCase();
    const pressed = key === wanted.key || code === wanted.key;
    return pressed && event.ctrlKey === ctrl && event.metaKey === meta && event.altKey === wanted.alt && event.shiftKey === wanted.shift;
}

function typing(target: EventTarget | null): boolean {
    return target instanceof HTMLElement && (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));
}

/** Whether a shortcut can fire while the user types in a field: those with Ctrl, ⌘, or Alt, and Escape. */
function worksWhileTyping(binding: string): boolean {
    const wanted = parse(binding);
    return wanted.mod || wanted.ctrl || wanted.meta || wanted.alt || wanted.key === 'escape';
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

const names: Record<string, string> = { escape: 'Esc', enter: 'Enter', arrowup: '↑', arrowdown: '↓', arrowleft: '←', arrowright: '→', space: 'Space' };

/** `mod+shift+p` → `⌘⇧P` on a Mac, `Ctrl+Shift+P` elsewhere. */
export function formatBinding(binding: string): string {
    const wanted = parse(binding);
    const mac = isMac();
    const key = names[wanted.key] ?? wanted.key.toUpperCase();
    const parts: string[] = [];
    if (wanted.ctrl || (wanted.mod && !mac)) parts.push(mac ? '⌃' : 'Ctrl');
    if (wanted.alt) parts.push(mac ? '⌥' : 'Alt');
    if (wanted.shift) parts.push(mac ? '⇧' : 'Shift');
    if (wanted.meta || (wanted.mod && mac)) parts.push(mac ? '⌘' : 'Meta');
    parts.push(key);
    return mac ? parts.join('') : parts.join('+');
}

/** The value of `aria-keyshortcuts` for `bindings`, such as `Control+S Meta+S`. */
export function ariaKeys(bindings: string[]): string {
    return bindings
        .map((binding) => {
            const wanted = parse(binding);
            const key = wanted.key.length === 1 ? wanted.key.toUpperCase() : wanted.key.charAt(0).toUpperCase() + wanted.key.slice(1);
            const parts = [wanted.ctrl || (wanted.mod && !isMac()) ? 'Control' : null, wanted.alt ? 'Alt' : null, wanted.shift ? 'Shift' : null, wanted.meta || (wanted.mod && isMac()) ? 'Meta' : null, key];
            return parts.filter(Boolean).join('+');
        })
        .join(' ');
}
