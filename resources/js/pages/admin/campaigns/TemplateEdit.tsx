import { Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';
import { useState } from 'react';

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
import { Field } from '@/components/field';
import { selectClass } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

const url = '/app-splash/email-templates';

interface Slot {
    value: string;
    label: string;
    description: string;
    default_subject: string;
    tokens: { token: string; label: string }[];
    held_by: { id: number; name: string } | null;
}

export default function TemplateEdit({
    template,
    slots,
    editor,
}: {
    slots: Slot[];
    template: {
        id: number | null;
        name: string;
        description: string;
        subject: string;
        system_email: string | null;
        content: EmailContent;
        design: EmailDesign;
        footer_section_id: number | null;
    };
    editor: EditorProps;
}) {
    const canPreview = covers(usePage<SharedProps>().props.auth.gates['marketing.campaigns'], 'view');
    const [content, setContent] = useState(() => withKeys(template.content));
    const [design, setDesign] = useState(template.design);
    const form = useForm({
        name: template.name,
        description: template.description,
        subject: template.subject,
        system_email: template.system_email,
        footer_section_id: template.footer_section_id,
    });
    const slot = slots.find((option) => option.value === form.data.system_email) ?? null;
    const footers = editor.sections.filter((section) => section.section_type === 'footer');
    const errors = form.errors as Record<string, string | undefined>;

    function save(event: React.FormEvent) {
        event.preventDefault();
        form.transform((data) => ({ ...data, content: serialize(content), design: serialize(design) }));

        if (template.id) {
            form.put(`${url}/${template.id}`, { preserveScroll: true });
        } else {
            form.post(url);
        }
    }

    return (
        <WorkspaceLayout title={template.id ? template.name : 'New template'}>
            <PageHeader
                title={template.id ? template.name : 'New template'}
                actions={
                    <Button variant="outline" asChild>
                        <Link href={url}>
                            <ArrowLeft /> Templates
                        </Link>
                    </Button>
                }
            />
            <form onSubmit={save} className="grid gap-6 lg:grid-cols-[1fr_20rem]">
                <div className="grid content-start gap-6">
                    <Card>
                        <CardContent className="grid gap-4 sm:grid-cols-2">
                            <Field label="Name" htmlFor="name" error={form.errors.name}>
                                <Input
                                    id="name"
                                    value={form.data.name}
                                    onChange={(e) => form.setData('name', e.target.value)}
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
                                    onChange={(e) => form.setData('description', e.target.value)}
                                />
                            </Field>
                            <Field
                                label="Stands in for"
                                htmlFor="system_email"
                                error={form.errors.system_email}
                                hint={
                                    slot
                                        ? slot.description
                                        : 'Pick one to redesign an email the site sends on its own. Until this template has blocks, the built-in email still goes out.'
                                }
                            >
                                <select
                                    id="system_email"
                                    className={selectClass}
                                    value={form.data.system_email ?? ''}
                                    onChange={(e) => form.setData('system_email', e.target.value || null)}
                                >
                                    <option value="">Nothing: a starting point for campaigns</option>
                                    {slots.map((option) => {
                                        const elsewhere = option.held_by && option.held_by.id !== template.id;
                                        return (
                                            <option key={option.value} value={option.value} disabled={!!elsewhere}>
                                                {option.label}
                                                {elsewhere ? ` (used by ${option.held_by?.name})` : ''}
                                            </option>
                                        );
                                    })}
                                </select>
                            </Field>
                            {slot && (
                                <Field
                                    label="Subject"
                                    htmlFor="subject"
                                    error={form.errors.subject}
                                    hint={`Empty uses "${slot.default_subject}".`}
                                >
                                    <Input
                                        id="subject"
                                        value={form.data.subject}
                                        placeholder={slot.default_subject}
                                        onChange={(e) => form.setData('subject', e.target.value)}
                                    />
                                </Field>
                            )}
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle>Content</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <EmailBuilder
                                content={content}
                                onChange={setContent}
                                editor={editor}
                                error={errors.content ?? errors.design}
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
                                        </option>
                                    ))}
                                </select>
                            </Field>
                        </CardContent>
                    </Card>
                </div>
                <div className="grid content-start gap-6">
                    <Card>
                        <CardContent className="grid gap-2">
                            <Button type="submit" disabled={form.processing}>
                                Save
                            </Button>
                            {canPreview && (
                                <PreviewButton
                                    content={content}
                                    design={design}
                                    footerSectionId={form.data.footer_section_id}
                                />
                            )}
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle>Design</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <DesignPanel design={design} onChange={setDesign} />
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle>Merge tags</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <MergeTags variables={[...(slot?.tokens ?? []), ...editor.variables]} />
                        </CardContent>
                    </Card>
                </div>
            </form>
        </WorkspaceLayout>
    );
}
