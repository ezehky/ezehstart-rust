import type { ReactNode } from 'react';

import { Label } from '@/components/ui/label';

export function InputError({ message }: { message?: string }) {
    return message ? <p className="text-sm text-destructive">{message}</p> : null;
}

/** A label, its control, an optional hint and the field's error, spaced as one unit. */
export function Field({
    label,
    htmlFor,
    error,
    hint,
    children,
}: {
    label: ReactNode;
    htmlFor: string;
    error?: string;
    hint?: ReactNode;
    children: ReactNode;
}) {
    return (
        <div className="grid gap-2">
            <Label htmlFor={htmlFor}>{label}</Label>
            {children}
            {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
            <InputError message={error} />
        </div>
    );
}
