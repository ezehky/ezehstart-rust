import { Link, usePage } from '@inertiajs/react';
import { Lock, Pencil, Plus, Trash2 } from 'lucide-react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type Role, type SharedProps } from '@/types';

export default function Index({ roles }: { roles: Role[] }) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['users.roles'];

    return (
        <WorkspaceLayout title="Roles">
            <PageHeader
                title="Roles"
                description="A role is a set of gates. An administrator holding several gets the highest access each one grants."
                actions={
                    covers(access, 'create') && (
                        <Button asChild>
                            <Link href="/app-splash/roles/create">
                                <Plus /> New role
                            </Link>
                        </Button>
                    )
                }
            />

            <Card className="py-0">
                <CardContent className="divide-y px-0">
                    {roles.map((role) => (
                        <div key={role.id} className="flex flex-wrap items-center gap-3 px-4 py-4">
                            <div className="grid flex-1 gap-1">
                                <div className="flex items-center gap-2 font-medium">
                                    {role.name}
                                    {role.is_protected && (
                                        <Lock className="size-3.5 text-muted-foreground" aria-label="Protected" />
                                    )}
                                    {!role.is_active && <Badge variant="outline">Inactive</Badge>}
                                </div>
                                {role.description && (
                                    <p className="text-sm text-muted-foreground">{role.description}</p>
                                )}
                            </div>

                            <span className="text-sm text-muted-foreground">
                                {role.users_count ?? 0} {role.users_count === 1 ? 'holder' : 'holders'}
                            </span>

                            {covers(access, 'modify') && (
                                <Button variant="outline" size="sm" asChild>
                                    <Link href={`/app-splash/roles/${role.id}/edit`}>
                                        <Pencil /> Edit
                                    </Link>
                                </Button>
                            )}

                            {covers(access, 'full') && !role.is_protected && (
                                <ConfirmDialog
                                    href={`/app-splash/roles/${role.id}`}
                                    title={`Delete the ${role.name} role?`}
                                    consequence="A role that anybody still holds can't be deleted. This can't be undone."
                                    trigger={
                                        <Button variant="ghost" size="sm" className="text-destructive">
                                            <Trash2 /> Delete
                                        </Button>
                                    }
                                />
                            )}
                        </div>
                    ))}
                </CardContent>
            </Card>
        </WorkspaceLayout>
    );
}
