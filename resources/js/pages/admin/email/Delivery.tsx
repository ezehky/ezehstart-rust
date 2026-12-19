import { router, useForm, usePage } from '@inertiajs/react';
import { CheckCircle2, FileText, KeyRound, Send, XCircle } from 'lucide-react';
import { useState } from 'react';

import { EmailSettingsTabs } from '@/components/email-settings-tabs';
import { Field, InputError } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { cn } from '@/lib/utils';
import { covers, type SharedProps } from '@/types';

type Provider = 'log' | 'resend' | 'brevo' | 'smtp';

interface ProviderOption {
    value: Provider;
    label: string;
    description: string;
    missing: string[];
    optional: string[];
    delivers: boolean;
}

interface TestResult {
    provider: Provider;
    ok: boolean;
    message: string;
}

export default function Delivery({
    picked,
    active,
    providers,
    testTo,
}: {
    picked: Provider;
    active: Provider;
    providers: ProviderOption[];
    testTo: string;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['config.email-settings'];
    const canSwitch = covers(access, 'full');
    const canTest = covers(access, 'modify');
    const form = useForm({ provider: picked });
    const [to, setTo] = useState(testTo);
    const [testing, setTesting] = useState(false);
    const [result, setResult] = useState<TestResult | null>(null);
    const [testError, setTestError] = useState<string | undefined>();

    const option = (value: Provider) => providers.find((provider) => provider.value === value)!;
    const current = option(active);
    const pickedOption = option(picked);
    const selected = option(form.data.provider);

    function save(event: React.FormEvent) {
        event.preventDefault();
        form.put('/app-splash/email-delivery', { preserveScroll: true });
    }

    function sendTest() {
        setTesting(true);
        setResult(null);
        setTestError(undefined);
        router.post(
            '/app-splash/delivery-tests',
            { provider: form.data.provider, to },
            {
                preserveScroll: true,
                preserveState: true,
                onSuccess: (page) =>
                    setResult(
                        ((page.flash as Record<string, unknown> | undefined)?.deliveryTest as TestResult | undefined) ??
                            null,
                    ),
                onError: (errors) => setTestError(errors.to ?? errors.provider),
                onFinish: () => setTesting(false),
            },
        );
    }

    return (
        <WorkspaceLayout title="Email settings">
            <PageHeader
                title="Email settings"
                description="Who the site's email comes from, and which service delivers it."
            />
            <EmailSettingsTabs active="delivery" />

            <Card>
                <CardContent className="flex items-start gap-4">
                    <span
                        className={cn(
                            'flex size-11 shrink-0 items-center justify-center rounded-full',
                            current.delivers
                                ? 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-300'
                                : 'bg-amber-500/10 text-amber-600 dark:text-amber-300',
                        )}
                    >
                        {current.delivers ? <Send className="size-5" /> : <FileText className="size-5" />}
                    </span>
                    <div>
                        <p className="font-medium">
                            {current.delivers
                                ? `Email is being delivered through ${current.label}`
                                : 'Email is going to the log. Nothing is delivered.'}
                        </p>
                        <p className="mt-1 text-sm text-muted-foreground">
                            {picked !== active
                                ? `${pickedOption.label} is picked but missing ${pickedOption.missing.join(', ')} in .env, so the log is used meanwhile.`
                                : current.delivers
                                  ? 'Receipts, sign-in codes and reminders all go this way. The from-addresses are on the Sender tab.'
                                  : 'Receipts, sign-in codes and reminders are written to the log instead of being sent. Pick a provider below once it is set up.'}
                        </p>
                    </div>
                </CardContent>
            </Card>

            <form onSubmit={save} className="grid gap-6">
                <Card>
                    <CardHeader>
                        <CardTitle>Provider</CardTitle>
                        <CardDescription>
                            A provider needs its keys in .env before it can be picked. Restart the app after changing
                            .env.
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="grid gap-3 sm:grid-cols-2">
                        {providers.map((provider) => {
                            const ready = provider.missing.length === 0;
                            const chosen = form.data.provider === provider.value;

                            return (
                                <button
                                    key={provider.value}
                                    type="button"
                                    onClick={() => form.setData('provider', provider.value)}
                                    className={cn(
                                        'grid gap-2 rounded-lg border p-4 text-left transition-colors',
                                        chosen ? 'border-primary ring-2 ring-primary/20' : 'hover:bg-muted/50',
                                    )}
                                >
                                    <span className="flex items-center justify-between gap-2">
                                        <span className="font-medium">{provider.label}</span>
                                        {ready ? (
                                            <CheckCircle2 className="size-4 text-emerald-600" />
                                        ) : (
                                            <KeyRound className="size-4 text-amber-600" />
                                        )}
                                    </span>
                                    <span className="text-sm text-muted-foreground">{provider.description}</span>
                                    {!ready && (
                                        <span className="text-xs text-amber-700 dark:text-amber-300">
                                            Needs {provider.missing.join(', ')} in .env.
                                        </span>
                                    )}
                                    {ready && provider.optional.length > 0 && (
                                        <span className="text-xs text-muted-foreground">
                                            Also reads {provider.optional.join(', ')}.
                                        </span>
                                    )}
                                </button>
                            );
                        })}
                        <div className="sm:col-span-2">
                            <InputError message={form.errors.provider} />
                        </div>
                    </CardContent>
                </Card>

                {canSwitch && (
                    <div>
                        <Button
                            type="submit"
                            disabled={form.processing || form.data.provider === picked || selected.missing.length > 0}
                        >
                            Use {selected.label}
                        </Button>
                    </div>
                )}
            </form>

            {canTest && (
                <Card>
                    <CardHeader>
                        <CardTitle>Send a test</CardTitle>
                        <CardDescription>
                            Goes through {selected.label}, the card selected above, whether or not it has been saved.
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        <div className="flex flex-wrap items-end gap-3">
                            <div className="min-w-64 flex-1">
                                <Field label="Send to" htmlFor="test_to" error={testError}>
                                    <Input
                                        id="test_to"
                                        type="email"
                                        value={to}
                                        onChange={(event) => setTo(event.target.value)}
                                    />
                                </Field>
                            </div>
                            <Button type="button" variant="outline" disabled={testing || !to} onClick={sendTest}>
                                <Send /> {testing ? 'Sending…' : 'Send test'}
                            </Button>
                        </div>
                        {result && (
                            <div
                                className={cn(
                                    'flex gap-2 rounded-md border px-3 py-2 text-sm',
                                    result.ok
                                        ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-900 dark:text-emerald-200'
                                        : 'border-destructive/30 bg-destructive/10 text-destructive',
                                )}
                            >
                                {result.ok ? (
                                    <CheckCircle2 className="mt-0.5 size-4 shrink-0" />
                                ) : (
                                    <XCircle className="mt-0.5 size-4 shrink-0" />
                                )}
                                <span>{result.message}</span>
                            </div>
                        )}
                    </CardContent>
                </Card>
            )}
        </WorkspaceLayout>
    );
}
