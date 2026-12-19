import { usePage } from '@inertiajs/react';

import type { Currency, SharedProps } from '@/types';

const RATE_SCALE = 100_000_000;

/**
 * The ledger stores minor units of the default currency; this only converts for display, so a
 * rounding here never touches a balance.
 */
export function formatMoney(minor: number, currency: Currency, options: { signed?: boolean } = {}) {
    const major = ((minor / 100) * currency.rate) / RATE_SCALE;
    const digits = Math.abs(major).toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    const amount = currency.symbolPosition === 'after' ? `${digits} ${currency.symbol}` : `${currency.symbol}${digits}`;
    const sign = major < 0 ? '−' : options.signed && major > 0 ? '+' : '';

    return `${sign}${amount}`;
}

export function useMoney() {
    const { currency } = usePage<SharedProps>().props;

    return (minor: number, options?: { signed?: boolean }) => formatMoney(minor, currency, options);
}
