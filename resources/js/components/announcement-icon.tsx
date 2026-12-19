import {
    Bell,
    Calendar,
    Gift,
    Heart,
    Info,
    Mail,
    Megaphone,
    PartyPopper,
    Rocket,
    Sparkles,
    Star,
    Tag,
    type LucideIcon,
} from 'lucide-react';

/** By the names the server allows (`ANNOUNCEMENT_ICONS`); a new one is added in both places. */
export const announcementIcons: Record<string, LucideIcon> = {
    megaphone: Megaphone,
    gift: Gift,
    sparkles: Sparkles,
    bell: Bell,
    rocket: Rocket,
    tag: Tag,
    calendar: Calendar,
    star: Star,
    heart: Heart,
    'party-popper': PartyPopper,
    mail: Mail,
    info: Info,
};

export function AnnouncementIcon({ name, className }: { name: string; className?: string }) {
    const Icon = announcementIcons[name] ?? Megaphone;

    return <Icon className={className} />;
}
