import { Download, ShieldCheck } from 'lucide-react';

import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';

interface Section {
    label: string;
    count: number;
}

export default function DataExport({ contents }: { contents: Section[] }) {
    return (
        <WorkspaceLayout title="Download my data">
            <PageHeader
                title="Download my data"
                description="A copy of everything this site holds about your account, as a single file."
            />

            <Card className="max-w-3xl">
                <CardHeader>
                    <CardTitle>What you get</CardTitle>
                    <CardDescription>
                        One JSON file. It opens in any text editor, and every date in it is in a standard format so
                        another service can read it too.
                    </CardDescription>
                </CardHeader>
                <CardContent className="grid gap-5">
                    <ul className="grid gap-2 sm:grid-cols-2">
                        {contents.map((section) => (
                            <li
                                key={section.label}
                                className="flex items-center justify-between gap-3 rounded-md border px-3 py-2.5 text-sm"
                            >
                                <span className="truncate">{section.label}</span>
                                <span className="rounded bg-muted px-1.5 py-0.5 text-xs text-muted-foreground tabular-nums">
                                    {section.count}
                                </span>
                            </li>
                        ))}
                    </ul>

                    <p className="flex gap-2 rounded-md border bg-muted/40 px-3 py-2.5 text-sm text-muted-foreground">
                        <ShieldCheck className="mt-0.5 size-4 shrink-0" />
                        Your password, your two-factor secret and recovery codes, and your passkey credentials are left
                        out on purpose. Putting them in a file that leaves this site would only raise what one lost copy
                        costs you.
                    </p>

                    <div className="flex flex-col gap-3 border-t pt-5 sm:flex-row sm:items-center sm:justify-between">
                        <p className="text-sm text-muted-foreground">
                            Anyone who gets hold of the file can read all of it. Keep it where you'd keep a bank
                            statement.
                        </p>
                        <Button asChild className="shrink-0">
                            <a href="/app/data-export/file" download>
                                <Download /> Download my data
                            </a>
                        </Button>
                    </div>
                </CardContent>
            </Card>
        </WorkspaceLayout>
    );
}
