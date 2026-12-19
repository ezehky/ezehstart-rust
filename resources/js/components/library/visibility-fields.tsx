import { Field } from '@/components/field';
import type { MediaVisibility } from '@/types';

export type Audience = '' | 'user' | 'admin';

export const selectClass =
    'flex h-9 w-full rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50';

const descriptions: Record<MediaVisibility, (noun: string) => string> = {
    private: (noun) => `Only the owner and administrators can see this ${noun}.`,
    type: (noun) => `Every account of the chosen type can see and reuse this ${noun}.`,
    public: (noun) => `Anyone can see this ${noun}, including on public pages.`,
};

/** Who may see a library item. Only administrators get the choice: a member's media is always private. */
export function VisibilityFields({
    idPrefix,
    noun,
    visibility,
    audience,
    onVisibility,
    onAudience,
    errors = {},
}: {
    idPrefix: string;
    noun: string;
    visibility: MediaVisibility;
    audience: Audience;
    onVisibility: (value: MediaVisibility) => void;
    onAudience: (value: Audience) => void;
    errors?: { visibility?: string; visible_to_type?: string };
}) {
    return (
        <div className="grid gap-4 sm:grid-cols-2">
            <Field
                label="Who can see it"
                htmlFor={`${idPrefix}_visibility`}
                error={errors.visibility}
                hint={descriptions[visibility](noun)}
            >
                <select
                    id={`${idPrefix}_visibility`}
                    value={visibility}
                    onChange={(event) => onVisibility(event.target.value as MediaVisibility)}
                    className={selectClass}
                >
                    <option value="private">Private</option>
                    <option value="type">One account type</option>
                    <option value="public">Public</option>
                </select>
            </Field>
            {visibility === 'type' && (
                <Field label="Account type" htmlFor={`${idPrefix}_audience`} error={errors.visible_to_type}>
                    <select
                        id={`${idPrefix}_audience`}
                        value={audience}
                        onChange={(event) => onAudience(event.target.value as Audience)}
                        className={selectClass}
                        required
                    >
                        <option value="">Choose…</option>
                        <option value="user">Members</option>
                        <option value="admin">Administrators</option>
                    </select>
                </Field>
            )}
        </div>
    );
}
