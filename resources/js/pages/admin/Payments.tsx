import { Link, router, useForm, usePage } from '@inertiajs/react';
import { Activity, Check, RotateCw, X } from 'lucide-react';
import { useState } from 'react';

import { formatDate } from '@/components/activity-list';
import { SearchFilter, SelectFilter } from '@/components/data-table';
import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Pagination } from '@/components/pagination';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type Paginated, type SharedProps } from '@/types';

type WebhookStatus = 'pending' | 'processed' | 'ignored' | 'failed';

interface Vendor {
    key: string;
    label: string;
    configured: boolean;
    available: boolean;
    default: boolean;
    webhookUrl: string;
    fee: { percent: string; flat: string; cap: string };
}

interface Webhook {
    id: number;
    vendor: string;
    event_name: string | null;
    reference: string | null;
    status: WebhookStatus;
    status_label: string;
    retryable: boolean;
    attempts: number;
    last_error: string | null;
    created_at: string;
}

interface Filters {
    status: WebhookStatus | null;
    search: string | null;
}

const url = '/app-splash/payments';

export default function Payments({
    vendors,
    webhooks,
    filters,
    statuses,
}: {
    vendors: Vendor[];
    webhooks: Paginated<Webhook>;
    filters: Filters;
    statuses: { value: WebhookStatus; label: string }[];
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['finance.payments'];
    const [editing, setEditing] = useState<Vendor | null>(null);
    const visit = (next: Partial<Filters>) => {
        const query = Object.fromEntries(Object.entries({ ...filters, ...next }).filter(([, value]) => value));
        router.get(url, query, { preserveState: true, preserveScroll: true });
    };

    return (
        <WorkspaceLayout title="Payments">
            <PageHeader
                title="Payments"
                description="Which providers are set up, what each charges on top of a purchase, and every webhook they have sent. Keys live in the server's environment and are never shown here."
                actions={
                    <Button asChild variant="outline">
                        <Link href="/app-splash/payment-traces">
                            <Activity /> Traces
                        </Link>
                    </Button>
                }
            />

            <div className="grid gap-4 md:grid-cols-2">
                {vendors.map((vendor) => (
                    <Card key={vendor.key}>
                        <CardHeader className="flex flex-row items-center justify-between gap-3">
                            <CardTitle className="flex items-center gap-2">
                                {vendor.label}
                                {vendor.default && <Badge variant="secondary">Default</Badge>}
                            </CardTitle>
                            {vendor.available ? (
                                <Badge>
                                    <Check /> Offered
                                </Badge>
                            ) : (
                                <Badge variant="outline">
                                    <X /> {vendor.configured ? 'Switched off' : 'No keys'}
                                </Badge>
                            )}
                        </CardHeader>
                        <CardContent className="grid gap-3 text-sm">
                            <div>
                                <p className="text-muted-foreground">Webhook URL</p>
                                <p className="font-mono text-xs break-all">{vendor.webhookUrl}</p>
                            </div>
                            <div className="flex items-end justify-between gap-3">
                                <div>
                                    <p className="text-muted-foreground">Processing fee on purchases</p>
                                    <p>{describeFee(vendor.fee)}</p>
                                </div>
                                {covers(access, 'modify') && (
                                    <Button size="sm" variant="outline" onClick={() => setEditing(vendor)}>
                                        Edit fee
                                    </Button>
                                )}
                            </div>
                        </CardContent>
                    </Card>
                ))}
            </div>

            <div className="flex flex-wrap items-center gap-3">
                <h2 className="mr-auto text-lg font-semibold">Webhooks</h2>
                <SearchFilter
                    value={filters.search}
                    placeholder="Reference or event"
                    onSearch={(search) => visit({ search })}
                />
                <SelectFilter
                    label="Status"
                    value={filters.status}
                    options={statuses.map((status) => [status.value, status.label])}
                    onChange={(status) => visit({ status: status as WebhookStatus | null })}
                />
            </div>

            <Card>
                <CardContent className="divide-y p-0">
                    {webhooks.data.length === 0 && (
                        <p className="px-6 py-10 text-center text-sm text-muted-foreground">No webhooks yet.</p>
                    )}
                    {webhooks.data.map((webhook) => (
                        <div key={webhook.id} className="flex flex-wrap items-center gap-3 px-6 py-3">
                            <div className="min-w-48 flex-1">
                                <p className="font-medium">
                                    {webhook.vendor} · {webhook.event_name ?? 'Unnamed event'}
                                </p>
                                <p className="text-xs text-muted-foreground">
                                    {webhook.reference ?? 'No reference'} · {formatDate(webhook.created_at)} ·{' '}
                                    {webhook.attempts} attempt{webhook.attempts === 1 ? '' : 's'}
                                </p>
                                {webhook.last_error && (
                                    <p className="text-xs text-muted-foreground">{webhook.last_error}</p>
                                )}
                            </div>
                            <Badge variant={webhook.status === 'failed' ? 'destructive' : 'outline'}>
                                {webhook.status_label}
                            </Badge>
                            {webhook.retryable && covers(access, 'modify') && (
                                <Button
                                    size="sm"
                                    variant="outline"
                                    onClick={() =>
                                        router.post(
                                            `/app-splash/payment-webhooks/${webhook.id}/retries`,
                                            {},
                                            { preserveScroll: true },
                                        )
                                    }
                                >
                                    <RotateCw /> Retry
                                </Button>
                            )}
                        </div>
                    ))}
                </CardContent>
            </Card>

            <Pagination page={webhooks} />

            {editing && <FeeDialog vendor={editing} onClose={() => setEditing(null)} />}
        </WorkspaceLayout>
    );
}

function describeFee(fee: Vendor['fee']) {
    const parts = [Number(fee.percent) > 0 ? `${fee.percent}%` : null, Number(fee.flat) > 0 ? fee.flat : null].filter(
        Boolean,
    );

    if (parts.length === 0) {
        return 'None';
    }

    return parts.join(' + ') + (Number(fee.cap) > 0 ? `, up to ${fee.cap}` : '');
}

function FeeDialog({ vendor, onClose }: { vendor: Vendor; onClose: () => void }) {
    const form = useForm({ percent: vendor.fee.percent, flat: vendor.fee.flat, cap: vendor.fee.cap });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.put(`/app-splash/payment-fees/${vendor.key}`, { preserveScroll: true, onSuccess: onClose });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{vendor.label} processing fee</DialogTitle>
                        <DialogDescription>
                            Added on top of a purchase and kept as its own line on the receipt. Never added to a wallet
                            top-up. Amounts are in the default currency.
                        </DialogDescription>
                    </DialogHeader>
                    <div className="grid gap-4 sm:grid-cols-3">
                        <Field label="Percent" htmlFor="percent" error={form.errors.percent}>
                            <Input
                                id="percent"
                                inputMode="decimal"
                                value={form.data.percent}
                                onChange={(event) => form.setData('percent', event.target.value)}
                            />
                        </Field>
                        <Field label="Plus a flat" htmlFor="flat" error={form.errors.flat}>
                            <Input
                                id="flat"
                                inputMode="decimal"
                                value={form.data.flat}
                                onChange={(event) => form.setData('flat', event.target.value)}
                            />
                        </Field>
                        <Field label="Capped at (0 = none)" htmlFor="cap" error={form.errors.cap}>
                            <Input
                                id="cap"
                                inputMode="decimal"
                                value={form.data.cap}
                                onChange={(event) => form.setData('cap', event.target.value)}
                            />
                        </Field>
                    </div>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Save fee
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
