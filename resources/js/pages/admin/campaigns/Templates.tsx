import { Link, usePage } from '@inertiajs/react';
import { Pencil, Plus, Trash2 } from 'lucide-react';

import { formatDate } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

import { MarketingTabs } from './Sections';

const url = '/app-splash/email-templates';

export default function Templates({
    templates,
}: {
    templates: {
        id: number;
        name: string;
        description: string | null;
        system_email: string | null;
        blocks: number;
        used_count: number;
        updated_at: string;
    }[];
}) {
    const gates = usePage<SharedProps>().props.auth.gates;
    const access = gates['marketing.templates'];

    return (
        <WorkspaceLayout title="Email templates">
            <PageHeader
                title="Email templates"
                description="Starting points for campaigns. A campaign copies its template, so editing one here never changes a campaign already made."
                actions={
                    covers(access, 'create') && (
                        <Button asChild>
                            <Link href={`${url}/create`}>
                                <Plus /> New template
                            </Link>
                        </Button>
                    )
                }
            />
            <MarketingTabs current="templates" />

            {templates.length === 0 ? (
                <p className="rounded-md border border-dashed p-10 text-center text-sm text-muted-foreground">
                    No templates yet.
                </p>
            ) : (
                <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
                    {templates.map((template) => (
                        <Card key={template.id}>
                            <CardHeader>
                                <CardTitle className="flex flex-wrap items-center gap-2">
                                    {template.name}
                                    {template.system_email && (
                                        <Badge variant="secondary">Stands in for: {template.system_email}</Badge>
                                    )}
                                </CardTitle>
                            </CardHeader>
                            <CardContent className="grid gap-3">
                                {template.description && (
                                    <p className="text-sm text-muted-foreground">{template.description}</p>
                                )}
                                <p className="text-xs text-muted-foreground">
                                    {template.blocks} block{template.blocks === 1 ? '' : 's'} · used{' '}
                                    {template.used_count} time{template.used_count === 1 ? '' : 's'} · edited{' '}
                                    {formatDate(template.updated_at)}
                                </p>
                                <div className="flex flex-wrap gap-2">
                                    {covers(gates['marketing.campaigns'], 'create') && (
                                        <Button size="sm" asChild>
                                            <Link href={`/app-splash/campaigns/create?template=${template.id}`}>
                                                Use it
                                            </Link>
                                        </Button>
                                    )}
                                    {covers(access, 'modify') && (
                                        <Button size="sm" variant="outline" asChild>
                                            <Link href={`${url}/${template.id}/edit`}>
                                                <Pencil /> Edit
                                            </Link>
                                        </Button>
                                    )}
                                    {covers(access, 'full') && (
                                        <ConfirmDialog
                                            trigger={
                                                <Button size="sm" variant="outline">
                                                    <Trash2 /> Delete
                                                </Button>
                                            }
                                            title={`Delete ${template.name}?`}
                                            consequence="Campaigns made from it keep their own copy and are not affected."
                                            href={`${url}/${template.id}`}
                                        />
                                    )}
                                </div>
                            </CardContent>
                        </Card>
                    ))}
                </div>
            )}
        </WorkspaceLayout>
    );
}
