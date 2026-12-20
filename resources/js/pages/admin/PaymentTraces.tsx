import { Link, router } from '@inertiajs/react';
import { ArrowLeft, Braces } from 'lucide-react';
import { useState } from 'react';

import { formatDate } from '@/components/activity-list';
import { SelectFilter } from '@/components/data-table';
import { PageHeader } from '@/components/page-header';
import { Pagination } from '@/components/pagination';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import type { Paginated } from '@/types';

interface Trace {
    id: number;
    vendor: string;
    step: string;
    method: string | null;
    endpoint: string | null;
    http_status: number | null;
    duration_ms: number | null;
    succeeded: boolean;
    message: string | null;
    reference: string | null;
    context: unknown;
    created_at: string;
}

interface Filters {
    vendor: string | null;
    step: string | null;
    failed: boolean;
}

interface Option {
    value: string;
    label: string;
}

const url = '/app-splash/payment-traces';

export default function PaymentTraces({
    traces,
    filters,
    enabled,
    retentionDays,
    vendors,
    steps,
}: {
    traces: Paginated<Trace>;
    filters: Filters;
    enabled: boolean;
    retentionDays: number;
    vendors: Option[];
    steps: Option[];
}) {
    const [inspecting, setInspecting] = useState<Trace | null>(null);
    const visit = (next: Partial<Filters>) => {
        const query = Object.fromEntries(Object.entries({ ...filters, ...next }).filter(([, value]) => value));
        router.get(url, query, { preserveState: true, preserveScroll: true });
    };

    return (
        <WorkspaceLayout title="Payment traces">
            <PageHeader
                title="Payment traces"
                description={`Every call made to a payment provider, with keys and card details removed. Kept for ${retentionDays} days.`}
                actions={
                    <Button asChild variant="outline">
                        <Link href="/app-splash/payments">
                            <ArrowLeft /> Payments
                        </Link>
                    </Button>
                }
            />

            {!enabled && (
                <p className="rounded-md border border-dashed px-4 py-3 text-sm text-muted-foreground">
                    Tracing is off, so no new calls are recorded. Set <code>PAYMENTS_TRACING=true</code> in the server's
                    environment while diagnosing a provider, and switch it off again after.
                </p>
            )}

            <div className="flex flex-wrap items-center gap-3">
                <SelectFilter
                    label="Provider"
                    value={filters.vendor}
                    options={vendors.map((vendor) => [vendor.value, vendor.label])}
                    onChange={(vendor) => visit({ vendor })}
                />
                <SelectFilter
                    label="Step"
                    value={filters.step}
                    options={steps.map((step) => [step.value, step.label])}
                    onChange={(step) => visit({ step })}
                />
                <Label className="font-normal">
                    <Checkbox
                        checked={filters.failed}
                        onCheckedChange={(checked) => visit({ failed: checked === true })}
                    />
                    Failures only
                </Label>
            </div>

            <Card>
                <CardContent className="divide-y p-0">
                    {traces.data.length === 0 && (
                        <p className="px-6 py-10 text-center text-sm text-muted-foreground">No traces.</p>
                    )}
                    {traces.data.map((trace) => (
                        <div key={trace.id} className="flex flex-wrap items-center gap-3 px-6 py-3">
                            <div className="min-w-48 flex-1">
                                <p className="font-medium">
                                    {trace.vendor} · {trace.step}
                                </p>
                                <p className="max-w-xl truncate font-mono text-xs text-muted-foreground">
                                    {trace.method} {trace.endpoint}
                                </p>
                                <p className="text-xs text-muted-foreground">
                                    {trace.reference ?? 'No payment'} · {formatDate(trace.created_at)} ·{' '}
                                    {trace.duration_ms ?? 0} ms
                                </p>
                                {trace.message && <p className="text-xs text-muted-foreground">{trace.message}</p>}
                            </div>
                            <Badge variant={trace.succeeded ? 'outline' : 'destructive'}>
                                {trace.http_status ?? 'No answer'}
                            </Badge>
                            {trace.context !== null && (
                                <Button
                                    size="icon"
                                    variant="ghost"
                                    aria-label="Show what was sent and received"
                                    onClick={() => setInspecting(trace)}
                                >
                                    <Braces />
                                </Button>
                            )}
                        </div>
                    ))}
                </CardContent>
            </Card>

            <Pagination page={traces} />

            <Dialog open={inspecting !== null} onOpenChange={(open) => !open && setInspecting(null)}>
                <DialogContent className="sm:max-w-3xl">
                    <DialogHeader>
                        <DialogTitle>
                            {inspecting?.vendor} · {inspecting?.step}
                        </DialogTitle>
                        <DialogDescription>What was sent and what came back, with secrets removed.</DialogDescription>
                    </DialogHeader>
                    <pre className="max-h-[60vh] overflow-auto rounded-md bg-muted p-4 text-xs">
                        {JSON.stringify(inspecting?.context, null, 2)}
                    </pre>
                </DialogContent>
            </Dialog>
        </WorkspaceLayout>
    );
}
