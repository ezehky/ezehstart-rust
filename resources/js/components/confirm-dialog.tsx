import { router } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';

import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';

/**
 * Every destructive write confirms here rather than through window.confirm: the browser dialog
 * can't be styled, can't carry a consequence, and some in-app browsers suppress it outright.
 */
export function ConfirmDialog({
    trigger,
    title,
    consequence,
    confirmLabel = 'Delete',
    href,
    method = 'delete',
    data,
    onSuccess,
    open: controlledOpen,
    onOpenChange,
}: {
    trigger?: ReactNode;
    title: string;
    consequence: ReactNode;
    confirmLabel?: string;
    href: string;
    method?: 'delete' | 'post' | 'put';
    data?: Record<string, string | number | (string | number)[]>;
    onSuccess?: () => void;
    /** For a dialog opened from somewhere that unmounts, such as a menu item. */
    open?: boolean;
    onOpenChange?: (open: boolean) => void;
}) {
    const [uncontrolledOpen, setUncontrolledOpen] = useState(false);
    const open = controlledOpen ?? uncontrolledOpen;
    const setOpen = onOpenChange ?? setUncontrolledOpen;
    const [processing, setProcessing] = useState(false);

    function confirm() {
        router.visit(href, {
            method,
            data,
            preserveScroll: true,
            onSuccess,
            onStart: () => setProcessing(true),
            onFinish: () => {
                setProcessing(false);
                setOpen(false);
            },
        });
    }

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            {trigger && <DialogTrigger asChild>{trigger}</DialogTrigger>}
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>{title}</DialogTitle>
                    <DialogDescription>{consequence}</DialogDescription>
                </DialogHeader>
                <DialogFooter>
                    <DialogClose asChild>
                        <Button variant="outline">Cancel</Button>
                    </DialogClose>
                    <Button variant="destructive" disabled={processing} onClick={confirm}>
                        {confirmLabel}
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}
