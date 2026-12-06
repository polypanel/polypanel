import type { ReactNode } from 'react';

import { Button } from './Button';
import { useT } from './i18n';
import { Icon } from './Icon';
import { useKeys, useLayer } from './keys';

const escape = ['escape'];

/** Close a modal with Escape, when it is the one on top. Returns the modal's layer. */
export function useModal(onClose: () => void): symbol {
    const layer = useLayer();
    useKeys(escape, onClose, layer);
    return layer;
}

type Props = {
    title: string;
    children: ReactNode;
    confirmLabel: string;
    processing?: boolean;
    onConfirm: () => void;
    onCancel: () => void;
};

export function ConfirmModal({ title, children, confirmLabel, processing, onConfirm, onCancel }: Props) {
    const t = useT();
    useModal(onCancel);
    return (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4" role="dialog" aria-modal="true">
            <div className="absolute inset-0 bg-black/50" onClick={onCancel} />
            <div className="relative w-full max-w-md rounded-2xl bg-surface p-6 text-center shadow-xl">
                <div className="mx-auto grid size-12 place-items-center rounded-full bg-rose-100">
                    <Icon name="exclamation-triangle" className="size-6 text-rose-600" />
                </div>
                <h3 className="mt-4 text-base font-semibold text-gray-950">{title}</h3>
                <div className="mt-2 text-sm text-gray-500">{children}</div>
                <div className="mt-6 grid grid-cols-2 gap-3">
                    <Button variant="secondary" onClick={onCancel}>
                        {t('Cancel')}
                    </Button>
                    <Button variant="danger" onClick={onConfirm} disabled={processing}>
                        {confirmLabel}
                    </Button>
                </div>
            </div>
        </div>
    );
}

type DialogProps = {
    title: string;
    children: (layer: symbol) => ReactNode;
    onClose: () => void;
};

/** A wide modal for a form, which scrolls with the page when the form is long. */
export function FormDialog({ title, children, onClose }: DialogProps) {
    const t = useT();
    const layer = useModal(onClose);
    return (
        <div className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto p-4 sm:py-12" role="dialog" aria-modal="true" aria-labelledby="polypanel-dialog-heading">
            <div className="fixed inset-0 bg-black/50" onClick={onClose} />
            <div className="relative w-full max-w-2xl rounded-2xl bg-surface p-6 shadow-xl">
                <div className="mb-5 flex items-start justify-between gap-4">
                    <h3 id="polypanel-dialog-heading" className="text-base font-semibold text-gray-950">
                        {title}
                    </h3>
                    <button type="button" onClick={onClose} className="-m-1 rounded-lg p-1 text-gray-400 hover:bg-gray-100 hover:text-gray-600">
                        <span className="sr-only">{t('Close')}</span>
                        <Icon name="x-mark" className="size-5" />
                    </button>
                </div>
                {children(layer)}
            </div>
        </div>
    );
}
