export type GateAccess = 'none' | 'view' | 'modify' | 'create' | 'full';

export type GateMap = Record<string, GateAccess>;

export type UserStatus = 'active' | 'suspended' | 'pending_deletion' | 'deleted';

export const userStatusLabels: Record<UserStatus, string> = {
    active: 'Active',
    suspended: 'Suspended',
    pending_deletion: 'Deletion scheduled',
    deleted: 'Deleted',
};

export interface User {
    id: number;
    name: string;
    email: string;
    email_verified_at: string | null;
    phone_number: string | null;
    avatar: string | null;
    user_type: 'user' | 'admin';
    status: UserStatus;
    timezone: string | null;
    last_seen_at: string | null;
    deletion_requested_at: string | null;
    deletion_scheduled_at: string | null;
    deleted_at: string | null;
    created_at: string;
    updated_at: string;
}

export interface Role {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    gates: GateMap | null;
    is_active: boolean;
    is_protected: boolean;
    users_count?: number;
}

export interface NotificationEntry {
    id: number;
    label: string;
    icon: string;
    tone: 'green' | 'red' | 'amber' | 'blue' | 'neutral';
    message: string;
    url: string | null;
    read: boolean;
    created_at: string;
}

/** A queue an administrator's gates reach, which stays until its records are dealt with. */
export interface WaitingQueue {
    key: string;
    label: string;
    message: string;
    href: string;
    since: string | null;
}

export interface NotificationFeed {
    entries: NotificationEntry[];
    waiting: WaitingQueue[];
}

/** The public popup: the latest live announcement, or the plain newsletter sign-up. */
export interface Popup {
    key: string;
    delay: number;
    newsletter: boolean;
    layout: 'stacked' | 'split';
    title?: string | null;
    body?: string | null;
    image?: { url: string; alt: string } | null;
    icon?: string | null;
    link_url?: string | null;
    link_label?: string | null;
}

export interface SharedProps {
    name: string;
    auth: { user: User | null; gates: GateMap };
    currency: Currency;
    status: string | null;
    importReport: { imported: number; unchanged: number; skipped: string[] } | null;
    impersonating: { minutesRemaining: number } | null;
    accountDeletion: boolean;
    dataExport: boolean;
    captchaSiteKey: string | null;
    outstandingPolicies: { title: string; href: string; version: string }[];
    legalPages: { label: string; href: string }[];
    analytics: string | null;
    cookieBanner: { consent: boolean } | null;
    footerNewsletter: boolean;
    popup: Popup | null;
    notifications: { unread: number; waiting: number } | null;
    notificationFeed?: NotificationFeed | null;
    [key: string]: unknown;
}

export interface PaginationLink {
    url: string | null;
    label: string;
    active: boolean;
}

export interface Paginated<T> {
    data: T[];
    current_page: number;
    last_page: number;
    total: number;
    from: number | null;
    to: number | null;
    links: PaginationLink[];
}

const ladder: GateAccess[] = ['none', 'view', 'modify', 'create', 'full'];

/** Mirrors GateAccess::covers: a courtesy for hiding controls; the server checks again. */
export function covers(held: GateAccess | undefined, required: GateAccess): boolean {
    if (!held || held === 'none' || required === 'none') {
        return false;
    }

    return ladder.indexOf(held) >= ladder.indexOf(required);
}

export type PolicyType = 'terms' | 'privacy' | 'cookies';

export type PolicyStatus = 'draft' | 'published' | 'archived';

export interface Policy {
    id: number;
    policy_type: PolicyType;
    version: string;
    title: string;
    intro: string | null;
    content: string;
    requires_consent: boolean;
    status: PolicyStatus;
    effective_at: string | null;
    created_at: string;
    updated_at: string;
    consents_count?: number;
}

export interface Faq {
    id: number;
    faq_type: string;
    question: string;
    answer: string;
    flow_order: number;
    is_active: boolean;
}

export interface ContactLocation {
    label: string;
    address: string;
    phones: string[];
    emails: string[];
    map: string;
}

export type MediaVisibility = 'private' | 'type' | 'public';

export const mediaVisibilityLabels: Record<MediaVisibility, string> = {
    private: 'Private',
    type: 'One account type',
    public: 'Public',
};

export interface LibraryImage {
    id: number;
    title: string;
    alt_text: string | null;
    url: string;
    preview_url: string;
    mime_type: string;
    size: number;
    width: number | null;
    height: number | null;
    image_folder_id: number | null;
    visibility: MediaVisibility;
    visible_to_type: 'user' | 'admin' | null;
    can_crop: boolean;
    created_at: string;
}

export interface LibraryFolder {
    id: number;
    /** The name indented by depth, for a select. */
    label: string;
    name: string;
    parent_id: number | null;
    shared: boolean;
    visibility: MediaVisibility;
    visible_to_type: 'user' | 'admin' | null;
}

export type PostStatus = 'draft' | 'published' | 'scheduled' | 'archived';

export interface BlogCategory {
    id: number;
    name: string;
    slug: string;
    parent_id: number | null;
    description: string | null;
    flow_order: number;
    is_active: boolean;
}

export interface BlogTag {
    id: number;
    name: string;
    slug: string;
    is_active: boolean;
}

/** A post as a listing card shows it. */
export interface PostCard {
    id: number;
    title: string;
    slug: string;
    excerpt: string;
    cover: string | null;
    author: string;
    published_at: string | null;
    read_minutes: number;
    is_featured: boolean;
    categories: BlogCategory[];
}

export const postDate = (value: string | null) =>
    value ? new Date(value).toLocaleDateString(undefined, { dateStyle: 'long' }) : '';

export interface Currency {
    id: number | null;
    name: string;
    code: string;
    symbol: string;
    symbolPosition: 'before' | 'after';
    /** Hundred-millionths of one default-currency unit. */
    rate: number;
}

export type TransactionStatus =
    | 'confirmed'
    | 'queued'
    | 'processing'
    | 'failed'
    | 'cancelled'
    | 'rejected'
    | 'refunded'
    | 'confirmed_but_not_logged';

export type TransactionGroup = 'deposit' | 'withdrawal' | 'purchase' | 'refund' | 'subscription' | 'adjustment';
