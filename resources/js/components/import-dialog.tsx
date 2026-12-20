import { Form, usePage } from '@inertiajs/react';
import { Upload } from 'lucide-react';
import { useState } from 'react';

import { InputError } from '@/components/field';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import type { SharedProps } from '@/types';

/**
 * Upload a CSV or XLSX into a listing. The dialog stays open after a run that skipped lines,
 * because the report is the only place those lines are named.
 */
export function ImportDialog({
    url,
    subject,
    columns,
    optional = [],
}: {
    url: string;
    subject: string;
    columns: string[];
    optional?: string[];
}) {
    const { importReport } = usePage<SharedProps>().props;
    const [open, setOpen] = useState(false);
    const skipped = open ? (importReport?.skipped ?? []) : [];

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button variant="outline">
                    <Upload /> Import
                </Button>
            </DialogTrigger>
            <DialogContent>
                <Form
                    action={url}
                    method="post"
                    options={{ preserveScroll: true }}
                    onSuccess={(page) => {
                        const report = (page.props as unknown as SharedProps).importReport;
                        if (!report || report.skipped.length === 0) {
                            setOpen(false);
                        }
                    }}
                    resetOnSuccess
                    className="grid gap-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <DialogHeader>
                                <DialogTitle>Import {subject}</DialogTitle>
                                <DialogDescription>
                                    A CSV or Excel file, up to 2,000 rows and 2 MB. The first row names the columns:{' '}
                                    <strong>{columns.join(', ')}</strong>
                                    {optional.length > 0 && <>, and optionally {optional.join(', ')}</>}. Rows already
                                    here are left as they are, so a file can be sent twice.
                                </DialogDescription>
                            </DialogHeader>
                            <Input name="file" type="file" accept=".csv,.txt,.xlsx" aria-label="File" required />
                            <InputError message={errors.file} />
                            {skipped.length > 0 && (
                                <div className="grid gap-1 rounded-md border border-destructive/40 p-3 text-sm">
                                    <p className="font-medium">Some lines were skipped:</p>
                                    <ul className="max-h-48 list-disc overflow-y-auto pl-5 text-muted-foreground">
                                        {skipped.map((line) => (
                                            <li key={line}>{line}</li>
                                        ))}
                                    </ul>
                                </div>
                            )}
                            <DialogFooter>
                                <Button type="submit" disabled={processing}>
                                    Import
                                </Button>
                            </DialogFooter>
                        </>
                    )}
                </Form>
            </DialogContent>
        </Dialog>
    );
}
