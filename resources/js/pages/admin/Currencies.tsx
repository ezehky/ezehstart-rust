import { useForm, usePage } from '@inertiajs/react';
import { Pencil, Plus, Star, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { Field } from '@/components/field';
import { selectClass } from '@/components/library/visibility-fields';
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

interface Row {
    id: number;
    name: string;
    code: string;
    symbol: string;
    symbol_position: 'before' | 'after';
    rate: string;
    is_default: boolean;
    is_active: boolean;
}

const url = '/app-splash/currencies';

export default function Currencies({ currencies }: { currencies: Row[] }) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['config.currencies'];
    const [editing, setEditing] = useState<Row | 'new' | null>(null);
    const base = currencies.find((currency) => currency.is_default);

    return (
        <WorkspaceLayout title="Currencies">
            <PageHeader
                title="Currencies"
                description={`The ledger is kept in ${base ? base.code : 'the default currency'}. Every other currency is a rate against it, used only to show amounts.`}
                actions={
                    covers(access, 'create') && (
                        <Button onClick={() => setEditing('new')}>
                            <Plus /> New currency
                        </Button>
                    )
                }
            />

            <Card>
                <CardContent className="divide-y p-0">
                    {currencies.length === 0 && (
                        <p className="px-6 py-10 text-center text-sm text-muted-foreground">
                            No currencies yet. Amounts show in naira until one is added.
                        </p>
                    )}
                    {currencies.map((currency) => (
                        <div key={currency.id} className="flex flex-wrap items-center gap-3 px-6 py-3">
                            <span className="w-12 text-center text-lg font-semibold">{currency.symbol}</span>
                            <div className="min-w-40 flex-1">
                                <p className="font-medium">
                                    {currency.name} <span className="text-muted-foreground">{currency.code}</span>
                                </p>
                                <p className="text-xs text-muted-foreground">
                                    {currency.is_default
                                        ? 'Default: the ledger is kept in this currency'
                                        : `1 ${base?.code ?? 'default'} = ${currency.rate} ${currency.code}`}
                                </p>
                            </div>
                            {currency.is_default && <Badge>Default</Badge>}
                            {!currency.is_active && <Badge variant="outline">Off</Badge>}
                            {covers(access, 'full') && !currency.is_default && currency.is_active && (
                                <ConfirmDialog
                                    trigger={
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            aria-label={`Make ${currency.code} the default`}
                                        >
                                            <Star />
                                        </Button>
                                    }
                                    title={`Make ${currency.code} the default?`}
                                    consequence="Every rate is rebased against it. Amounts already in the ledger are not converted: they will be read as this currency from now on. Only do this on a site that is still being set up."
                                    confirmLabel="Make default"
                                    href="/app-splash/default-currency"
                                    method="put"
                                    data={{ currency_id: currency.id }}
                                />
                            )}
                            {covers(access, 'modify') && (
                                <Button
                                    size="icon"
                                    variant="ghost"
                                    aria-label={`Edit ${currency.code}`}
                                    onClick={() => setEditing(currency)}
                                >
                                    <Pencil />
                                </Button>
                            )}
                            {covers(access, 'full') && !currency.is_default && (
                                <ConfirmDialog
                                    trigger={
                                        <Button size="icon" variant="ghost" aria-label={`Delete ${currency.code}`}>
                                            <Trash2 />
                                        </Button>
                                    }
                                    title={`Delete ${currency.code}?`}
                                    consequence="Members who picked it go back to seeing the default currency."
                                    href={`${url}/${currency.id}`}
                                />
                            )}
                        </div>
                    ))}
                </CardContent>
            </Card>

            {editing && (
                <CurrencyDialog
                    currency={editing === 'new' ? null : editing}
                    baseCode={base?.code ?? null}
                    onClose={() => setEditing(null)}
                />
            )}
        </WorkspaceLayout>
    );
}

function CurrencyDialog({
    currency,
    baseCode,
    onClose,
}: {
    currency: Row | null;
    baseCode: string | null;
    onClose: () => void;
}) {
    const form = useForm({
        name: currency?.name ?? '',
        code: currency?.code ?? '',
        symbol: currency?.symbol ?? '',
        symbol_position: currency?.symbol_position ?? 'before',
        rate: currency?.rate ?? '',
        is_active: currency?.is_active ?? true,
    });
    const isDefault = currency?.is_default ?? false;

    function submit(event: React.FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: onClose };

        if (currency) {
            form.put(`${url}/${currency.id}`, options);
        } else {
            form.post(url, options);
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{currency ? `Edit ${currency.code}` : 'New currency'}</DialogTitle>
                    </DialogHeader>
                    <Field label="Name" htmlFor="name" error={form.errors.name}>
                        <Input
                            id="name"
                            maxLength={60}
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                            required
                        />
                    </Field>
                    <div className="grid gap-4 sm:grid-cols-3">
                        <Field label="Code" htmlFor="code" error={form.errors.code}>
                            <Input
                                id="code"
                                maxLength={3}
                                className="uppercase"
                                value={form.data.code}
                                onChange={(event) => form.setData('code', event.target.value)}
                                required
                            />
                        </Field>
                        <Field label="Symbol" htmlFor="symbol" error={form.errors.symbol}>
                            <Input
                                id="symbol"
                                maxLength={10}
                                value={form.data.symbol}
                                onChange={(event) => form.setData('symbol', event.target.value)}
                                required
                            />
                        </Field>
                        <Field label="Symbol goes" htmlFor="symbol_position" error={form.errors.symbol_position}>
                            <select
                                id="symbol_position"
                                className={selectClass}
                                value={form.data.symbol_position}
                                onChange={(event) =>
                                    form.setData('symbol_position', event.target.value as 'before' | 'after')
                                }
                            >
                                <option value="before">Before</option>
                                <option value="after">After</option>
                            </select>
                        </Field>
                    </div>
                    <Field
                        label={baseCode && !isDefault ? `Rate: how much 1 ${baseCode} is worth` : 'Rate'}
                        htmlFor="rate"
                        error={form.errors.rate}
                    >
                        <Input
                            id="rate"
                            inputMode="decimal"
                            value={isDefault ? '1' : form.data.rate}
                            onChange={(event) => form.setData('rate', event.target.value)}
                            disabled={isDefault}
                            required
                        />
                    </Field>
                    <Label htmlFor="is_active" className="font-normal">
                        <Checkbox
                            id="is_active"
                            checked={isDefault || form.data.is_active}
                            disabled={isDefault}
                            onCheckedChange={(checked) => form.setData('is_active', checked === true)}
                        />
                        Members can pick it
                    </Label>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Save currency
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
