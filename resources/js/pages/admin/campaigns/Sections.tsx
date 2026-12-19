import { Link, usePage } from '@inertiajs/react';
import { Pencil, Plus, Trash2 } from 'lucide-react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { cn } from '@/lib/utils';
import { covers, type SharedProps } from '@/types';

const url = '/app-splash/email-sections';

export function MarketingTabs({ current }: { current: 'templates' | 'sections' }) {
    const tabs = [
        ['templates', 'Templates', '/app-splash/email-templates'],
        ['sections', 'Saved sections', url],
    ] as const;

    return (
        <nav className="flex gap-1 border-b">
            {tabs.map(([key, label, href]) => (
                <Link
                    key={key}
                    href={href}
                    className={cn(
                        '-mb-px border-b-2 px-3 py-2 text-sm',
                        current === key ? 'border-primary font-medium' : 'border-transparent text-muted-foreground',
                    )}
                >
                    {label}
                </Link>
            ))}
        </nav>
    );
}

export default function Sections({
    sections,
}: {
    sections: {
        id: number;
        name: string;
        section_type: string;
        type_label: string;
        is_default: boolean;
        blocks: number;
        uses: number;
    }[];
}) {
    const access = usePage<SharedProps>().props.auth.gates['marketing.templates'];

    return (
        <WorkspaceLayout title="Saved sections">
            <PageHeader
                title="Saved sections"
                description="Headers, footers and calls to action kept once. They're read when an email goes out, so an edit reaches every email that uses them."
                actions={
                    covers(access, 'create') && (
                        <Button asChild>
                            <Link href={`${url}/create`}>
                                <Plus /> New section
                            </Link>
                        </Button>
                    )
                }
            />
            <MarketingTabs current="sections" />

            {sections.length === 0 ? (
                <p className="rounded-md border border-dashed p-10 text-center text-sm text-muted-foreground">
                    No saved sections yet. A footer is a good first one.
                </p>
            ) : (
                <Card>
                    <CardContent className="divide-y p-0">
                        {sections.map((section) => (
                            <div
                                key={section.id}
                                className="flex flex-wrap items-center justify-between gap-3 px-4 py-3"
                            >
                                <div className="grid gap-0.5">
                                    <p className="flex items-center gap-2 font-medium">
                                        {section.name}
                                        <Badge variant="outline">{section.type_label}</Badge>
                                        {section.is_default && <Badge variant="secondary">Default</Badge>}
                                    </p>
                                    <p className="text-xs text-muted-foreground">
                                        {section.blocks} block{section.blocks === 1 ? '' : 's'} · used by {section.uses}{' '}
                                        template{section.uses === 1 ? '' : 's'} or unsent campaign
                                        {section.uses === 1 ? '' : 's'}
                                    </p>
                                </div>
                                <div className="flex gap-2">
                                    {covers(access, 'modify') && (
                                        <Button size="sm" variant="outline" asChild>
                                            <Link href={`${url}/${section.id}/edit`}>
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
                                            title={`Delete ${section.name}?`}
                                            consequence={
                                                section.uses > 0
                                                    ? `It disappears from the ${section.uses} email(s) that use it, scheduled ones included.`
                                                    : 'Nothing uses it, so no email changes.'
                                            }
                                            href={`${url}/${section.id}`}
                                        />
                                    )}
                                </div>
                            </div>
                        ))}
                    </CardContent>
                </Card>
            )}
        </WorkspaceLayout>
    );
}
