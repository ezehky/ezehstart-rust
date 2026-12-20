import { Link, router, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft, CalendarClock, Send, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import {
    DesignPanel,
    EmailBuilder,
    MergeTags,
    PreviewButton,
    serialize,
    withKeys,
    type EditorProps,
    type EmailContent,
    type EmailDesign,
} from '@/components/email-builder';
import { Field, InputError } from '@/components/field';
import { selectClass } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

type Audience = 'newsletter' | 'members' | 'notification_type' | 'specific';

interface Campaign {
    id: number | null;
    name: string;
    subject: string;
    preview_text: string;
    from_name: string;
    from_email: string;
    reply_to: string;
    content: EmailContent;
    design: EmailDesign;
    footer_section_id: number | null;
    email_template_id: number | null;
    audience: Audience;
    recipient_emails: string;
    notification_type_id: number | null;
    recurrence: string;
    recurrence_ends_at: string | null;
    status: string;
    scheduled_at: string | null;
    estimated?: number;
}

const url = '/app-splash/campaigns';

/** An ISO time as the value a datetime-local input takes, in the browser's own zone. */
function toLocalInput(value: string | null) {
    if (!value) return '';
    const date = new Date(value);
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

const fromLocalInput = (value: string) => (value ? new Date(value).toISOString() : null);

export default function CampaignEdit({
    campaign,
    senders,
    customDomain,
    audiences,
    notificationTypes,
    recurrences,
    editor,
}: {
    campaign: Campaign;
    senders: { email: string; name: string }[];
    customDomain: string | null;
    audiences: { value: Audience; label: string }[];
    notificationTypes: { id: number; title: string }[];
    recurrences: { value: string; label: string }[];
    editor: EditorProps;
}) {
    const access = usePage<SharedProps>().props.auth.gates['marketing.campaigns'];
    const [content, setContent] = useState(() => withKeys(campaign.content));
    const [design, setDesign] = useState(campaign.design);
    const [contentChanged, setContentChanged] = useState(false);
    const form = useForm({
        name: campaign.name,
        subject: campaign.subject,
        preview_text: campaign.preview_text,
        from_name: campaign.from_name,
        from_email: campaign.from_email,
        reply_to: campaign.reply_to ?? '',
        footer_section_id: campaign.footer_section_id,
        email_template_id: campaign.email_template_id,
        audience: campaign.audience,
        recipient_emails: campaign.recipient_emails,
        notification_type_id: campaign.notification_type_id,
        recurrence: campaign.recurrence,
        recurrence_ends_at: toLocalInput(campaign.recurrence_ends_at),
    });
    const dirty = form.isDirty || contentChanged;
    const footers = editor.sections.filter((section) => section.section_type === 'footer');

    function save(event: React.FormEvent) {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            content: serialize(content),
            design: serialize(design),
            recurrence_ends_at: fromLocalInput(data.recurrence_ends_at),
        }));
        const options = {
            preserveScroll: true,
            onSuccess: () => {
                form.setDefaults();
                setContentChanged(false);
            },
        };

        if (campaign.id) {
            form.put(`${url}/${campaign.id}`, options);
        } else {
            form.post(url, options);
        }
    }

    return (
        <WorkspaceLayout title={campaign.id ? campaign.name : 'New campaign'}>
            <PageHeader
                title={campaign.id ? campaign.name || 'Campaign' : 'New campaign'}
                description={
                    campaign.status === 'scheduled' && campaign.scheduled_at
                        ? `Scheduled for ${new Date(campaign.scheduled_at).toLocaleString()}. Saving keeps it scheduled.`
                        : 'Save as often as you like: nothing is sent until you send or schedule it.'
                }
                actions={
                    <Button variant="outline" asChild>
                        <Link href={url}>
                            <ArrowLeft /> Campaigns
                        </Link>
                    </Button>
                }
            />

            <form onSubmit={save} className="grid gap-6 lg:grid-cols-[1fr_20rem]">
                <div className="grid content-start gap-6">
                    <Card>
                        <CardHeader>
                            <CardTitle>The email</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <Field
                                label="Campaign name"
                                htmlFor="name"
                                error={form.errors.name}
                                hint="Only you see this."
                            >
                                <Input
                                    id="name"
                                    value={form.data.name}
                                    onChange={(e) => form.setData('name', e.target.value)}
                                />
                            </Field>
                            <Field
                                label="Subject"
                                htmlFor="subject"
                                error={form.errors.subject}
                                hint="Merge tags work here too."
                            >
                                <Input
                                    id="subject"
                                    value={form.data.subject}
                                    onChange={(e) => form.setData('subject', e.target.value)}
                                />
                            </Field>
                            <Field
                                label="Preview text"
                                htmlFor="preview_text"
                                error={form.errors.preview_text}
                                hint="The line most inboxes show after the subject."
                            >
                                <Input
                                    id="preview_text"
                                    value={form.data.preview_text}
                                    onChange={(e) => form.setData('preview_text', e.target.value)}
                                />
                            </Field>
                            <div className="grid gap-4 sm:grid-cols-3">
                                <Field label="From name" htmlFor="from_name" error={form.errors.from_name}>
                                    <Input
                                        id="from_name"
                                        value={form.data.from_name}
                                        onChange={(e) => form.setData('from_name', e.target.value)}
                                    />
                                </Field>
                                <Field
                                    label="From address"
                                    htmlFor="from_email"
                                    error={form.errors.from_email}
                                    hint={customDomain ? `Or anything @${customDomain}.` : undefined}
                                >
                                    <Input
                                        id="from_email"
                                        list="campaign-senders"
                                        value={form.data.from_email}
                                        onChange={(e) => form.setData('from_email', e.target.value)}
                                    />
                                    <datalist id="campaign-senders">
                                        {senders.map((sender) => (
                                            <option key={sender.email} value={sender.email}>
                                                {sender.name}
                                            </option>
                                        ))}
                                    </datalist>
                                </Field>
                                <Field
                                    label="Reply-to"
                                    htmlFor="reply_to"
                                    error={form.errors.reply_to}
                                    hint="Optional."
                                >
                                    <Input
                                        id="reply_to"
                                        type="email"
                                        value={form.data.reply_to}
                                        onChange={(e) => form.setData('reply_to', e.target.value)}
                                    />
                                </Field>
                            </div>
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Content</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <EmailBuilder
                                content={content}
                                onChange={(next) => {
                                    setContent(next);
                                    setContentChanged(true);
                                }}
                                editor={editor}
                                error={form.errors['content' as keyof typeof form.errors]}
                            />
                            <Field label="Footer" htmlFor="footer_section_id" error={form.errors.footer_section_id}>
                                <select
                                    id="footer_section_id"
                                    className={selectClass}
                                    value={form.data.footer_section_id ?? ''}
                                    onChange={(e) =>
                                        form.setData(
                                            'footer_section_id',
                                            e.target.value ? Number(e.target.value) : null,
                                        )
                                    }
                                >
                                    <option value="">No footer section</option>
                                    {footers.map((section) => (
                                        <option key={section.id} value={section.id}>
                                            {section.name}
                                            {section.is_default ? ' (default)' : ''}
                                        </option>
                                    ))}
                                </select>
                            </Field>
                            <p className="text-xs text-muted-foreground">
                                An unsubscribe link is always added at the very bottom, whatever the footer says.
                            </p>
                        </CardContent>
                    </Card>
                </div>

                <div className="grid content-start gap-6">
                    <Card>
                        <CardContent className="grid gap-2">
                            <Button type="submit" disabled={form.processing}>
                                Save
                            </Button>
                            <PreviewButton
                                content={content}
                                design={design}
                                subject={form.data.subject}
                                previewText={form.data.preview_text}
                                footerSectionId={form.data.footer_section_id}
                            />
                            {dirty && <p className="text-xs text-amber-600">Unsaved changes.</p>}
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Audience</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-3">
                            <select
                                aria-label="Audience"
                                className={selectClass}
                                value={form.data.audience}
                                onChange={(e) => form.setData('audience', e.target.value as Audience)}
                            >
                                {audiences.map((audience) => (
                                    <option key={audience.value} value={audience.value}>
                                        {audience.label}
                                    </option>
                                ))}
                            </select>
                            {form.data.audience === 'notification_type' && (
                                <div className="grid gap-1.5">
                                    <select
                                        aria-label="Notification type"
                                        className={selectClass}
                                        value={form.data.notification_type_id ?? ''}
                                        onChange={(e) =>
                                            form.setData(
                                                'notification_type_id',
                                                e.target.value ? Number(e.target.value) : null,
                                            )
                                        }
                                    >
                                        <option value="">Pick a type…</option>
                                        {notificationTypes.map((type) => (
                                            <option key={type.id} value={type.id}>
                                                {type.title}
                                            </option>
                                        ))}
                                    </select>
                                    <InputError message={form.errors.notification_type_id} />
                                    <p className="text-xs text-muted-foreground">
                                        Active members who have this type switched on under Notifications.
                                    </p>
                                </div>
                            )}
                            {form.data.audience === 'specific' && (
                                <div className="grid gap-1.5">
                                    <Textarea
                                        rows={5}
                                        aria-label="Addresses"
                                        placeholder="One address per line, or separated by commas"
                                        value={form.data.recipient_emails}
                                        onChange={(e) => form.setData('recipient_emails', e.target.value)}
                                    />
                                    <InputError message={form.errors.recipient_emails} />
                                </div>
                            )}
                            {campaign.estimated !== undefined && (
                                <p className="text-sm text-muted-foreground">
                                    Reaches {campaign.estimated.toLocaleString()} address
                                    {campaign.estimated === 1 ? '' : 'es'} as saved.
                                </p>
                            )}
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Repeat</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-3">
                            <select
                                aria-label="Repeat"
                                className={selectClass}
                                value={form.data.recurrence}
                                onChange={(e) => form.setData('recurrence', e.target.value)}
                            >
                                {recurrences.map((recurrence) => (
                                    <option key={recurrence.value} value={recurrence.value}>
                                        {recurrence.label}
                                    </option>
                                ))}
                            </select>
                            {form.data.recurrence !== 'none' && (
                                <Field
                                    label="Last run by"
                                    htmlFor="recurrence_ends_at"
                                    error={form.errors.recurrence_ends_at}
                                    hint="Empty repeats until you stop it."
                                >
                                    <Input
                                        id="recurrence_ends_at"
                                        type="datetime-local"
                                        value={form.data.recurrence_ends_at}
                                        onChange={(e) => form.setData('recurrence_ends_at', e.target.value)}
                                    />
                                </Field>
                            )}
                        </CardContent>
                    </Card>

                    {campaign.id && covers(access, 'modify') && <SendPanel campaign={campaign} dirty={dirty} />}

                    <Card>
                        <CardHeader>
                            <CardTitle>Design</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <DesignPanel
                                design={design}
                                onChange={(next) => {
                                    setDesign(next);
                                    setContentChanged(true);
                                }}
                            />
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Merge tags</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <MergeTags variables={editor.variables} />
                        </CardContent>
                    </Card>

                    {campaign.id && covers(access, 'full') && (
                        <ConfirmDialog
                            trigger={
                                <Button type="button" variant="outline">
                                    <Trash2 /> Delete the campaign
                                </Button>
                            }
                            title={`Delete ${campaign.name}?`}
                            consequence="The draft is gone for good, and it will not be sent."
                            href={`${url}/${campaign.id}`}
                        />
                    )}
                </div>
            </form>
        </WorkspaceLayout>
    );
}

function SendPanel({ campaign, dirty }: { campaign: Campaign; dirty: boolean }) {
    const schedule = useForm({ scheduled_at: toLocalInput(campaign.scheduled_at) });
    const test = useForm({ emails: '' });

    return (
        <Card>
            <CardHeader>
                <CardTitle className="flex items-center gap-2">
                    Send {campaign.status === 'scheduled' && <Badge variant="outline">Scheduled</Badge>}
                </CardTitle>
            </CardHeader>
            <CardContent className="grid gap-4">
                {dirty && <p className="text-xs text-amber-600">Save first: sending uses the saved campaign.</p>}

                <form
                    className="grid gap-2"
                    onSubmit={(event) => {
                        event.preventDefault();
                        test.post(`${url}/${campaign.id}/tests`, {
                            preserveScroll: true,
                            onSuccess: () => test.reset(),
                        });
                    }}
                >
                    <Input
                        aria-label="Test addresses"
                        placeholder="Test to: you@example.com"
                        value={test.data.emails}
                        onChange={(e) => test.setData('emails', e.target.value)}
                    />
                    <InputError message={test.errors.emails} />
                    <Button type="submit" variant="outline" disabled={test.processing || dirty}>
                        Send a test
                    </Button>
                </form>

                <form
                    className="grid gap-2"
                    onSubmit={(event) => {
                        event.preventDefault();
                        schedule.transform((data) => ({ scheduled_at: fromLocalInput(data.scheduled_at) }));
                        schedule.post(`${url}/${campaign.id}/schedule`, { preserveScroll: true });
                    }}
                >
                    <Input
                        type="datetime-local"
                        aria-label="Send at"
                        value={schedule.data.scheduled_at}
                        onChange={(e) => schedule.setData('scheduled_at', e.target.value)}
                    />
                    <InputError message={schedule.errors.scheduled_at} />
                    <Button
                        type="submit"
                        variant="outline"
                        disabled={schedule.processing || dirty || !schedule.data.scheduled_at}
                    >
                        <CalendarClock /> Schedule
                    </Button>
                </form>

                <ConfirmDialog
                    trigger={
                        <Button type="button" disabled={dirty}>
                            <Send /> Send now
                        </Button>
                    }
                    title={`Send ${campaign.name} now?`}
                    consequence="It starts going out within the minute and can't be called back once it has started."
                    confirmLabel="Send now"
                    method="post"
                    href={`${url}/${campaign.id}/schedule`}
                />
                {campaign.status === 'scheduled' && (
                    <Button
                        type="button"
                        variant="ghost"
                        onClick={() => router.delete(`${url}/${campaign.id}/schedule`, { preserveScroll: true })}
                    >
                        Back to a draft
                    </Button>
                )}
            </CardContent>
        </Card>
    );
}
