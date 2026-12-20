import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { formatDate } from '@/components/activity-list';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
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
    DialogTrigger,
} from '@/components/ui/dialog';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type Policy, type PolicyStatus, type PolicyType, type SharedProps } from '@/types';

interface TypeInfo {
    value: PolicyType;
    title: string;
    path: string;
}

const statusLabels: Record<PolicyStatus, string> = { draft: 'Draft', published: 'In force', archived: 'Superseded' };

export default function Index({
    policies,
    types,
    memberCount,
}: {
    policies: Policy[];
    types: TypeInfo[];
    memberCount: number;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const canCreate = covers(gates['static.policies'], 'create');
    const canModify = covers(gates['static.policies'], 'modify');

    return (
        <WorkspaceLayout title="Policies">
            <PageHeader
                title="Policies"
                description="The terms, privacy and cookie pages. A published version is never edited: draft a new one, so the exact text each person accepted stays on record."
            />

            {types.map((type) => {
                const versions = policies.filter((policy) => policy.policy_type === type.value);

                return (
                    <Card key={type.value}>
                        <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
                            <div className="grid gap-1">
                                <CardTitle>{type.title}</CardTitle>
                                <CardDescription>
                                    <a href={type.path} target="_blank" rel="noreferrer" className="hover:underline">
                                        {type.path}
                                    </a>
                                </CardDescription>
                            </div>
                            {canCreate && (
                                <Button asChild size="sm" variant="outline">
                                    <Link href={`/app-splash/policies/create?policy_type=${type.value}`}>
                                        Draft new version
                                    </Link>
                                </Button>
                            )}
                        </CardHeader>
                        <CardContent>
                            {versions.length === 0 ? (
                                <p className="text-sm text-muted-foreground">
                                    Nothing drafted yet. The public page says so until a version is published.
                                </p>
                            ) : (
                                <div className="overflow-x-auto">
                                    <table className="w-full text-sm">
                                        <thead className="text-left text-muted-foreground">
                                            <tr className="border-b">
                                                <th className="py-2 pr-4 font-medium">Version</th>
                                                <th className="py-2 pr-4 font-medium">Title</th>
                                                <th className="py-2 pr-4 font-medium">Status</th>
                                                <th className="py-2 pr-4 font-medium">Consent</th>
                                                <th className="py-2 pr-4 font-medium">Accepted by</th>
                                                <th className="py-2 pr-4 font-medium">In force from</th>
                                                <th className="py-2 font-medium" />
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {versions.map((policy) => (
                                                <tr key={policy.id} className="border-b last:border-0">
                                                    <td className="py-2 pr-4 font-medium">v{policy.version}</td>
                                                    <td className="py-2 pr-4">{policy.title}</td>
                                                    <td className="py-2 pr-4">
                                                        <Badge
                                                            variant={
                                                                policy.status === 'published'
                                                                    ? 'default'
                                                                    : policy.status === 'draft'
                                                                      ? 'outline'
                                                                      : 'secondary'
                                                            }
                                                        >
                                                            {statusLabels[policy.status]}
                                                        </Badge>
                                                    </td>
                                                    <td className="py-2 pr-4">
                                                        {policy.requires_consent ? 'Required' : 'Not asked'}
                                                    </td>
                                                    <td className="py-2 pr-4">{policy.consents_count ?? 0}</td>
                                                    <td className="py-2 pr-4 text-muted-foreground">
                                                        {policy.effective_at ? formatDate(policy.effective_at) : '—'}
                                                    </td>
                                                    <td className="py-2 text-right whitespace-nowrap">
                                                        {policy.status === 'draft' && canModify && (
                                                            <>
                                                                <Button asChild size="sm" variant="ghost">
                                                                    <Link
                                                                        href={`/app-splash/policies/${policy.id}/edit`}
                                                                    >
                                                                        Edit
                                                                    </Link>
                                                                </Button>
                                                                <Button asChild size="sm" variant="ghost">
                                                                    <a
                                                                        href={`/app-splash/policies/${policy.id}/preview`}
                                                                        target="_blank"
                                                                        rel="noreferrer"
                                                                    >
                                                                        Preview
                                                                    </a>
                                                                </Button>
                                                                <PublishDialog
                                                                    policy={policy}
                                                                    memberCount={memberCount}
                                                                />
                                                            </>
                                                        )}
                                                        {policy.status !== 'draft' && (
                                                            <Button asChild size="sm" variant="ghost">
                                                                <a
                                                                    href={`${type.path}?version=${encodeURIComponent(policy.version)}`}
                                                                    target="_blank"
                                                                    rel="noreferrer"
                                                                >
                                                                    View
                                                                </a>
                                                            </Button>
                                                        )}
                                                    </td>
                                                </tr>
                                            ))}
                                        </tbody>
                                    </table>
                                </div>
                            )}
                        </CardContent>
                    </Card>
                );
            })}
        </WorkspaceLayout>
    );
}

/** Publishing can't be undone, so the dialog says what it costs before anything changes. */
function PublishDialog({ policy, memberCount }: { policy: Policy; memberCount: number }) {
    const [open, setOpen] = useState(false);
    const [notify, setNotify] = useState(false);
    const [processing, setProcessing] = useState(false);

    function publish() {
        router.post(
            `/app-splash/policies/${policy.id}/publication`,
            { notify_members: notify },
            {
                preserveScroll: true,
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onSuccess: () => setOpen(false),
            },
        );
    }

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button size="sm">Publish</Button>
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>
                        Publish {policy.title} v{policy.version}?
                    </DialogTitle>
                    <DialogDescription>
                        It goes into force now and the version it replaces is kept as superseded. Once published it
                        can't be edited, only replaced by a newer draft.
                        {policy.requires_consent &&
                            ' Every member will be asked to accept it the next time they sign in.'}
                    </DialogDescription>
                </DialogHeader>
                <Label className="items-start font-normal">
                    <Checkbox
                        checked={notify}
                        onCheckedChange={(checked) => setNotify(checked === true)}
                        className="mt-0.5"
                    />
                    <span>
                        Email every active member about it ({memberCount.toLocaleString()}{' '}
                        {memberCount === 1 ? 'person' : 'people'})
                    </span>
                </Label>
                <DialogFooter>
                    <DialogClose asChild>
                        <Button variant="outline">Cancel</Button>
                    </DialogClose>
                    <Button onClick={publish} disabled={processing}>
                        Publish
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}
