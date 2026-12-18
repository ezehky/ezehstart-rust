import { Form } from '@inertiajs/react';
import { useState } from 'react';

import { formatDate } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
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
import { Input } from '@/components/ui/input';
import WorkspaceLayout from '@/layouts/workspace-layout';

interface Props {
    pending: boolean;
    scheduledAt: string | null;
    daysRemaining: number;
    graceDays: number;
}

export default function DeleteAccount({ pending, scheduledAt, daysRemaining, graceDays }: Props) {
    return (
        <WorkspaceLayout title="Delete account">
            <PageHeader title="Delete account" description="Remove your account and what we hold about you." />

            {pending && scheduledAt ? (
                <Card className="max-w-2xl border-destructive/40">
                    <CardHeader>
                        <CardTitle>Your account is scheduled for deletion</CardTitle>
                        <CardDescription>
                            It will be deleted on {formatDate(scheduledAt)}
                            {daysRemaining > 0
                                ? `, ${daysRemaining} day${daysRemaining === 1 ? '' : 's'} from now`
                                : ''}
                            . Until then everything works as before.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <ConfirmDialog
                            trigger={<Button>Keep my account</Button>}
                            title="Keep your account?"
                            consequence="The deletion is cancelled and your account carries on exactly as it was."
                            confirmLabel="Keep my account"
                            href="/app/delete-account"
                            method="delete"
                        />
                    </CardContent>
                </Card>
            ) : (
                <Card className="max-w-2xl">
                    <CardHeader>
                        <CardTitle>Delete your account</CardTitle>
                        <CardDescription>
                            Nothing is removed straight away. Your account is kept for {graceDays} day
                            {graceDays === 1 ? '' : 's'}, and you can cancel any time before then, from here or from the
                            link we email you.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <ConfirmDeletion graceDays={graceDays} />
                    </CardContent>
                </Card>
            )}
        </WorkspaceLayout>
    );
}

/** Its own dialog rather than <ConfirmDialog>: the confirmation carries a password and a typed word. */
function ConfirmDeletion({ graceDays }: { graceDays: number }) {
    const [open, setOpen] = useState(false);

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button variant="destructive">Delete my account</Button>
            </DialogTrigger>
            <DialogContent>
                <Form
                    action="/app/delete-account"
                    method="post"
                    options={{ preserveScroll: true }}
                    resetOnError={['password']}
                    onSuccess={() => setOpen(false)}
                    className="grid gap-5"
                >
                    {({ errors, processing }) => (
                        <>
                            <DialogHeader>
                                <DialogTitle>Delete your account?</DialogTitle>
                                <DialogDescription>
                                    Your account will be deleted in {graceDays} day{graceDays === 1 ? '' : 's'}. Type{' '}
                                    <strong>DELETE</strong> and enter your password to confirm.
                                </DialogDescription>
                            </DialogHeader>

                            <Field label="Confirmation" htmlFor="confirmation" error={errors.confirmation}>
                                <Input id="confirmation" name="confirmation" autoComplete="off" required />
                            </Field>

                            <Field label="Password" htmlFor="delete_password" error={errors.password}>
                                <Input
                                    id="delete_password"
                                    name="password"
                                    type="password"
                                    autoComplete="current-password"
                                    required
                                />
                            </Field>

                            <DialogFooter>
                                <DialogClose asChild>
                                    <Button type="button" variant="outline">
                                        Cancel
                                    </Button>
                                </DialogClose>
                                <Button type="submit" variant="destructive" disabled={processing}>
                                    Schedule deletion
                                </Button>
                            </DialogFooter>
                        </>
                    )}
                </Form>
            </DialogContent>
        </Dialog>
    );
}
