import { Link, router, usePage } from '@inertiajs/react';
import { ArrowLeft, Download, ExternalLink } from 'lucide-react';
import type { ReactNode } from 'react';

import { formatDate } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

import { StatusBadge, type EnquiryStatus } from './Index';

interface Enquiry {
    id: number;
    name: string;
    email: string;
    type: string;
    role: string | null;
    company: string | null;
    cv_url: string | null;
    cv_name: string | null;
    has_cv_file: boolean;
    description: string;
    ip_address: string | null;
    notified_at: string | null;
    status: EnquiryStatus;
    created_at: string;
}

const url = '/app-splash/enquiries';

export default function ShowEnquiry({
    enquiry,
    earlier,
    statuses,
}: {
    enquiry: Enquiry;
    earlier: { id: number; type: string; status: EnquiryStatus; created_at: string }[];
    statuses: { value: EnquiryStatus; label: string }[];
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const canModify = covers(gates['website.enquiries'], 'modify');
    const canDelete = covers(gates['website.enquiries'], 'full');

    const details: [string, ReactNode][] = [
        ['Email', <a href={`mailto:${enquiry.email}`}>{enquiry.email}</a>],
        ['About', enquiry.type],
        ...(enquiry.role ? [['Role', enquiry.role] as [string, ReactNode]] : []),
        ...(enquiry.company ? [['Company', enquiry.company] as [string, ReactNode]] : []),
        ['Received', formatDate(enquiry.created_at)],
        ['Email notice', enquiry.notified_at ? `Sent ${formatDate(enquiry.notified_at)}` : 'Not sent'],
        ...(enquiry.ip_address ? [['From', enquiry.ip_address] as [string, ReactNode]] : []),
    ];

    return (
        <WorkspaceLayout title={`Enquiry from ${enquiry.name}`}>
            <Link href={url} className="flex items-center gap-1 text-sm text-muted-foreground hover:underline">
                <ArrowLeft className="size-4" /> All enquiries
            </Link>

            <PageHeader
                title={enquiry.name}
                description={`${enquiry.type} enquiry`}
                actions={
                    <div className="flex flex-wrap items-center gap-2">
                        {canModify ? (
                            <select
                                aria-label="Status"
                                className="h-9 rounded-md border border-input bg-transparent px-3 text-sm shadow-xs"
                                value={enquiry.status}
                                onChange={(event) =>
                                    router.put(
                                        `${url}/${enquiry.id}`,
                                        { status: event.target.value },
                                        { preserveScroll: true },
                                    )
                                }
                            >
                                {statuses.map((status) => (
                                    <option key={status.value} value={status.value}>
                                        {status.label}
                                    </option>
                                ))}
                            </select>
                        ) : (
                            <StatusBadge status={enquiry.status} />
                        )}
                        <Button asChild variant="outline">
                            <a href={`mailto:${enquiry.email}`}>Reply by email</a>
                        </Button>
                        {canDelete && (
                            <ConfirmDialog
                                trigger={<Button variant="destructive">Delete</Button>}
                                title="Delete this enquiry?"
                                consequence="The message goes for good. If it was this person's last enquiry, their address and any CV on file go with it."
                                confirmLabel="Delete enquiry"
                                href={`${url}/${enquiry.id}`}
                            />
                        )}
                    </div>
                }
            />

            <div className="grid gap-6 lg:grid-cols-3">
                <Card className="lg:col-span-2">
                    <CardHeader>
                        <CardTitle>Message</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <p className="whitespace-pre-line">{enquiry.description}</p>
                    </CardContent>
                </Card>

                <div className="grid content-start gap-6">
                    <Card>
                        <CardContent>
                            <dl className="grid gap-3 text-sm">
                                {details.map(([label, value]) => (
                                    <div key={label} className="grid gap-0.5">
                                        <dt className="text-muted-foreground">{label}</dt>
                                        <dd className="break-words">{value}</dd>
                                    </div>
                                ))}
                            </dl>
                        </CardContent>
                    </Card>

                    {(enquiry.has_cv_file || enquiry.cv_url) && (
                        <Card>
                            <CardHeader>
                                <CardTitle>CV</CardTitle>
                            </CardHeader>
                            <CardContent className="grid gap-2">
                                {enquiry.has_cv_file && (
                                    <Button asChild variant="outline" className="justify-start">
                                        <a href={`${url}/${enquiry.id}/cv`}>
                                            <Download /> {enquiry.cv_name ?? 'Download CV'}
                                        </a>
                                    </Button>
                                )}
                                {enquiry.cv_url && (
                                    <Button asChild variant="outline" className="justify-start">
                                        <a href={enquiry.cv_url} target="_blank" rel="noopener noreferrer nofollow">
                                            <ExternalLink /> Open CV link
                                        </a>
                                    </Button>
                                )}
                            </CardContent>
                        </Card>
                    )}

                    {earlier.length > 0 && (
                        <Card>
                            <CardHeader>
                                <CardTitle>Also from this address</CardTitle>
                            </CardHeader>
                            <CardContent className="grid gap-2 text-sm">
                                {earlier.map((other) => (
                                    <Link
                                        key={other.id}
                                        href={`${url}/${other.id}`}
                                        className="flex items-center justify-between gap-2 hover:underline"
                                    >
                                        <span>
                                            {other.type}{' '}
                                            <span className="text-muted-foreground">
                                                {formatDate(other.created_at)}
                                            </span>
                                        </span>
                                        <StatusBadge status={other.status} />
                                    </Link>
                                ))}
                            </CardContent>
                        </Card>
                    )}
                </div>
            </div>
        </WorkspaceLayout>
    );
}
