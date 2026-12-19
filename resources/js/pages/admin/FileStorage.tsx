import { router, useForm, usePage } from '@inertiajs/react';
import { CheckCircle2, Globe, KeyRound, RefreshCw } from 'lucide-react';
import { useState } from 'react';

import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

interface Status {
    active: string;
    source: string;
    configured: boolean;
    missing: string[];
    public_url: string | null;
    pending: number;
}

interface SyncResult {
    moved: number;
    failed: number[];
    remaining: number;
}

const plural = (count: number, noun: string) => `${count.toLocaleString()} ${noun}${count === 1 ? '' : 's'}`;

export default function FileStorage({
    storage,
    status,
}: {
    storage: { cloud: boolean; public_url: string };
    status: Status;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const readOnly = !covers(gates['config.file-storage'], 'modify');
    const form = useForm({ cloud: storage.cloud, public_url: storage.public_url });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.put('/app-splash/file-storage', { preserveScroll: true });
    }

    return (
        <WorkspaceLayout title="File storage">
            <PageHeader
                title="File storage"
                description="Where uploaded files are kept: this server, or a Cloudflare R2 bucket."
            />

            <div className="grid gap-6 lg:grid-cols-3">
                <form onSubmit={submit} className="grid content-start gap-6 lg:col-span-2">
                    <Card>
                        <CardHeader>
                            <CardTitle>Cloudflare R2</CardTitle>
                            <CardDescription>
                                Optional. Turned on, new library images go to your R2 bucket instead of this server.
                                Turning it on or off moves nothing by itself: files already uploaded keep working where
                                they are until you sync them.
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="grid gap-5">
                            <div className="grid gap-1">
                                <Label htmlFor="cloud" className="font-normal">
                                    <Checkbox
                                        id="cloud"
                                        checked={form.data.cloud}
                                        onCheckedChange={(checked) => form.setData('cloud', checked === true)}
                                        disabled={readOnly}
                                    />
                                    Store new uploads on Cloudflare R2
                                </Label>
                                <p className="text-sm text-muted-foreground">
                                    Needs the keys in .env. Until they are all there, uploads stay on this server
                                    whatever this says.
                                </p>
                            </div>

                            {form.data.cloud && (
                                <Field
                                    label="Public address"
                                    htmlFor="public_url"
                                    error={form.errors.public_url}
                                    hint="The bucket's r2.dev address or your custom domain, which browsers load images from. Leave empty to use R2_PUBLIC_URL from .env."
                                >
                                    <Input
                                        id="public_url"
                                        type="url"
                                        placeholder="https://media.example.com"
                                        value={form.data.public_url}
                                        onChange={(event) => form.setData('public_url', event.target.value)}
                                        disabled={readOnly}
                                    />
                                </Field>
                            )}
                        </CardContent>
                    </Card>

                    {!readOnly && (
                        <div>
                            <Button type="submit" disabled={form.processing}>
                                Save storage
                            </Button>
                        </div>
                    )}
                </form>

                <div className="grid content-start gap-6">
                    <StatusCard status={status} />
                    {status.configured && <SyncCard status={status} readOnly={readOnly} />}
                </div>
            </div>
        </WorkspaceLayout>
    );
}

function Notice({
    icon: Icon,
    tone,
    children,
}: {
    icon: typeof KeyRound;
    tone: 'amber' | 'emerald';
    children: React.ReactNode;
}) {
    const tones = {
        amber: 'border-amber-500/30 bg-amber-500/10 text-amber-900 dark:text-amber-200',
        emerald: 'border-emerald-500/30 bg-emerald-500/10 text-emerald-900 dark:text-emerald-200',
    };

    return (
        <div className={`flex gap-2 rounded-md border px-3 py-2 text-sm ${tones[tone]}`}>
            <Icon className="mt-0.5 size-4 shrink-0" />
            <div>{children}</div>
        </div>
    );
}

function StatusCard({ status }: { status: Status }) {
    return (
        <Card>
            <CardHeader>
                <CardTitle>Status</CardTitle>
                <CardDescription>
                    New uploads go to <strong className="text-foreground">{status.active}</strong>.
                </CardDescription>
            </CardHeader>
            <CardContent>
                {status.missing.length > 0 ? (
                    <Notice icon={KeyRound} tone="amber">
                        Not set in .env: {status.missing.join(', ')}. Restart the app after changing .env.
                    </Notice>
                ) : !status.public_url ? (
                    <Notice icon={Globe} tone="amber">
                        The keys are in place, but there is no public address yet. Give one here or as R2_PUBLIC_URL.
                    </Notice>
                ) : (
                    <Notice icon={CheckCircle2} tone="emerald">
                        R2 is reachable at {status.public_url}.
                    </Notice>
                )}
            </CardContent>
        </Card>
    );
}

/**
 * The sync runs here, one small batch a request, so no single request carries the whole library.
 * Images a batch couldn't move are sent back with each request so the server skips them.
 */
function SyncCard({ status, readOnly }: { status: Status; readOnly: boolean }) {
    const [confirming, setConfirming] = useState(false);
    const [syncing, setSyncing] = useState(false);
    const [moved, setMoved] = useState(0);
    const [remaining, setRemaining] = useState(status.pending);
    const [outcome, setOutcome] = useState<string | null>(null);

    async function start() {
        setConfirming(false);
        setSyncing(true);
        setOutcome(null);

        const skip: number[] = [];
        let total = 0;

        for (;;) {
            const result = await batch(skip, total);

            if (!result) {
                setOutcome(`The sync stopped after ${plural(total, 'file')}. Try again to carry on.`);
                break;
            }

            total += result.moved;
            skip.push(...result.failed);
            setMoved(total);
            setRemaining(result.remaining);

            if (result.remaining === 0) {
                setOutcome(
                    skip.length > 0
                        ? `Moved ${plural(total, 'file')} to ${status.active}. ${plural(skip.length, 'file')} could not be moved; the server log has the reason.`
                        : `Moved ${plural(total, 'file')} to ${status.active}.`,
                );
                break;
            }
        }

        setSyncing(false);
        router.reload({ only: ['status'] });
    }

    return (
        <Card>
            <CardHeader>
                <CardTitle>Sync to {status.active}</CardTitle>
                <CardDescription>
                    {syncing
                        ? `Moving… ${plural(moved, 'file')} so far, ${remaining.toLocaleString()} to go. Keep this page open.`
                        : status.pending > 0
                          ? `${plural(status.pending, 'image')} still on ${status.source}. Each one is copied, checked, then removed from where it was.`
                          : `Every library image is already on ${status.active}.`}
                </CardDescription>
            </CardHeader>
            <CardContent className="grid gap-3">
                {outcome && <p className="text-sm">{outcome}</p>}
                {!readOnly && (
                    <div>
                        <Button
                            type="button"
                            variant="outline"
                            disabled={syncing || status.pending === 0}
                            onClick={() => setConfirming(true)}
                        >
                            <RefreshCw className={syncing ? 'animate-spin' : undefined} />
                            Sync now
                        </Button>
                    </div>
                )}
            </CardContent>

            <Dialog open={confirming} onOpenChange={setConfirming}>
                <DialogContent>
                    <DialogHeader>
                        <DialogTitle>Move every file to {status.active}?</DialogTitle>
                        <DialogDescription>
                            {plural(status.pending, 'image')} will be copied to {status.active}, checked, and then
                            removed from {status.source}. Keep this page open until it finishes.
                        </DialogDescription>
                    </DialogHeader>
                    <DialogFooter>
                        <DialogClose asChild>
                            <Button variant="outline">Cancel</Button>
                        </DialogClose>
                        <Button onClick={start}>Start the sync</Button>
                    </DialogFooter>
                </DialogContent>
            </Dialog>
        </Card>
    );
}

function batch(skip: number[], moved: number): Promise<SyncResult | null> {
    return new Promise((resolve) => {
        let result: SyncResult | null = null;

        router.post(
            '/app-splash/storage-syncs',
            { skip, moved },
            {
                preserveScroll: true,
                preserveState: true,
                onSuccess: (page) => {
                    result =
                        ((page.flash as Record<string, unknown> | undefined)?.sync as SyncResult | undefined) ?? null;
                },
                onFinish: () => resolve(result),
            },
        );
    });
}
