import { Form, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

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
import WorkspaceLayout, { useWorkspacePrefix } from '@/layouts/workspace-layout';
import type { SharedProps } from '@/types';

interface TwoFactor {
    available: boolean;
    enabled: boolean;
    pending: { qr: string; secret: string } | null;
    recoveryCodesLeft: number;
    recoveryCodes: string[] | null;
}

export default function Security({ twoFactor }: { twoFactor: TwoFactor }) {
    const prefix = useWorkspacePrefix();

    return (
        <WorkspaceLayout title="Security">
            <PageHeader title="Security" description="Your password and where you're signed in." />

            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>Change password</CardTitle>
                    <CardDescription>Changing it signs you out everywhere else.</CardDescription>
                </CardHeader>
                <CardContent>
                    <Form
                        action={`${prefix}/security/password`}
                        method="put"
                        options={{ preserveScroll: true }}
                        resetOnSuccess
                        resetOnError
                        className="grid gap-5"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Current password"
                                    htmlFor="current_password"
                                    error={errors.current_password}
                                >
                                    <Input
                                        id="current_password"
                                        name="current_password"
                                        type="password"
                                        autoComplete="current-password"
                                        required
                                    />
                                </Field>

                                <Field label="New password" htmlFor="password" error={errors.password}>
                                    <Input
                                        id="password"
                                        name="password"
                                        type="password"
                                        autoComplete="new-password"
                                        required
                                    />
                                </Field>

                                <Field
                                    label="Confirm new password"
                                    htmlFor="password_confirmation"
                                    error={errors.password_confirmation}
                                >
                                    <Input
                                        id="password_confirmation"
                                        name="password_confirmation"
                                        type="password"
                                        autoComplete="new-password"
                                        required
                                    />
                                </Field>

                                <div>
                                    <Button type="submit" disabled={processing}>
                                        Update password
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>

            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>Other devices</CardTitle>
                    <CardDescription>
                        Sign out of every other browser and device, for instance after using a shared computer.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <Form
                        action={`${prefix}/security/other-sessions`}
                        method="delete"
                        options={{ preserveScroll: true }}
                        resetOnSuccess
                        resetOnError
                        className="grid gap-5 sm:grid-cols-[1fr_auto] sm:items-end"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Confirm with your password"
                                    htmlFor="other_sessions_password"
                                    error={errors.password}
                                >
                                    <Input
                                        id="other_sessions_password"
                                        name="password"
                                        type="password"
                                        autoComplete="current-password"
                                        required
                                    />
                                </Field>
                                <Button type="submit" variant="outline" disabled={processing}>
                                    Sign out other devices
                                </Button>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
            {twoFactor.available && <TwoFactorCard twoFactor={twoFactor} prefix={prefix} />}
        </WorkspaceLayout>
    );
}

function TwoFactorCard({ twoFactor, prefix }: { twoFactor: TwoFactor; prefix: string }) {
    const { name } = usePage<SharedProps>().props;

    return (
        <Card className="max-w-2xl">
            <CardHeader>
                <CardTitle>Two-factor authentication</CardTitle>
                <CardDescription>
                    {twoFactor.enabled
                        ? `On. Signing in asks for a code from your authenticator app. ${twoFactor.recoveryCodesLeft} recovery code${twoFactor.recoveryCodesLeft === 1 ? '' : 's'} left.`
                        : 'Ask for a code from an authenticator app as well as your password when you sign in.'}
                </CardDescription>
            </CardHeader>
            <CardContent className="grid gap-5">
                {twoFactor.recoveryCodes && <RecoveryCodes codes={twoFactor.recoveryCodes} siteName={name} />}

                {twoFactor.pending ? (
                    <div className="grid gap-5">
                        <p className="text-sm">
                            Scan this code with your authenticator app, then enter the six-digit code it shows.
                        </p>
                        <div
                            className="w-fit rounded-md border bg-white p-3"
                            dangerouslySetInnerHTML={{ __html: twoFactor.pending.qr }}
                        />
                        <p className="text-sm text-muted-foreground">
                            Can't scan it? Enter this key instead:{' '}
                            <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-foreground">
                                {twoFactor.pending.secret}
                            </code>
                        </p>
                        <Form
                            action={`${prefix}/security/two-factor`}
                            method="put"
                            options={{ preserveScroll: true }}
                            resetOnError
                            className="grid gap-5 sm:grid-cols-[1fr_auto_auto] sm:items-end"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Code" htmlFor="two_factor_code" error={errors.code}>
                                        <Input
                                            id="two_factor_code"
                                            name="code"
                                            inputMode="numeric"
                                            autoComplete="one-time-code"
                                            maxLength={6}
                                            required
                                        />
                                    </Field>
                                    <Button type="submit" disabled={processing}>
                                        Confirm
                                    </Button>
                                    <Button
                                        type="button"
                                        variant="ghost"
                                        onClick={() =>
                                            router.delete(`${prefix}/security/two-factor`, { preserveScroll: true })
                                        }
                                    >
                                        Cancel
                                    </Button>
                                </>
                            )}
                        </Form>
                    </div>
                ) : twoFactor.enabled ? (
                    <div className="flex flex-wrap gap-2">
                        <ConfirmDialog
                            trigger={<Button variant="outline">New recovery codes</Button>}
                            title="Generate new recovery codes?"
                            consequence="Your current recovery codes stop working straight away."
                            confirmLabel="Generate"
                            href={`${prefix}/security/recovery-codes`}
                            method="post"
                        />
                        <DisableTwoFactor prefix={prefix} />
                    </div>
                ) : (
                    <div>
                        <Button
                            onClick={() => router.post(`${prefix}/security/two-factor`, {}, { preserveScroll: true })}
                        >
                            Turn on two-factor
                        </Button>
                    </div>
                )}
            </CardContent>
        </Card>
    );
}

/** Shown once, straight after they're made: the server never sends them again. */
function RecoveryCodes({ codes, siteName }: { codes: string[]; siteName: string }) {
    function download() {
        const text = [
            `${siteName} - two-factor recovery codes`,
            `Generated ${new Date().toLocaleDateString()}`,
            '',
            'Each code works once. Keep this file somewhere you can reach without',
            'the device your authenticator app is on.',
            '',
            ...codes.map((code) => `  ${code}`),
            '',
        ].join('\n');
        const link = document.createElement('a');

        link.href = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
        link.download = `${siteName.toLowerCase().replace(/[^a-z0-9]+/g, '-')}-recovery-codes.txt`;
        link.click();
        URL.revokeObjectURL(link.href);
    }

    return (
        <div className="grid gap-3 rounded-md border border-primary/30 bg-primary/5 p-4">
            <p className="text-sm font-medium">
                Save these recovery codes now. Each works once, and you won't see them again.
            </p>
            <ul className="grid grid-cols-2 gap-1 font-mono text-sm">
                {codes.map((code) => (
                    <li key={code}>{code}</li>
                ))}
            </ul>
            <div>
                <Button variant="outline" size="sm" onClick={download}>
                    Download as a file
                </Button>
            </div>
        </div>
    );
}

/** Its own dialog rather than <ConfirmDialog>, because turning it off asks for the password. */
function DisableTwoFactor({ prefix }: { prefix: string }) {
    const [open, setOpen] = useState(false);

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button variant="destructive">Turn off</Button>
            </DialogTrigger>
            <DialogContent>
                <Form
                    action={`${prefix}/security/two-factor`}
                    method="delete"
                    options={{ preserveScroll: true }}
                    resetOnError
                    onSuccess={() => setOpen(false)}
                    className="grid gap-5"
                >
                    {({ errors, processing }) => (
                        <>
                            <DialogHeader>
                                <DialogTitle>Turn off two-factor authentication?</DialogTitle>
                                <DialogDescription>
                                    Signing in will ask for your password only. Your recovery codes stop working.
                                </DialogDescription>
                            </DialogHeader>
                            <Field label="Password" htmlFor="disable_password" error={errors.password}>
                                <Input
                                    id="disable_password"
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
                                    Turn off
                                </Button>
                            </DialogFooter>
                        </>
                    )}
                </Form>
            </DialogContent>
        </Dialog>
    );
}
