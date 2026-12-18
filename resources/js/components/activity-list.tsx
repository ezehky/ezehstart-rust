import type { User } from '@/types';

export interface ActivityLog {
    id: number;
    action: string;
    description: string;
    ip_address: string | null;
    created_at: string;
    user?: User | null;
}

export function formatAction(action: string) {
    return action.replaceAll('_', ' ').replace(/^./, (letter) => letter.toUpperCase());
}

export function formatDate(value: string) {
    return new Date(value).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}
