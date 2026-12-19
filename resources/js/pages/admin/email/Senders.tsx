import { useForm, usePage } from '@inertiajs/react';

import { EmailSettingsTabs } from '@/components/email-settings-tabs';
import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

interface Sender {
    from: string;
    from_name: string;
    reply_to: string;
    reply_to_name: string;
}

export default function Senders({
    sender,
    custom,
    siteName,
    fallback,
}: {
    sender: Sender;
    custom: Sender;
    siteName: string;
    fallback: string;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const readOnly = !covers(gates['config.email-settings'], 'modify');
    const form = useForm({
        from: sender.from,
        from_name: sender.from_name,
        reply_to: sender.reply_to,
        reply_to_name: sender.reply_to_name,
        custom_domain: custom.from,
        custom_from_name: custom.from_name,
        custom_reply_to: custom.reply_to,
        custom_reply_to_name: custom.reply_to_name,
    });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.put('/app-splash/email-senders', { preserveScroll: true });
    }

    const input = (key: keyof typeof form.data, type = 'text', placeholder?: string) => (
        <Input
            id={key}
            type={type}
            placeholder={placeholder}
            value={form.data[key]}
            onChange={(event) => form.setData(key, event.target.value)}
            disabled={readOnly}
        />
    );

    return (
        <WorkspaceLayout title="Email settings">
            <PageHeader
                title="Email settings"
                description="Who the site's email comes from, and which service delivers it."
            />
            <EmailSettingsTabs active="sender" />

            <form onSubmit={submit} className="grid gap-6">
                <div className="grid gap-6 lg:grid-cols-2">
                    <Card>
                        <CardHeader>
                            <CardTitle>Default sender</CardTitle>
                            <CardDescription>
                                Receipts, sign-in codes and reminders. Leave the address on {fallback} until the
                                provider has verified another.
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <Field label="From address" htmlFor="from" error={form.errors.from}>
                                {input('from', 'email', 'hello@yourdomain.com')}
                            </Field>
                            <Field label="From name" htmlFor="from_name" error={form.errors.from_name}>
                                {input('from_name', 'text', siteName)}
                            </Field>
                            <Field
                                label="Reply-to address"
                                htmlFor="reply_to"
                                error={form.errors.reply_to}
                                hint="Optional. Where replies go when it isn't the from address."
                            >
                                {input('reply_to', 'email', 'support@yourdomain.com')}
                            </Field>
                            <Field label="Reply-to name" htmlFor="reply_to_name" error={form.errors.reply_to_name}>
                                {input('reply_to_name')}
                            </Field>
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Custom sender</CardTitle>
                            <CardDescription>
                                A domain rather than an address: campaigns can send as anything@it, like
                                news@yourdomain.com. The domain has to be verified with the provider.
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <Field label="Domain" htmlFor="custom_domain" error={form.errors.custom_domain}>
                                {input('custom_domain', 'text', 'yourdomain.com')}
                            </Field>
                            <Field label="From name" htmlFor="custom_from_name" error={form.errors.custom_from_name}>
                                {input('custom_from_name', 'text', siteName)}
                            </Field>
                            <Field
                                label="Reply-to address"
                                htmlFor="custom_reply_to"
                                error={form.errors.custom_reply_to}
                            >
                                {input('custom_reply_to', 'email')}
                            </Field>
                            <Field
                                label="Reply-to name"
                                htmlFor="custom_reply_to_name"
                                error={form.errors.custom_reply_to_name}
                            >
                                {input('custom_reply_to_name')}
                            </Field>
                        </CardContent>
                    </Card>
                </div>

                {!readOnly && (
                    <div>
                        <Button type="submit" disabled={form.processing}>
                            Save senders
                        </Button>
                    </div>
                )}
            </form>
        </WorkspaceLayout>
    );
}
