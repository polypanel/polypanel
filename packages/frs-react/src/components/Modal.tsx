import type { ReactNode } from 'react';

import { Button } from './Button';
import { Icon } from './Icon';

type Props = {
    title: string;
    children: ReactNode;
    confirmLabel: string;
    processing?: boolean;
    onConfirm: () => void;
    onCancel: () => void;
};

export function ConfirmModal({ title, children, confirmLabel, processing, onConfirm, onCancel }: Props) {
    return (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4" role="dialog" aria-modal="true">
            <div className="absolute inset-0 bg-gray-950/50" onClick={onCancel} />
            <div className="relative w-full max-w-md rounded-2xl bg-white p-6 text-center shadow-xl">
                <div className="mx-auto grid size-12 place-items-center rounded-full bg-rose-100">
                    <Icon name="exclamation-triangle" className="size-6 text-rose-600" />
                </div>
                <h3 className="mt-4 text-base font-semibold text-gray-950">{title}</h3>
                <div className="mt-2 text-sm text-gray-500">{children}</div>
                <div className="mt-6 grid grid-cols-2 gap-3">
                    <Button variant="secondary" onClick={onCancel}>
                        Cancel
                    </Button>
                    <Button variant="danger" onClick={onConfirm} disabled={processing}>
                        {confirmLabel}
                    </Button>
                </div>
            </div>
        </div>
    );
}
