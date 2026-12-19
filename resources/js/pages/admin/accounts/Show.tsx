import { Form, Link, usePage } from '@inertiajs/react';
import { ArrowLeft, Eye, Images, Video } from 'lucide-react';

import { formatAction, formatDate, type ActivityLog } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type Role, type SharedProps, type User, userStatusLabels } from '@/types';

interface Profile {
    gender: string | null;
    city: string | null;
    work: string | null;
    bio: string | null;
}

interface Props {
    account: User;
    profile: Profile | null;
    roles: Role[];
    activity: ActivityLog[];
}

export default function Show({ account, profile, roles, activity }: Props) {
    const { gates } = usePage<SharedProps>().props.auth;
    const isAdmin = account.user_type === 'admin';
    const listing = isAdmin
        ? { href: '/app-splash/admins', title: 'Administrators', gate: 'users.admins' }
        : { href: '/app-splash/members', title: 'Members', gate: 'users.members' };
    const canModify = covers(gates[listing.gate], 'modify');
    const canImpersonate = !isAdmin && covers(gates[listing.gate], 'full');
    const canSeeLibrary = !isAdmin && !account.deleted_at && covers(gates['content.image-library'], 'view');
    const canSeeVideos = !isAdmin && !account.deleted_at && covers(gates['content.video-library'], 'view');
    const inDeletionFlow = account.status === 'pending_deletion' || account.status === 'deleted';

    return (
        <WorkspaceLayout title={account.name}>
            <Link
                href={listing.href}
                className="flex w-fit items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
            >
                <ArrowLeft className="size-4" /> {listing.title}
            </Link>

            <PageHeader
                title={account.name}
                description={account.email}
                actions={
                    <>
                        {canSeeLibrary && (
                            <Button variant="outline" asChild>
                                <Link href={`/app-splash/members/${account.id}/images`}>
                                    <Images /> Image library
                                </Link>
                            </Button>
                        )}
                        {canSeeVideos && (
                            <Button variant="outline" asChild>
                                <Link href={`/app-splash/members/${account.id}/videos`}>
                                    <Video /> Video library
                                </Link>
                            </Button>
                        )}
                        {canImpersonate && account.status === 'active' && (
                            <ConfirmDialog
                                trigger={
                                    <Button variant="outline">
                                        <Eye /> View as {account.name.split(' ')[0]}
                                    </Button>
                                }
                                title={`View the site as ${account.name}?`}
                                consequence="You'll see exactly what they see for up to an hour. Account changes stay closed, and both ends are logged under your name."
                                confirmLabel="View as them"
                                href={`/app-splash/members/${account.id}/impersonation`}
                                method="post"
                            />
                        )}
                    </>
                }
            />

            <div className="grid gap-6 lg:grid-cols-[2fr_3fr]">
                <div className="grid content-start gap-6">
                    <Card>
                        <CardHeader>
                            <CardTitle>Details</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
                                <dt className="text-muted-foreground">Status</dt>
                                <dd>
                                    <Badge variant={account.status === 'active' ? 'secondary' : 'destructive'}>
                                        {userStatusLabels[account.status]}
                                    </Badge>
                                </dd>
                                <dt className="text-muted-foreground">Email</dt>
                                <dd>{account.email_verified_at ? 'Verified' : 'Unverified'}</dd>
                                <dt className="text-muted-foreground">Phone</dt>
                                <dd>{account.phone_number ?? '—'}</dd>
                                <dt className="text-muted-foreground">Joined</dt>
                                <dd>{formatDate(account.created_at)}</dd>
                                <dt className="text-muted-foreground">Last seen</dt>
                                <dd>{account.last_seen_at ? formatDate(account.last_seen_at) : 'Never'}</dd>
                                {account.deletion_scheduled_at && (
                                    <>
                                        <dt className="text-muted-foreground">Deletion on</dt>
                                        <dd>{formatDate(account.deletion_scheduled_at)}</dd>
                                    </>
                                )}
                                {profile?.city && (
                                    <>
                                        <dt className="text-muted-foreground">City</dt>
                                        <dd>{profile.city}</dd>
                                    </>
                                )}
                                {profile?.work && (
                                    <>
                                        <dt className="text-muted-foreground">Work</dt>
                                        <dd>{profile.work}</dd>
                                    </>
                                )}
                            </dl>
                        </CardContent>
                    </Card>

                    {isAdmin && (
                        <Card>
                            <CardHeader>
                                <CardTitle>Roles</CardTitle>
                                <CardDescription>Managed from the administrators listing.</CardDescription>
                            </CardHeader>
                            <CardContent className="flex flex-wrap gap-1">
                                {roles.length === 0 && <span className="text-sm text-muted-foreground">No roles</span>}
                                {roles.map((role) => (
                                    <Badge key={role.id} variant="secondary">
                                        {role.name}
                                    </Badge>
                                ))}
                            </CardContent>
                        </Card>
                    )}

                    {canModify && (
                        <Card>
                            <CardHeader>
                                <CardTitle>Edit account</CardTitle>
                                <CardDescription>Every change is written to the activity log.</CardDescription>
                            </CardHeader>
                            <CardContent>
                                <Form
                                    action={`${listing.href}/${account.id}`}
                                    method="put"
                                    options={{ preserveScroll: true }}
                                    resetOnSuccess={['password']}
                                    className="grid gap-5"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <Field label="Name" htmlFor="name" error={errors.name}>
                                                <Input id="name" name="name" defaultValue={account.name} required />
                                            </Field>
                                            <Field label="Email" htmlFor="email" error={errors.email}>
                                                <Input
                                                    id="email"
                                                    name="email"
                                                    type="email"
                                                    defaultValue={account.email}
                                                    required
                                                />
                                            </Field>
                                            <Field label="Phone" htmlFor="phone_number" error={errors.phone_number}>
                                                <Input
                                                    id="phone_number"
                                                    name="phone_number"
                                                    defaultValue={account.phone_number ?? ''}
                                                />
                                            </Field>
                                            <Field
                                                label="New password"
                                                htmlFor="password"
                                                error={errors.password}
                                                hint="Leave empty to keep the current one."
                                            >
                                                <Input
                                                    id="password"
                                                    name="password"
                                                    type="password"
                                                    autoComplete="new-password"
                                                />
                                            </Field>
                                            <div className="grid gap-2">
                                                <Label htmlFor="active" className="font-normal">
                                                    <Checkbox
                                                        id="active"
                                                        name="active"
                                                        value="1"
                                                        defaultChecked={account.status !== 'suspended'}
                                                        disabled={inDeletionFlow}
                                                    />
                                                    Active (unchecked suspends the account)
                                                </Label>
                                                {inDeletionFlow && (
                                                    <p className="text-xs text-muted-foreground">
                                                        The account is in its deletion flow, so its status stays as it
                                                        is.
                                                    </p>
                                                )}
                                                {errors.active && (
                                                    <p className="text-sm text-destructive">{errors.active}</p>
                                                )}
                                            </div>
                                            <div>
                                                <Button type="submit" disabled={processing}>
                                                    Save account
                                                </Button>
                                            </div>
                                        </>
                                    )}
                                </Form>
                            </CardContent>
                        </Card>
                    )}
                </div>

                <Card className="content-start">
                    <CardHeader>
                        <CardTitle>Recent activity</CardTitle>
                        <CardDescription>What this account did most recently.</CardDescription>
                    </CardHeader>
                    <CardContent>
                        {activity.length === 0 ? (
                            <p className="text-sm text-muted-foreground">Nothing yet.</p>
                        ) : (
                            <ul className="divide-y text-sm">
                                {activity.map((entry) => (
                                    <li key={entry.id} className="grid gap-0.5 py-2.5">
                                        <span className="font-medium">{formatAction(entry.action)}</span>
                                        <span className="text-muted-foreground">{entry.description}</span>
                                        <span className="text-xs text-muted-foreground">
                                            {formatDate(entry.created_at)}
                                            {entry.ip_address && ` · ${entry.ip_address}`}
                                        </span>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </CardContent>
                </Card>
            </div>
        </WorkspaceLayout>
    );
}
