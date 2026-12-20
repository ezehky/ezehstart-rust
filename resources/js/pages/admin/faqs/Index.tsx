import { router, useForm, usePage } from '@inertiajs/react';
import { ArrowDown, ArrowUp, Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { Field, InputError } from '@/components/field';
import { ImportDialog } from '@/components/import-dialog';
import { PageHeader } from '@/components/page-header';
import { RichTextEditor } from '@/components/rich-text-editor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type Faq, type SharedProps } from '@/types';

interface Group {
    value: string;
    title: string;
    description: string;
}

export default function Index({ faqs, groups }: { faqs: Faq[]; groups: Group[] }) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['static.faqs'];
    const [editing, setEditing] = useState<Faq | { faq_type: string } | null>(null);

    function move(list: Faq[], index: number, offset: number) {
        const ids = list.map((faq) => faq.id);
        [ids[index], ids[index + offset]] = [ids[index + offset], ids[index]];
        router.put('/app-splash/faqs/order', { ids }, { preserveScroll: true });
    }

    return (
        <WorkspaceLayout title="FAQs">
            <PageHeader
                title="FAQs"
                description="Questions and answers for the landing page. Hidden questions stay here but aren't shown to visitors."
                actions={
                    covers(access, 'create') && (
                        <ImportDialog
                            url="/app-splash/faqs/import"
                            subject="questions"
                            columns={['question', 'answer']}
                            optional={['section']}
                        />
                    )
                }
            />

            {groups.map((group) => {
                const list = faqs.filter((faq) => faq.faq_type === group.value);

                return (
                    <Card key={group.value}>
                        <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
                            <div className="grid gap-1">
                                <CardTitle>{group.title}</CardTitle>
                                <CardDescription>{group.description}</CardDescription>
                            </div>
                            {covers(access, 'create') && (
                                <Button
                                    size="sm"
                                    variant="outline"
                                    onClick={() => setEditing({ faq_type: group.value })}
                                >
                                    <Plus /> Add question
                                </Button>
                            )}
                        </CardHeader>
                        <CardContent>
                            {list.length === 0 ? (
                                <p className="text-sm text-muted-foreground">
                                    No questions yet. The landing page leaves the section out until there is one.
                                </p>
                            ) : (
                                <ol className="divide-y rounded-md border">
                                    {list.map((faq, index) => (
                                        <li key={faq.id} className="flex items-center gap-3 px-4 py-3">
                                            <span className="flex-1 text-sm">
                                                {faq.question}
                                                {!faq.is_active && (
                                                    <Badge variant="outline" className="ml-2">
                                                        Hidden
                                                    </Badge>
                                                )}
                                            </span>
                                            {covers(access, 'modify') && (
                                                <>
                                                    <Button
                                                        size="icon"
                                                        variant="ghost"
                                                        aria-label="Move up"
                                                        disabled={index === 0}
                                                        onClick={() => move(list, index, -1)}
                                                    >
                                                        <ArrowUp />
                                                    </Button>
                                                    <Button
                                                        size="icon"
                                                        variant="ghost"
                                                        aria-label="Move down"
                                                        disabled={index === list.length - 1}
                                                        onClick={() => move(list, index, 1)}
                                                    >
                                                        <ArrowDown />
                                                    </Button>
                                                    <Button
                                                        size="icon"
                                                        variant="ghost"
                                                        aria-label="Edit"
                                                        onClick={() => setEditing(faq)}
                                                    >
                                                        <Pencil />
                                                    </Button>
                                                </>
                                            )}
                                            {covers(access, 'full') && (
                                                <ConfirmDialog
                                                    trigger={
                                                        <Button size="icon" variant="ghost" aria-label="Delete">
                                                            <Trash2 />
                                                        </Button>
                                                    }
                                                    title="Delete this question?"
                                                    consequence={`“${faq.question}” comes off the landing page and can't be brought back. Hide it instead to keep it.`}
                                                    href={`/app-splash/faqs/${faq.id}`}
                                                />
                                            )}
                                        </li>
                                    ))}
                                </ol>
                            )}
                        </CardContent>
                    </Card>
                );
            })}

            {editing && <FaqDialog faq={editing} onClose={() => setEditing(null)} />}
        </WorkspaceLayout>
    );
}

function FaqDialog({ faq, onClose }: { faq: Faq | { faq_type: string }; onClose: () => void }) {
    const existing = 'id' in faq ? faq : null;
    const form = useForm({
        faq_type: faq.faq_type,
        question: existing?.question ?? '',
        answer: existing?.answer ?? '',
        is_active: existing?.is_active ?? true,
    });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: onClose };

        if (existing) {
            form.put(`/app-splash/faqs/${existing.id}`, options);
        } else {
            form.post('/app-splash/faqs', options);
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent className="sm:max-w-2xl">
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{existing ? 'Edit question' : 'Add a question'}</DialogTitle>
                    </DialogHeader>
                    <Field label="Question" htmlFor="question" error={form.errors.question}>
                        <Input
                            id="question"
                            value={form.data.question}
                            onChange={(event) => form.setData('question', event.target.value)}
                            required
                        />
                    </Field>
                    <div className="grid gap-2">
                        <Label htmlFor="answer">Answer</Label>
                        <RichTextEditor
                            id="answer"
                            value={form.data.answer}
                            onChange={(html) => form.setData('answer', html)}
                        />
                        <InputError message={form.errors.answer} />
                    </div>
                    <Label className="font-normal">
                        <Checkbox
                            checked={form.data.is_active}
                            onCheckedChange={(checked) => form.setData('is_active', checked === true)}
                        />
                        Show on the landing page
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
