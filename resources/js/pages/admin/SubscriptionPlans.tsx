import { useForm, usePage } from '@inertiajs/react';
import { Check, Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { Field, InputError } from '@/components/field';
import { selectClass } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { useMoney } from '@/lib/money';
import { covers, type SharedProps } from '@/types';

type Interval = 'daily' | 'weekly' | 'monthly' | 'quarterly' | 'biannually' | 'annually';
type Feature = 'priority-support' | 'api-access' | 'team-members' | 'projects';

interface Plan {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    is_free: boolean;
    is_recommended: boolean;
    trial_days: number;
    includes_plan_id: number | null;
    included_plan: string | null;
    is_active: boolean;
    /** Minor units by interval, active prices only. */
    prices: Partial<Record<Interval, number>>;
    features: { feature: Feature; limit: number | null }[];
    feature_lines: string[];
    subscribers: number;
    includable: number[];
}

interface FeatureOption {
    value: Feature;
    label: string;
    is_limit: boolean;
}

const url = '/app-splash/subscription-plans';

export default function SubscriptionPlans({
    plans,
    intervals,
    features,
}: {
    plans: Plan[];
    intervals: { value: Interval; label: string }[];
    features: FeatureOption[];
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const { errors } = usePage<{ errors: Record<string, string> }>().props;
    const access = gates['finance.subscriptions'];
    const money = useMoney();
    const [editing, setEditing] = useState<Plan | 'new' | null>(null);

    return (
        <WorkspaceLayout title="Subscription plans">
            <PageHeader
                title="Subscription plans"
                description="What members can subscribe to. A plan may include another and grant everything in it. Prices are set in the default currency; a vendor copy of each is made on the first checkout."
                actions={
                    covers(access, 'create') && (
                        <Button onClick={() => setEditing('new')}>
                            <Plus /> New plan
                        </Button>
                    )
                }
            />

            <InputError message={errors.plan} />

            {plans.length === 0 && (
                <Card>
                    <CardContent className="py-10 text-center text-sm text-muted-foreground">
                        No plans yet. Members without a subscription see an empty plans page.
                    </CardContent>
                </Card>
            )}

            <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                {plans.map((plan) => (
                    <Card key={plan.id} className="flex flex-col">
                        <CardHeader className="flex flex-row items-start justify-between gap-2">
                            <CardTitle className="flex flex-wrap items-center gap-2">
                                {plan.name}
                                {plan.is_free && <Badge variant="secondary">Free</Badge>}
                                {plan.is_recommended && <Badge>Recommended</Badge>}
                                {!plan.is_active && <Badge variant="outline">Off</Badge>}
                            </CardTitle>
                        </CardHeader>
                        <CardContent className="flex flex-1 flex-col gap-3 text-sm">
                            {!plan.is_free && (
                                <ul className="grid gap-0.5">
                                    {intervals
                                        .filter((interval) => plan.prices[interval.value] !== undefined)
                                        .map((interval) => (
                                            <li key={interval.value} className="flex justify-between gap-2">
                                                <span className="text-muted-foreground">{interval.label}</span>
                                                <span>{money(plan.prices[interval.value] ?? 0)}</span>
                                            </li>
                                        ))}
                                </ul>
                            )}
                            {plan.trial_days > 0 && <p>{plan.trial_days}-day free trial</p>}
                            {plan.included_plan && (
                                <p className="font-medium">Everything in {plan.included_plan}, plus:</p>
                            )}
                            <ul className="grid gap-1">
                                {plan.feature_lines.map((line) => (
                                    <li key={line} className="flex gap-2">
                                        <Check className="size-4 shrink-0 text-primary" />
                                        {line}
                                    </li>
                                ))}
                            </ul>
                            <p className="mt-auto text-muted-foreground">
                                {plan.subscribers} current subscriber{plan.subscribers === 1 ? '' : 's'}
                            </p>
                            <div className="flex gap-2">
                                {covers(access, 'modify') && (
                                    <Button size="sm" variant="outline" onClick={() => setEditing(plan)}>
                                        <Pencil /> Edit
                                    </Button>
                                )}
                                {covers(access, 'full') && (
                                    <ConfirmDialog
                                        trigger={
                                            <Button size="sm" variant="ghost">
                                                <Trash2 /> Delete
                                            </Button>
                                        }
                                        title={`Delete ${plan.name}?`}
                                        consequence="A plan anybody has subscribed to stays on file; switch it off instead. This can't be undone."
                                        href={`${url}/${plan.id}`}
                                    />
                                )}
                            </div>
                        </CardContent>
                    </Card>
                ))}
            </div>

            {editing && (
                <PlanDialog
                    plan={editing === 'new' ? null : editing}
                    plans={plans}
                    intervals={intervals}
                    features={features}
                    onClose={() => setEditing(null)}
                />
            )}
        </WorkspaceLayout>
    );
}

function PlanDialog({
    plan,
    plans,
    intervals,
    features,
    onClose,
}: {
    plan: Plan | null;
    plans: Plan[];
    intervals: { value: Interval; label: string }[];
    features: FeatureOption[];
    onClose: () => void;
}) {
    const includable = plan ? plans.filter((candidate) => plan.includable.includes(candidate.id)) : plans;
    const form = useForm({
        name: plan?.name ?? '',
        description: plan?.description ?? '',
        is_free: plan?.is_free ?? false,
        is_recommended: plan?.is_recommended ?? false,
        trial_days: plan?.trial_days ? String(plan.trial_days) : '',
        includes_plan_id: plan?.includes_plan_id ? String(plan.includes_plan_id) : '',
        is_active: plan?.is_active ?? true,
        prices: Object.fromEntries(
            intervals.map((interval) => {
                const amount = plan?.prices[interval.value];
                return [interval.value, amount !== undefined ? (amount / 100).toFixed(2) : ''];
            }),
        ) as Record<Interval, string>,
        features: Object.fromEntries(
            (plan?.features ?? []).map((row) => [row.feature, row.limit === null ? '' : String(row.limit)]),
        ) as Partial<Record<Feature, string>>,
    });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            trial_days: data.trial_days === '' ? null : Number(data.trial_days),
            includes_plan_id: data.includes_plan_id === '' ? null : Number(data.includes_plan_id),
            features: Object.entries(data.features).map(([feature, limit]) => ({
                feature,
                limit: limit === '' || limit === undefined ? null : Number(limit),
            })),
        }));
        const options = { preserveScroll: true, onSuccess: onClose };
        if (plan) {
            form.put(`${url}/${plan.id}`, options);
        } else {
            form.post(url, options);
        }
    }

    function toggleFeature(feature: Feature, on: boolean) {
        const next = { ...form.data.features };
        if (on) {
            next[feature] = '';
        } else {
            delete next[feature];
        }
        form.setData('features', next);
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{plan ? `Edit ${plan.name}` : 'New plan'}</DialogTitle>
                        <DialogDescription>
                            Changing a price makes a fresh copy on each vendor at the next checkout. Members already
                            subscribed keep the price they signed up at.
                        </DialogDescription>
                    </DialogHeader>

                    <Field label="Name" htmlFor="name" error={form.errors.name}>
                        <Input
                            id="name"
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                        />
                    </Field>
                    <Field label="Description" htmlFor="description" error={form.errors.description}>
                        <Textarea
                            id="description"
                            value={form.data.description}
                            onChange={(event) => form.setData('description', event.target.value)}
                        />
                    </Field>

                    <div className="grid gap-3 sm:grid-cols-3">
                        {(
                            [
                                ['is_free', 'Free plan'],
                                ['is_recommended', 'Recommended'],
                                ['is_active', 'Offered'],
                            ] as const
                        ).map(([key, label]) => (
                            <Label key={key} htmlFor={key} className="font-normal">
                                <Checkbox
                                    id={key}
                                    checked={form.data[key]}
                                    onCheckedChange={(checked) => form.setData(key, checked === true)}
                                />
                                {label}
                            </Label>
                        ))}
                    </div>

                    {!form.data.is_free && (
                        <>
                            <div className="grid gap-3 sm:grid-cols-3">
                                {intervals.map((interval) => (
                                    <Field
                                        key={interval.value}
                                        label={interval.label}
                                        htmlFor={`price-${interval.value}`}
                                    >
                                        <Input
                                            id={`price-${interval.value}`}
                                            inputMode="decimal"
                                            placeholder="Not sold"
                                            value={form.data.prices[interval.value]}
                                            onChange={(event) =>
                                                form.setData('prices', {
                                                    ...form.data.prices,
                                                    [interval.value]: event.target.value,
                                                })
                                            }
                                        />
                                    </Field>
                                ))}
                            </div>
                            <InputError message={form.errors.prices} />
                            <Field
                                label="Free trial (days)"
                                htmlFor="trial_days"
                                error={form.errors.trial_days}
                                hint="Card-less, once per account. Blank for none."
                            >
                                <Input
                                    id="trial_days"
                                    inputMode="numeric"
                                    value={form.data.trial_days}
                                    onChange={(event) => form.setData('trial_days', event.target.value)}
                                />
                            </Field>
                        </>
                    )}

                    <Field label="Includes" htmlFor="includes_plan_id" error={form.errors.includes_plan_id}>
                        <select
                            id="includes_plan_id"
                            className={selectClass}
                            value={form.data.includes_plan_id}
                            onChange={(event) => form.setData('includes_plan_id', event.target.value)}
                        >
                            <option value="">Nothing else</option>
                            {includable.map((candidate) => (
                                <option key={candidate.id} value={candidate.id}>
                                    Everything in {candidate.name}
                                </option>
                            ))}
                        </select>
                    </Field>

                    <div className="grid gap-3">
                        <p className="text-sm font-medium">Features</p>
                        {features.map((feature) => {
                            const on = form.data.features[feature.value] !== undefined;
                            return (
                                <div key={feature.value} className="flex flex-wrap items-center gap-3">
                                    <Label htmlFor={`feature-${feature.value}`} className="min-w-44 font-normal">
                                        <Checkbox
                                            id={`feature-${feature.value}`}
                                            checked={on}
                                            onCheckedChange={(checked) =>
                                                toggleFeature(feature.value, checked === true)
                                            }
                                        />
                                        {feature.label}
                                    </Label>
                                    {feature.is_limit && on && (
                                        <Input
                                            className="w-40"
                                            inputMode="numeric"
                                            placeholder="Unlimited"
                                            aria-label={`${feature.label} limit`}
                                            value={form.data.features[feature.value] ?? ''}
                                            onChange={(event) =>
                                                form.setData('features', {
                                                    ...form.data.features,
                                                    [feature.value]: event.target.value,
                                                })
                                            }
                                        />
                                    )}
                                </div>
                            );
                        })}
                        <InputError message={form.errors.features} />
                    </div>

                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            {plan ? 'Save plan' : 'Create plan'}
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
