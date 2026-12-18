import { usePage } from '@inertiajs/react';

import { formatDate } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { PageHeader } from '@/components/page-header';
import { Pagination } from '@/components/pagination';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type Paginated, type SharedProps, type User } from '@/types';

export default function Index({ accounts }: { accounts: Paginated<User> }) {
    const { gates } = usePage<SharedProps>().props.auth;
    const canRestore = covers(gates['users.deleted'], 'modify');
    const canPurge = covers(gates['users.deleted'], 'full');

    return (
        <WorkspaceLayout title="Deleted accounts">
            <PageHeader
                title="Deleted accounts"
                description="Accounts anonymized at the end of their deletion window, kept because other records point at them."
            />

            <Card className="py-0">
                <CardContent className="overflow-x-auto px-0">
                    {accounts.data.length === 0 ? (
                        <p className="px-4 py-6 text-sm text-muted-foreground">No deleted accounts.</p>
                    ) : (
                        <table className="w-full text-sm">
                            <thead className="border-b text-left text-muted-foreground">
                                <tr>
                                    <th className="px-4 py-3 font-medium">Account</th>
                                    <th className="px-4 py-3 font-medium">Joined</th>
                                    <th className="px-4 py-3 font-medium">Deleted</th>
                                    <th className="px-4 py-3" />
                                </tr>
                            </thead>
                            <tbody className="divide-y">
                                {accounts.data.map((account) => (
                                    <tr key={account.id}>
                                        <td className="px-4 py-3">
                                            <span className="font-medium">#{account.id}</span>{' '}
                                            <span className="text-muted-foreground">{account.email}</span>
                                        </td>
                                        <td className="px-4 py-3">{formatDate(account.created_at)}</td>
                                        <td className="px-4 py-3">
                                            {account.deleted_at && formatDate(account.deleted_at)}
                                        </td>
                                        <td className="px-4 py-3">
                                            <div className="flex justify-end gap-2">
                                                {canRestore && (
                                                    <ConfirmDialog
                                                        trigger={
                                                            <Button variant="outline" size="sm">
                                                                Restore record
                                                            </Button>
                                                        }
                                                        title="Restore this record?"
                                                        consequence="The anonymized row returns to the listings so history pointing at it resolves again. Nobody gets their account back: the name, email and password were already overwritten."
                                                        confirmLabel="Restore"
                                                        href={`/app-splash/deleted-accounts/${account.id}`}
                                                        method="put"
                                                    />
                                                )}
                                                {canPurge && (
                                                    <ConfirmDialog
                                                        trigger={
                                                            <Button variant="destructive" size="sm">
                                                                Purge
                                                            </Button>
                                                        }
                                                        title="Purge this account for good?"
                                                        consequence="The row and the history it kept are removed permanently. This can't be undone."
                                                        confirmLabel="Purge"
                                                        href={`/app-splash/deleted-accounts/${account.id}`}
                                                    />
                                                )}
                                            </div>
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    )}
                </CardContent>
            </Card>

            <Pagination page={accounts} />
        </WorkspaceLayout>
    );
}
