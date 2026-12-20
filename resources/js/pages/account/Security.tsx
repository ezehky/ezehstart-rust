import { Form, router, usePage } from '@inertiajs/react';
import { Fingerprint, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { ConfirmIdentity } from '@/components/confirm-identity';

import { Field, InputError } from '@/components/field';
import { ProviderIcon } from '@/components/social-sign-in';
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
import { browserSupportsWebAuthn, explainPasskeyError, registrationCredential } from '@/lib/passkeys';
import type { SharedProps } from '@/types';

interface TwoFactor {
    available: boolean;
    enabled: boolean;
    pending: { qr: string; secret: string } | null;
    recoveryCodesLeft: number;
    recoveryCodes: string[] | null;
}

interface ConnectedAccount {
    slug: string;
    label: string;
    connection: { nickname: string | null; email: string | null; created_at: string } | null;
}

interface Passkeys {
    available: boolean;
    keys: { id: number; name: string; created_at: string; last_used_at: string | null }[];
}

export default function Security({
    hasPassword,
    twoFactor,
    passkeys,
    connectedAccounts,
}: {
    hasPassword: boolean;
    twoFactor: TwoFactor;
    passkeys: Passkeys;
    connectedAccounts: ConnectedAccount[] | null;
}) {
    const prefix = useWorkspacePrefix();

    return (
        <WorkspaceLayout title="Security">
            <PageHeader title="Security" description="Your password and where you're signed in." />

            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>{hasPassword ? 'Change password' : 'Set a password'}</CardTitle>
                    <CardDescription>
                        {hasPassword
                            ? 'Changing it signs you out everywhere else.'
                            : 'Your account has no password yet. Set one to sign in with it as well as the way you do now.'}
                    </CardDescription>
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
                                <ConfirmIdentity
                                    hasPassword={hasPassword}
                                    purpose="set-password"
                                    prefix={prefix}
                                    errors={errors}
                                    id="current_password"
                                    passwordName="current_password"
                                    passwordLabel="Current password"
                                />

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
                                        {hasPassword ? 'Update password' : 'Set password'}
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
                    {!hasPassword ? (
                        <p className="text-sm text-muted-foreground">Set a password first, then you can do this.</p>
                    ) : (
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
                    )}
                </CardContent>
            </Card>
            {twoFactor.available && <TwoFactorCard twoFactor={twoFactor} prefix={prefix} hasPassword={hasPassword} />}
            {(passkeys.available || passkeys.keys.length > 0) && <PasskeysCard passkeys={passkeys} prefix={prefix} />}
            {connectedAccounts && connectedAccounts.length > 0 && (
                <ConnectedAccountsCard accounts={connectedAccounts} prefix={prefix} />
            )}
        </WorkspaceLayout>
    );
}

function TwoFactorCard({
    twoFactor,
    prefix,
    hasPassword,
}: {
    twoFactor: TwoFactor;
    prefix: string;
    hasPassword: boolean;
}) {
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
                        <DisableTwoFactor prefix={prefix} hasPassword={hasPassword} />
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
function DisableTwoFactor({ prefix, hasPassword }: { prefix: string; hasPassword: boolean }) {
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
                            <ConfirmIdentity
                                hasPassword={hasPassword}
                                purpose="disable-two-factor"
                                prefix={prefix}
                                errors={errors}
                                id="disable_password"
                            />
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

function ConnectedAccountsCard({ accounts, prefix }: { accounts: ConnectedAccount[]; prefix: string }) {
    return (
        <Card className="max-w-2xl">
            <CardHeader>
                <CardTitle>Connected accounts</CardTitle>
                <CardDescription>
                    Sign in with one of these instead of a password. While one is your only way in, it can't be
                    disconnected until you set a password.
                </CardDescription>
            </CardHeader>
            <CardContent>
                <ul className="divide-y rounded-md border">
                    {accounts.map((account) => (
                        <li key={account.slug} className="flex items-center gap-3 px-3 py-2.5">
                            <ProviderIcon slug={account.slug} className="size-5 shrink-0" />
                            <div className="grid min-w-0 flex-1">
                                <span className="text-sm font-medium">{account.label}</span>
                                <span className="truncate text-xs text-muted-foreground">
                                    {account.connection
                                        ? `Connected as ${account.connection.email ?? account.connection.nickname ?? 'you'}`
                                        : 'Not connected'}
                                </span>
                            </div>
                            {account.connection ? (
                                <ConfirmDialog
                                    trigger={
                                        <Button variant="outline" size="sm">
                                            Disconnect
                                        </Button>
                                    }
                                    title={`Disconnect ${account.label}?`}
                                    consequence={`You won't be able to sign in with ${account.label} until you connect it again.`}
                                    confirmLabel="Disconnect"
                                    href={`${prefix}/security/connected-accounts/${account.slug}`}
                                />
                            ) : (
                                <Button variant="outline" size="sm" asChild>
                                    <a href={`/auth/${account.slug}/redirect`}>Connect</a>
                                </Button>
                            )}
                        </li>
                    ))}
                </ul>
            </CardContent>
        </Card>
    );
}

function PasskeysCard({ passkeys, prefix }: { passkeys: Passkeys; prefix: string }) {
    const serverError = usePage().props.errors?.passkey as string | undefined;
    const [supported, setSupported] = useState(false);
    const [name, setName] = useState('');
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const date = (value: string) => new Date(value).toLocaleDateString(undefined, { dateStyle: 'medium' });

    useEffect(() => setSupported(browserSupportsWebAuthn()), []);

    const add = async () => {
        setBusy(true);
        setError(null);
        try {
            const credential = await registrationCredential(`${prefix}/security/passkey-challenges`);
            router.post(
                `${prefix}/security/passkeys`,
                { name: name.trim() || 'Passkey', credential },
                { preserveScroll: true, onSuccess: () => setName(''), onFinish: () => setBusy(false) },
            );
        } catch (failure) {
            setError(explainPasskeyError(failure));
            setBusy(false);
        }
    };

    return (
        <Card className="max-w-2xl">
            <CardHeader>
                <CardTitle>Passkeys</CardTitle>
                <CardDescription>
                    Sign in with your fingerprint, face or device PIN instead of a password. A passkey stays on your
                    device; this site only keeps its public half.
                </CardDescription>
            </CardHeader>
            <CardContent className="grid gap-5">
                {passkeys.keys.length > 0 && (
                    <ul className="divide-y rounded-md border">
                        {passkeys.keys.map((key) => (
                            <li key={key.id} className="flex items-center gap-3 px-3 py-2.5">
                                <Fingerprint className="size-4 shrink-0 text-muted-foreground" />
                                <div className="grid min-w-0 flex-1">
                                    <span className="truncate text-sm font-medium">{key.name}</span>
                                    <span className="text-xs text-muted-foreground">
                                        Added {date(key.created_at)}
                                        {key.last_used_at ? ` · last used ${date(key.last_used_at)}` : ' · never used'}
                                    </span>
                                </div>
                                <ConfirmDialog
                                    trigger={
                                        <Button variant="ghost" size="icon" aria-label={`Remove ${key.name}`}>
                                            <Trash2 />
                                        </Button>
                                    }
                                    title={`Remove "${key.name}"?`}
                                    consequence="This device can no longer sign in to your account with it. The passkey stays on the device until you delete it there."
                                    confirmLabel="Remove"
                                    href={`${prefix}/security/passkeys/${key.id}`}
                                />
                            </li>
                        ))}
                    </ul>
                )}

                {!passkeys.available ? (
                    <p className="text-sm text-muted-foreground">Passkeys are switched off for this site.</p>
                ) : !supported ? (
                    <p className="text-sm text-muted-foreground">This browser can't create passkeys.</p>
                ) : (
                    <div className="grid gap-2">
                        <div className="flex flex-col gap-3 sm:flex-row sm:items-end">
                            <div className="flex-1">
                                <Field label="Name this passkey" htmlFor="passkey_name">
                                    <Input
                                        id="passkey_name"
                                        value={name}
                                        onChange={(event) => setName(event.target.value)}
                                        placeholder="Work laptop"
                                        maxLength={100}
                                    />
                                </Field>
                            </div>
                            <Button type="button" variant="outline" disabled={busy} onClick={add}>
                                <Fingerprint /> Add a passkey
                            </Button>
                        </div>
                        <InputError message={error ?? serverError} />
                    </div>
                )}
            </CardContent>
        </Card>
    );
}
