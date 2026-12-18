import { usePage } from '@inertiajs/react';

import type { SharedProps } from '@/types';

export function StatusBanner() {
    const { status } = usePage<SharedProps>().props;

    if (!status) {
        return null;
    }

    return (
        <div role="status" className="rounded-md border border-primary/30 bg-primary/10 px-4 py-3 text-sm">
            {status}
        </div>
    );
}
