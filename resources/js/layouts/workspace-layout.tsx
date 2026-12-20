import { Head, Link, router, usePage } from '@inertiajs/react';
import {
    Activity,
    Braces,
    BriefcaseBusiness,
    Archive,
    Bell,
    BellRing,
    Download,
    Cloud,
    CreditCard,
    Layers,
    Mail,
    Megaphone,
    Palette,
    Paintbrush,
    MailPlus,
    LayoutTemplate,
    Send,
    Repeat,
    Sparkles,
    Coins,
    Eye,
    FileText,
    FolderTree,
    HelpCircle,
    Images,
    MapPin,
    ChevronsUpDown,
    KeyRound,
    LayoutGrid,
    LogOut,
    Menu,
    Newspaper,
    Receipt,
    Settings,
    ShieldCheck,
    Split,
    Tags,
    Trash2,
    User as UserIcon,
    UserCog,
    Users,
    Video,
    type LucideIcon,
    Inbox,
} from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { NotificationBell } from '@/components/notification-bell';
import { StatusBanner } from '@/components/status-banner';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';
import { covers, type GateAccess, type GateMap, type SharedProps } from '@/types';

interface NavItem {
    title: string;
    href: string;
    icon: LucideIcon;
    gate?: string;
    /** The rung needed to show the link, when it is more than view. */
    level?: GateAccess;
}

const adminNavigation: NavItem[] = [
    { title: 'Dashboard', href: '/app-splash', icon: LayoutGrid, gate: 'dashboard' },
    { title: 'Members', href: '/app-splash/members', icon: Users, gate: 'users.members' },
    { title: 'Administrators', href: '/app-splash/admins', icon: UserCog, gate: 'users.admins' },
    { title: 'Roles', href: '/app-splash/roles', icon: ShieldCheck, gate: 'users.roles' },
    { title: 'Activity log', href: '/app-splash/activity', icon: Activity, gate: 'users.activity' },
    { title: 'Transactions', href: '/app-splash/transactions', icon: Receipt, gate: 'finance.transactions' },
    { title: 'Payments', href: '/app-splash/payments', icon: CreditCard, gate: 'finance.payments' },
    { title: 'Subscriptions', href: '/app-splash/subscriptions', icon: Repeat, gate: 'finance.subscriptions' },
    { title: 'Plans', href: '/app-splash/subscription-plans', icon: Layers, gate: 'finance.subscriptions' },
    { title: 'Subaccounts', href: '/app-splash/subaccounts', icon: Split, gate: 'finance.subaccounts' },
    { title: 'Newsletter', href: '/app-splash/newsletter', icon: Mail, gate: 'users.newsletter' },
    { title: 'Campaigns', href: '/app-splash/campaigns', icon: MailPlus, gate: 'marketing.campaigns' },
    {
        title: 'Email templates',
        href: '/app-splash/email-templates',
        icon: LayoutTemplate,
        gate: 'marketing.templates',
    },
    { title: 'Deleted accounts', href: '/app-splash/deleted-accounts', icon: Archive, gate: 'users.deleted' },
    { title: 'Policies', href: '/app-splash/policies', icon: FileText, gate: 'static.policies' },
    { title: 'FAQs', href: '/app-splash/faqs', icon: HelpCircle, gate: 'static.faqs' },
    { title: 'Enquiries', href: '/app-splash/enquiries', icon: Inbox, gate: 'website.enquiries' },
    { title: 'Careers', href: '/app-splash/careers', icon: BriefcaseBusiness, gate: 'website.careers' },
    { title: 'Blog posts', href: '/app-splash/posts', icon: Newspaper, gate: 'content.blogs' },
    { title: 'Categories', href: '/app-splash/categories', icon: FolderTree, gate: 'content.categories' },
    { title: 'Tags', href: '/app-splash/tags', icon: Tags, gate: 'content.tags' },
    { title: 'Announcements', href: '/app-splash/announcements', icon: Megaphone, gate: 'content.announcements' },
    { title: 'Image library', href: '/app-splash/images', icon: Images, gate: 'content.image-library' },
    { title: 'Video library', href: '/app-splash/videos', icon: Video, gate: 'content.video-library' },
    { title: 'Contact locations', href: '/app-splash/contact-locations', icon: MapPin, gate: 'config.site' },
    { title: 'Currencies', href: '/app-splash/currencies', icon: Coins, gate: 'config.currencies' },
    { title: 'File storage', href: '/app-splash/file-storage', icon: Cloud, gate: 'config.file-storage' },
    { title: 'Email settings', href: '/app-splash/email-delivery', icon: Send, gate: 'config.email-settings' },
    {
        title: 'Notification types',
        href: '/app-splash/notification-types',
        icon: BellRing,
        gate: 'config.notification-types',
    },
    { title: 'Branding', href: '/app-splash/branding', icon: Palette, gate: 'config.site' },
    { title: 'Brand colour', href: '/app-splash/brand-colour', icon: Paintbrush, gate: 'config.brand-colour' },
    { title: 'Site settings', href: '/app-splash/settings', icon: Settings, gate: 'config.site' },
    { title: 'Raw configuration', href: '/app-splash/settings/raw', icon: Braces, gate: 'config.json', level: 'full' },
];

const memberNavigation: NavItem[] = [
    { title: 'Dashboard', href: '/app', icon: LayoutGrid },
    { title: 'Transactions', href: '/app/transactions', icon: Receipt },
    { title: 'Subscription', href: '/app/subscriptions', icon: Sparkles },
    { title: 'Image library', href: '/app/images', icon: Images },
    { title: 'Video library', href: '/app/videos', icon: Video },
    { title: 'Profile', href: '/app/profile', icon: UserIcon },
    { title: 'Security', href: '/app/security', icon: KeyRound },
    { title: 'Notifications', href: '/app/notification-preferences', icon: Bell },
];

/** The sidebar lists what this account's gates reach. Hiding is a courtesy; each route checks again. */
function visible(items: NavItem[], gates: GateMap) {
    return items.filter((item) => !item.gate || covers(gates[item.gate], item.level ?? 'view'));
}

/** Where the current account's workspace lives: `/app-splash` for admins, `/app` for members. */
export function useWorkspacePrefix() {
    const { auth } = usePage<SharedProps>().props;

    return auth.user?.user_type === 'admin' ? '/app-splash' : '/app';
}

export default function WorkspaceLayout({ title, children }: { title: string; children: ReactNode }) {
    const { auth, name, impersonating, accountDeletion, dataExport, outstandingPolicies } =
        usePage<SharedProps>().props;
    const { url } = usePage();
    const [open, setOpen] = useState(false);
    const prefix = useWorkspacePrefix();
    const isAdmin = auth.user?.user_type === 'admin';
    const memberItems = [
        ...memberNavigation,
        ...(dataExport && !impersonating
            ? [{ title: 'Download my data', href: '/app/data-export', icon: Download }]
            : []),
        ...(accountDeletion ? [{ title: 'Delete account', href: '/app/delete-account', icon: Trash2 }] : []),
    ];
    const items = visible(isAdmin ? adminNavigation : memberItems, auth.gates);

    const isCurrent = (href: string) => (href === prefix ? url === href || url === `${href}/` : url.startsWith(href));

    return (
        <div className="flex min-h-svh bg-background">
            <Head title={title} />

            <aside
                className={cn(
                    'fixed inset-y-0 left-0 z-40 flex w-64 flex-col border-r bg-sidebar text-sidebar-foreground transition-transform md:static md:translate-x-0',
                    open ? 'translate-x-0' : '-translate-x-full',
                )}
            >
                <div className="flex h-14 items-center gap-2 border-b px-4">
                    <Link href={prefix} className="font-semibold tracking-tight">
                        {name}
                    </Link>
                    {isAdmin && <span className="rounded bg-primary/10 px-1.5 py-0.5 text-xs text-primary">Admin</span>}
                    <div className="ml-auto hidden md:block">
                        <NotificationBell />
                    </div>
                </div>

                <nav className="flex flex-1 flex-col gap-1 p-3">
                    {items.map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            prefetch
                            onClick={() => setOpen(false)}
                            className={cn(
                                'flex items-center gap-3 rounded-md px-3 py-2 text-sm transition-colors hover:bg-sidebar-accent',
                                isCurrent(item.href) && 'bg-sidebar-accent font-medium',
                            )}
                        >
                            <item.icon className="size-4" />
                            {item.title}
                        </Link>
                    ))}
                </nav>

                <div className="border-t p-3">
                    <DropdownMenu>
                        <DropdownMenuTrigger className="flex w-full items-center gap-3 rounded-md px-2 py-2 text-left text-sm hover:bg-sidebar-accent">
                            <span className="flex size-8 items-center justify-center rounded-full bg-primary/15 font-medium text-primary">
                                {auth.user?.name.charAt(0).toUpperCase()}
                            </span>
                            <span className="grid flex-1 leading-tight">
                                <span className="truncate font-medium">{auth.user?.name}</span>
                                <span className="truncate text-xs text-muted-foreground">{auth.user?.email}</span>
                            </span>
                            <ChevronsUpDown className="size-4 text-muted-foreground" />
                        </DropdownMenuTrigger>
                        <DropdownMenuContent side="top" align="start" className="w-56">
                            <DropdownMenuLabel>{auth.user?.name}</DropdownMenuLabel>
                            <DropdownMenuSeparator />
                            <DropdownMenuItem onSelect={() => router.visit(`${prefix}/profile`)}>
                                <UserIcon /> Profile
                            </DropdownMenuItem>
                            <DropdownMenuItem onSelect={() => router.visit(`${prefix}/security`)}>
                                <KeyRound /> Security
                            </DropdownMenuItem>
                            <DropdownMenuSeparator />
                            <DropdownMenuItem onSelect={() => router.post('/logout')}>
                                <LogOut /> Sign out
                            </DropdownMenuItem>
                        </DropdownMenuContent>
                    </DropdownMenu>
                </div>
            </aside>

            {open && <div className="fixed inset-0 z-30 bg-black/40 md:hidden" onClick={() => setOpen(false)} />}

            <div className="flex min-w-0 flex-1 flex-col">
                <header className="flex h-14 items-center gap-2 border-b px-4 md:hidden">
                    <Button variant="ghost" size="icon" onClick={() => setOpen(true)} aria-label="Open navigation">
                        <Menu />
                    </Button>
                    <span className="font-medium">{title}</span>
                    <div className="ml-auto">
                        <NotificationBell />
                    </div>
                </header>

                {impersonating && (
                    <div className="flex flex-wrap items-center justify-between gap-3 border-b bg-amber-100 px-4 py-2 text-sm text-amber-950 dark:bg-amber-950 dark:text-amber-100">
                        <span className="flex items-center gap-2">
                            <Eye className="size-4" />
                            Viewing the site as <strong>{auth.user?.name}</strong>. Account changes are closed;{' '}
                            {impersonating.minutesRemaining} min left.
                        </span>
                        <Button size="sm" variant="outline" onClick={() => router.delete('/impersonation')}>
                            Return to my account
                        </Button>
                    </div>
                )}

                <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-6 p-4 md:p-8">
                    <StatusBanner />
                    {auth.user?.status === 'pending_deletion' && !isAdmin && (
                        <div
                            role="alert"
                            className="rounded-md border border-destructive/30 bg-destructive/10 px-4 py-3 text-sm"
                        >
                            Your account is scheduled for deletion.{' '}
                            <Link href="/app/delete-account" className="font-medium underline underline-offset-4">
                                Keep my account
                            </Link>
                        </div>
                    )}
                    {outstandingPolicies.length > 0 && <OutstandingPolicies policies={outstandingPolicies} />}
                    {children}
                </main>
            </div>
        </div>
    );
}

/** Shown after a new version is published, until the member accepts what is now in force. */
function OutstandingPolicies({ policies }: { policies: SharedProps['outstandingPolicies'] }) {
    const [processing, setProcessing] = useState(false);

    return (
        <div
            role="alert"
            className="flex flex-wrap items-center justify-between gap-3 rounded-md border bg-muted/50 px-4 py-3 text-sm"
        >
            <span>
                We've updated our{' '}
                {policies.map((policy, index) => (
                    <span key={policy.href}>
                        <a
                            href={policy.href}
                            target="_blank"
                            rel="noopener noreferrer"
                            className="font-medium underline underline-offset-4"
                        >
                            {policy.title}
                        </a>
                        {index < policies.length - 2 ? ', ' : index === policies.length - 2 ? ' and ' : ''}
                    </span>
                ))}
                . Please read and accept {policies.length === 1 ? 'it' : 'them'} to carry on.
            </span>
            <Button
                size="sm"
                disabled={processing}
                onClick={() =>
                    router.post(
                        '/app/consents',
                        {},
                        {
                            preserveScroll: true,
                            onStart: () => setProcessing(true),
                            onFinish: () => setProcessing(false),
                        },
                    )
                }
            >
                I accept
            </Button>
        </div>
    );
}
