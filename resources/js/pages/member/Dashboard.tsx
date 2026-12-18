import { Link, usePage } from '@inertiajs/react';
import { CheckCircle2, Circle } from 'lucide-react';

import { PageHeader } from '@/components/page-header';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import type { SharedProps } from '@/types';

interface ChecklistItem {
    key: string;
    label: string;
    done: boolean;
}

const links: Record<string, string> = {
    'verify-email': '/email/verify',
    'complete-profile': '/app/profile',
};

export default function Dashboard({ checklist }: { checklist: ChecklistItem[] }) {
    const { auth } = usePage<SharedProps>().props;
    const remaining = checklist.filter((item) => !item.done).length;

    return (
        <WorkspaceLayout title="Dashboard">
            <PageHeader
                title={`Welcome, ${auth.user?.name.split(' ')[0]}`}
                description="Here's where your account stands."
            />

            <Card className="max-w-xl">
                <CardHeader>
                    <CardTitle>Next steps</CardTitle>
                    <CardDescription>
                        {remaining === 0
                            ? 'All done. Your account is set up.'
                            : `${remaining} left to finish setting up.`}
                    </CardDescription>
                </CardHeader>
                <CardContent className="grid gap-3">
                    {checklist.map((item) => (
                        <div key={item.key} className="flex items-center gap-3 text-sm">
                            {item.done ? (
                                <CheckCircle2 className="size-5 text-primary" />
                            ) : (
                                <Circle className="size-5 text-muted-foreground" />
                            )}
                            {item.done ? (
                                <span className="text-muted-foreground line-through">{item.label}</span>
                            ) : (
                                <Link href={links[item.key] ?? '#'} className="hover:underline">
                                    {item.label}
                                </Link>
                            )}
                        </div>
                    ))}
                </CardContent>
            </Card>
        </WorkspaceLayout>
    );
}
