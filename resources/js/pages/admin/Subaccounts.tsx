import { useForm, usePage } from '@inertiajs/react';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import { useEffect, useState, type FormEvent } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

interface Subaccount {
    id: number;
    vendor: string;
    vendor_label: string;
    business_name: string;
    description: string | null;
    subaccount_code: string;
    bank_code: string;
    bank_name: string | null;
    account_number: string;
    account_name: string | null;
    contact_email: string | null;
    contact_phone: string | null;
    currency: string;
    platform_percentage: string;
    is_active: boolean;
    payments: number;
}

interface Vendor {
    value: string;
    label: string;
    configured: boolean;
    needs_email: boolean;
    needs_phone: boolean;
}

interface Bank {
    code: string;
    name: string;
}

const url = '/app-splash/subaccounts';

const selectClass =
    'flex h-9 w-full rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:opacity-50';

export default function Subaccounts({ subaccounts, vendors }: { subaccounts: Subaccount[]; vendors: Vendor[] }) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['finance.subaccounts'];
    const [editing, setEditing] = useState<Subaccount | 'new' | null>(null);
    const vendorNames = vendors.map((vendor) => vendor.label).join(', ');

    return (
        <WorkspaceLayout title="Subaccounts">
            <PageHeader
                title="Subaccounts"
                description={`Payees a checkout can be split with. The provider (${vendorNames}) holds each one and settles the payee's share straight to its bank account; the site keeps its share.`}
                actions={
                    covers(access, 'create') &&
                    vendors.some((vendor) => vendor.configured) && (
                        <Button onClick={() => setEditing('new')}>
                            <Plus /> Add subaccount
                        </Button>
                    )
                }
            />

            <Card>
                <CardContent>
                    {subaccounts.length === 0 ? (
                        <p className="text-sm text-muted-foreground">
                            {vendors.some((vendor) => vendor.configured)
                                ? 'No subaccounts yet.'
                                : `No subaccounts yet. Add the keys for ${vendorNames} to .env to create one.`}
                        </p>
                    ) : (
                        <ul className="divide-y rounded-md border">
                            {subaccounts.map((subaccount) => (
                                <li key={subaccount.id} className="flex flex-wrap items-center gap-3 px-4 py-3">
                                    <div className="grid flex-1 gap-0.5">
                                        <span className="flex flex-wrap items-center gap-2 font-medium">
                                            {subaccount.business_name}
                                            <Badge variant="secondary">{subaccount.vendor_label}</Badge>
                                            {!subaccount.is_active && <Badge variant="outline">Off</Badge>}
                                        </span>
                                        <span className="text-sm text-muted-foreground">
                                            {subaccount.bank_name ?? subaccount.bank_code} · {subaccount.account_number}
                                            {subaccount.account_name && ` · ${subaccount.account_name}`}
                                        </span>
                                        <span className="text-sm text-muted-foreground">
                                            Site keeps {subaccount.platform_percentage}% · {subaccount.currency} ·{' '}
                                            <code className="text-xs">{subaccount.subaccount_code}</code> ·{' '}
                                            {subaccount.payments === 1
                                                ? '1 payment'
                                                : `${subaccount.payments} payments`}
                                        </span>
                                    </div>
                                    {covers(access, 'modify') && (
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            aria-label="Edit"
                                            onClick={() => setEditing(subaccount)}
                                        >
                                            <Pencil />
                                        </Button>
                                    )}
                                    {covers(access, 'full') && subaccount.payments === 0 && (
                                        <ConfirmDialog
                                            trigger={
                                                <Button size="icon" variant="ghost" aria-label="Delete">
                                                    <Trash2 />
                                                </Button>
                                            }
                                            title="Delete this subaccount?"
                                            consequence={`“${subaccount.business_name}” comes off this site. ${subaccount.vendor_label} keeps its own copy, which you can remove from its dashboard.`}
                                            href={`${url}/${subaccount.id}`}
                                        />
                                    )}
                                </li>
                            ))}
                        </ul>
                    )}
                </CardContent>
            </Card>

            {editing && (
                <SubaccountDialog
                    subaccount={editing === 'new' ? null : editing}
                    vendors={vendors}
                    onClose={() => setEditing(null)}
                />
            )}
        </WorkspaceLayout>
    );
}

function useBanks(vendor: string) {
    const [banks, setBanks] = useState<Bank[]>([]);
    const [error, setError] = useState<string | null>(null);
    const [loading, setLoading] = useState(false);

    useEffect(() => {
        if (!vendor) {
            return;
        }

        const controller = new AbortController();
        setLoading(true);
        fetch(`${url}/banks?vendor=${vendor}`, { headers: { Accept: 'application/json' }, signal: controller.signal })
            .then((response) =>
                response.ok ? response.json() : { banks: [], error: 'The bank list could not be loaded.' },
            )
            .then((body: { banks: Bank[]; error: string | null }) => {
                setBanks(body.banks);
                setError(body.error);
            })
            .catch(() => {})
            .finally(() => setLoading(false));

        return () => controller.abort();
    }, [vendor]);

    return { banks, error, loading };
}

function SubaccountDialog({
    subaccount,
    vendors,
    onClose,
}: {
    subaccount: Subaccount | null;
    vendors: Vendor[];
    onClose: () => void;
}) {
    const form = useForm({
        vendor: subaccount?.vendor ?? vendors.find((vendor) => vendor.configured)?.value ?? '',
        business_name: subaccount?.business_name ?? '',
        description: subaccount?.description ?? '',
        bank_code: subaccount?.bank_code ?? '',
        account_number: subaccount?.account_number ?? '',
        contact_email: subaccount?.contact_email ?? '',
        contact_phone: subaccount?.contact_phone ?? '',
        platform_percentage: subaccount?.platform_percentage ?? '0',
        is_active: subaccount?.is_active ?? true,
    });
    const { banks, error, loading } = useBanks(form.data.vendor);
    const vendor = vendors.find((option) => option.value === form.data.vendor);

    function submit(event: FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: onClose };

        if (subaccount) {
            form.put(`${url}/${subaccount.id}`, options);
        } else {
            form.post(url, options);
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent className="sm:max-w-2xl">
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{subaccount ? 'Edit subaccount' : 'Add a subaccount'}</DialogTitle>
                    </DialogHeader>
                    <div className="grid gap-5 sm:grid-cols-2">
                        <Field
                            label="Provider"
                            htmlFor="vendor"
                            error={form.errors.vendor}
                            hint={subaccount ? 'A subaccount stays on the provider it was made on.' : undefined}
                        >
                            <select
                                id="vendor"
                                value={form.data.vendor}
                                disabled={subaccount !== null}
                                onChange={(event) =>
                                    form.setData((data) => ({ ...data, vendor: event.target.value, bank_code: '' }))
                                }
                                className={selectClass}
                            >
                                {vendors.map((option) => (
                                    <option key={option.value} value={option.value} disabled={!option.configured}>
                                        {option.configured ? option.label : `${option.label} (not configured)`}
                                    </option>
                                ))}
                            </select>
                        </Field>
                        <Field label="Business name" htmlFor="business_name" error={form.errors.business_name}>
                            <Input
                                id="business_name"
                                value={form.data.business_name}
                                onChange={(event) => form.setData('business_name', event.target.value)}
                                maxLength={150}
                                required
                            />
                        </Field>
                        <Field label="Bank" htmlFor="bank_code" error={form.errors.bank_code ?? error ?? undefined}>
                            <select
                                id="bank_code"
                                value={form.data.bank_code}
                                onChange={(event) => form.setData('bank_code', event.target.value)}
                                className={selectClass}
                                disabled={loading || banks.length === 0}
                                required
                            >
                                <option value="">{loading ? 'Loading banks…' : 'Pick a bank'}</option>
                                {banks.map((bank) => (
                                    <option key={bank.code} value={bank.code}>
                                        {bank.name}
                                    </option>
                                ))}
                            </select>
                        </Field>
                        <Field label="Account number" htmlFor="account_number" error={form.errors.account_number}>
                            <Input
                                id="account_number"
                                inputMode="numeric"
                                value={form.data.account_number}
                                onChange={(event) => form.setData('account_number', event.target.value)}
                                required
                            />
                        </Field>
                        <Field
                            label="Contact email"
                            htmlFor="contact_email"
                            error={form.errors.contact_email}
                            hint={vendor?.needs_email ? undefined : 'Optional.'}
                        >
                            <Input
                                id="contact_email"
                                type="email"
                                value={form.data.contact_email}
                                onChange={(event) => form.setData('contact_email', event.target.value)}
                                required={vendor?.needs_email}
                            />
                        </Field>
                        <Field
                            label="Contact phone"
                            htmlFor="contact_phone"
                            error={form.errors.contact_phone}
                            hint={vendor?.needs_phone ? undefined : 'Optional.'}
                        >
                            <Input
                                id="contact_phone"
                                type="tel"
                                value={form.data.contact_phone}
                                onChange={(event) => form.setData('contact_phone', event.target.value)}
                                required={vendor?.needs_phone}
                            />
                        </Field>
                        <Field
                            label="Site share (%)"
                            htmlFor="platform_percentage"
                            error={form.errors.platform_percentage}
                            hint="What the site keeps of each split payment; the payee gets the rest."
                        >
                            <Input
                                id="platform_percentage"
                                inputMode="decimal"
                                value={form.data.platform_percentage}
                                onChange={(event) => form.setData('platform_percentage', event.target.value)}
                            />
                        </Field>
                        <Field
                            label="Description"
                            htmlFor="description"
                            error={form.errors.description}
                            hint="Optional."
                        >
                            <Input
                                id="description"
                                value={form.data.description}
                                onChange={(event) => form.setData('description', event.target.value)}
                                maxLength={250}
                            />
                        </Field>
                    </div>
                    <Label className="font-normal">
                        <Checkbox
                            checked={form.data.is_active}
                            onCheckedChange={(checked) => form.setData('is_active', checked === true)}
                        />
                        On: checkouts may be split with it
                    </Label>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Save
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
