import { router, useForm, usePage } from '@inertiajs/react';
import { Check, RotateCw, Sparkles, XCircle } from 'lucide-react';
import { useState } from 'react';

import { formatDate } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { useMoney } from '@/lib/money';
import { cn } from '@/lib/utils';

type Interval = 'daily' | 'weekly' | 'monthly' | 'quarterly' | 'biannually' | 'annually';
type Status = 'pending' | 'active' | 'past_due' | 'cancelled' | 'expired' | 'trialing';

interface Price {
    id: number;
    interval: Interval;
    per_label: string;
    amount: number;
    currency: string;
    savings: number;
}

interface Plan {
    id: number;
    name: string;
    description: string | null;
    is_free: boolean;
    is_recommended: boolean;
    trial_days: number;
    has_trial: boolean;
    included_plan: string | null;
    feature_lines: string[];
    base_interval: string | null;
    prices: Price[];
}

interface Current {
    id: number;
    plan: string | null;
    status: Status;
    status_label: string;
    vendor: string | null;
    amount: number;
    currency: string;
    per_label: string | null;
    is_trial: boolean;
    current_period_ends_at: string | null;
    can_cancel: boolean;
    can_resume: boolean;
}

export default function Subscriptions({
    plans,
    intervals,
    current,
    current_plan_id,
    can_trial,
    can_subscribe,
    can_act,
    vendors,
}: {
    plans: Plan[];
    intervals: { value: Interval; label: string }[];
    current: Current | null;
    current_plan_id: number | null;
    can_trial: boolean;
    can_subscribe: boolean;
    can_act: boolean;
    vendors: { key: string; label: string }[];
}) {
    const money = useMoney();
    const { errors } = usePage<{ errors: Record<string, string> }>().props;
    const problem = errors.plan_id ?? errors.subscription;
    const [interval, setInterval] = useState<Interval | undefined>(
        intervals.find((option) => option.value === 'monthly')?.value ?? intervals[0]?.value,
    );
    const [choosing, setChoosing] = useState<{ plan: Plan; price: Price } | null>(null);

    return (
        <WorkspaceLayout title="Subscription">
            <PageHeader
                title="Subscription"
                description="Billed automatically by the payment provider you choose. Cancel any time."
            />

            {problem && (
                <p role="alert" className="rounded-lg border border-destructive/40 px-4 py-3 text-sm text-destructive">
                    {problem}
                </p>
            )}

            {current && (
                <Card>
                    <CardHeader className="flex flex-row items-start justify-between gap-4">
                        <div>
                            <CardTitle>Your subscription</CardTitle>
                            <CardDescription>
                                {current.plan} ·{' '}
                                {current.is_trial || !current.per_label
                                    ? 'Free trial'
                                    : `${money(current.amount)} / ${current.per_label}`}
                                {current.vendor && ` · via ${current.vendor}`}
                            </CardDescription>
                        </div>
                        <Badge variant={current.status === 'past_due' ? 'destructive' : 'secondary'}>
                            {current.status_label}
                        </Badge>
                    </CardHeader>
                    <CardContent className="grid gap-4 text-sm">
                        <p>{describe(current)}</p>
                        {can_act && current.can_cancel && (
                            <div>
                                <ConfirmDialog
                                    trigger={
                                        <Button variant="outline">
                                            <XCircle /> Cancel subscription
                                        </Button>
                                    }
                                    title="Cancel your subscription?"
                                    consequence={`It won't renew. You keep access until ${
                                        current.current_period_ends_at
                                            ? formatDate(current.current_period_ends_at)
                                            : 'the end of the current period'
                                    }.`}
                                    confirmLabel="Cancel subscription"
                                    href="/app/subscription/cancellation"
                                    method="post"
                                />
                            </div>
                        )}
                        {can_act && current.can_resume && (
                            <div>
                                <Button
                                    onClick={() =>
                                        router.delete('/app/subscription/cancellation', { preserveScroll: true })
                                    }
                                >
                                    <RotateCw /> Turn renewal back on
                                </Button>
                            </div>
                        )}
                    </CardContent>
                </Card>
            )}

            <div className="flex flex-wrap items-end justify-between gap-4">
                <h2 className="text-lg font-semibold">Plans</h2>
                {intervals.length > 1 && (
                    <div className="inline-flex rounded-lg border p-1" role="radiogroup" aria-label="Billing interval">
                        {intervals.map((option) => (
                            <button
                                key={option.value}
                                type="button"
                                role="radio"
                                aria-checked={interval === option.value}
                                onClick={() => setInterval(option.value)}
                                className={cn(
                                    'rounded-md px-3 py-1 text-sm transition-colors',
                                    interval === option.value
                                        ? 'bg-primary text-primary-foreground'
                                        : 'text-muted-foreground hover:text-foreground',
                                )}
                            >
                                {option.label}
                            </button>
                        ))}
                    </div>
                )}
            </div>

            {plans.length === 0 ? (
                <Card>
                    <CardContent className="flex flex-col items-center gap-2 py-12 text-center">
                        <Sparkles className="size-6 text-muted-foreground" />
                        <p className="font-medium">No plans yet</p>
                        <p className="text-sm text-muted-foreground">
                            Subscription plans show up here once they are available.
                        </p>
                    </CardContent>
                </Card>
            ) : (
                <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
                    {plans.map((plan) => {
                        const price = plan.is_free
                            ? null
                            : (plan.prices.find((candidate) => candidate.interval === interval) ?? plan.prices[0]);
                        const isCurrent = current_plan_id === plan.id;

                        return (
                            <Card
                                key={plan.id}
                                className={cn(
                                    'flex flex-col',
                                    plan.is_recommended && 'border-primary ring-1 ring-primary',
                                )}
                            >
                                <CardHeader>
                                    <div className="flex items-start justify-between gap-2">
                                        <CardTitle>{plan.name}</CardTitle>
                                        {plan.is_recommended && <Badge>Recommended</Badge>}
                                    </div>
                                    <p className="text-2xl font-semibold">
                                        {price ? `${money(price.amount)} / ${price.per_label}` : 'Free'}
                                    </p>
                                    {price && price.savings > 0 && (
                                        <Badge variant="secondary" className="w-fit">
                                            Save {price.savings}% against {plan.base_interval}
                                        </Badge>
                                    )}
                                </CardHeader>
                                <CardContent className="flex flex-1 flex-col gap-4">
                                    {plan.description && (
                                        <p className="text-sm text-muted-foreground">{plan.description}</p>
                                    )}
                                    {(plan.included_plan || plan.feature_lines.length > 0) && (
                                        <ul className="grid gap-1.5 text-sm">
                                            {plan.included_plan && (
                                                <li className="font-medium">
                                                    Everything in {plan.included_plan}, plus:
                                                </li>
                                            )}
                                            {plan.feature_lines.map((line) => (
                                                <li key={line} className="flex gap-2">
                                                    <Check className="size-4 shrink-0 text-primary" />
                                                    {line}
                                                </li>
                                            ))}
                                        </ul>
                                    )}
                                    <div className="mt-auto grid gap-2">
                                        {isCurrent && !current?.is_trial ? (
                                            <Button disabled>Current plan</Button>
                                        ) : (
                                            can_act &&
                                            price && (
                                                <>
                                                    {can_subscribe && vendors.length > 0 && (
                                                        <Button
                                                            variant={
                                                                plan.is_recommended || isCurrent ? 'default' : 'outline'
                                                            }
                                                            onClick={() => setChoosing({ plan, price })}
                                                        >
                                                            {isCurrent ? 'Subscribe to keep it' : 'Subscribe'}
                                                        </Button>
                                                    )}
                                                    {plan.has_trial && can_trial && (
                                                        <Button
                                                            variant="ghost"
                                                            onClick={() =>
                                                                router.post(
                                                                    '/app/subscription-trials',
                                                                    { plan_id: plan.id },
                                                                    { preserveScroll: true },
                                                                )
                                                            }
                                                        >
                                                            Try it free for {plan.trial_days} days
                                                        </Button>
                                                    )}
                                                </>
                                            )
                                        )}
                                    </div>
                                </CardContent>
                            </Card>
                        );
                    })}
                </div>
            )}

            {choosing && (
                <CheckoutDialog
                    plan={choosing.plan}
                    price={choosing.price}
                    vendors={vendors}
                    onClose={() => setChoosing(null)}
                />
            )}
        </WorkspaceLayout>
    );
}

function describe(current: Current) {
    const ends = current.current_period_ends_at ? formatDate(current.current_period_ends_at) : 'the end of the period';

    switch (current.status) {
        case 'trialing':
            return `Your free trial ends on ${ends}. Subscribe before then to keep it; paying starts your first period straight away.`;
        case 'pending':
            return `Waiting for ${current.vendor ?? 'the provider'} to confirm your first payment.`;
        case 'cancelled':
            return `It won't renew. You have access until ${ends}.`;
        case 'past_due':
            return `Your last payment didn't go through. ${current.vendor ?? 'The provider'} will try again.`;
        default:
            return `Renews on ${ends}.`;
    }
}

function CheckoutDialog({
    plan,
    price,
    vendors,
    onClose,
}: {
    plan: Plan;
    price: Price;
    vendors: { key: string; label: string }[];
    onClose: () => void;
}) {
    const money = useMoney();
    const form = useForm({ price_id: price.id, vendor: vendors[0]?.key ?? '' });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.post('/app/subscription-checkouts', { preserveScroll: true });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>Choose how to pay</DialogTitle>
                        <DialogDescription>
                            {plan.name} at {money(price.amount)} / {price.per_label}. You'll be taken to the provider to
                            pay the first period. After that it renews automatically until you cancel.
                        </DialogDescription>
                    </DialogHeader>
                    <div className="grid gap-2" role="radiogroup" aria-label="Pay with">
                        {vendors.map((vendor) => (
                            <label
                                key={vendor.key}
                                className={cn(
                                    'flex cursor-pointer items-center gap-3 rounded-lg border p-3 text-sm',
                                    form.data.vendor === vendor.key && 'border-primary ring-1 ring-primary',
                                )}
                            >
                                <input
                                    type="radio"
                                    name="vendor"
                                    value={vendor.key}
                                    checked={form.data.vendor === vendor.key}
                                    onChange={() => form.setData('vendor', vendor.key)}
                                />
                                {vendor.label}
                            </label>
                        ))}
                    </div>
                    {(form.errors.price_id || form.errors.vendor) && (
                        <p className="text-sm text-destructive">{form.errors.price_id ?? form.errors.vendor}</p>
                    )}
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing || !form.data.vendor}>
                            Continue to payment
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
