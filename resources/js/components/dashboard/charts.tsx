import { useState } from 'react';

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { cn } from '@/lib/utils';

/** One bucket of a trend, as the server pads it: every period present, oldest first. */
export interface TrendPoint {
    period: string;
    label: string;
    short: string;
    total: number;
}

const compact = new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 });

/** Full under 10,000, compact past it. */
export function formatCount(value: number) {
    return value < 10_000 ? value.toLocaleString() : compact.format(value);
}

/**
 * A metric tile. With a trend, the figure gets a sparkline under it: a total says where
 * something stands, the line says how it got there.
 */
export function StatTile({
    label,
    value,
    note,
    trend,
    attention = false,
}: {
    label: string;
    value: string | number;
    note?: string;
    trend?: TrendPoint[];
    attention?: boolean;
}) {
    return (
        <Card className="gap-3 py-5">
            <CardHeader>
                <CardDescription className="flex items-center gap-2">
                    {attention && <span className="size-2 rounded-full bg-amber-500" aria-hidden />}
                    {label}
                </CardDescription>
                <CardTitle className="text-3xl font-semibold tabular-nums">
                    {typeof value === 'number' ? formatCount(value) : value}
                </CardTitle>
            </CardHeader>
            <CardContent className="grid gap-3">
                {trend && trend.length > 1 && <Sparkline points={trend} label={label} />}
                {note && <p className="text-xs text-muted-foreground">{note}</p>}
            </CardContent>
        </Card>
    );
}

/** A 2px line with a faint wash and a dot on the latest point; no axes, no grid. */
export function Sparkline({ points, label }: { points: TrendPoint[]; label: string }) {
    const width = 120;
    const height = 32;
    const pad = 3;
    const max = Math.max(...points.map((point) => point.total), 1);
    const x = (index: number) => (index / (points.length - 1)) * width;
    const y = (total: number) => pad + (1 - total / max) * (height - pad * 2);
    const line = points.map((point, index) => `${x(index)},${y(point.total)}`).join(' ');
    const last = points[points.length - 1];
    const summary = `${label}, ${points[0].short} to ${last.short}: ${points.map((point) => point.total).join(', ')}`;

    return (
        <div className="relative h-8 text-primary" role="img" aria-label={summary}>
            <svg viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" className="size-full overflow-visible">
                <polygon points={`0,${height} ${line} ${width},${height}`} fill="currentColor" fillOpacity={0.1} />
                <polyline
                    points={line}
                    fill="none"
                    stroke="currentColor"
                    strokeWidth={2}
                    strokeLinejoin="round"
                    strokeLinecap="round"
                    vectorEffect="non-scaling-stroke"
                />
            </svg>
            {/* Outside the stretched SVG so it stays round. */}
            <span
                className="absolute right-0 size-2 translate-x-1/2 -translate-y-1/2 rounded-full bg-current ring-2 ring-card"
                style={{ top: `${(y(last.total) / height) * 100}%` }}
                title={`${last.label}: ${last.total.toLocaleString()}`}
            />
        </div>
    );
}

/** Round tick steps (1, 2, 5 × 10ⁿ) reaching at least the largest value. */
function ticks(max: number, count = 4) {
    if (max <= 0) return [0, 1];
    const raw = max / count;
    const magnitude = 10 ** Math.floor(Math.log10(raw));
    const step = [1, 2, 5, 10].map((factor) => factor * magnitude).find((candidate) => candidate >= raw) ?? raw;
    const steps = Math.max(1, Math.ceil(max / step));
    return Array.from({ length: steps + 1 }, (_, index) => index * Math.max(1, step));
}

/** Columns over time for one series, with a tooltip per column and a table view. */
export function ColumnChart({
    title,
    description,
    points,
    valueLabel,
    empty,
}: {
    title: string;
    description: string;
    points: TrendPoint[];
    valueLabel: string;
    empty: string;
}) {
    const [hovered, setHovered] = useState<number | null>(null);
    const [asTable, setAsTable] = useState(false);
    const scale = ticks(Math.max(...points.map((point) => point.total)));
    const top = scale[scale.length - 1];
    const hasData = points.some((point) => point.total > 0);

    return (
        <Card>
            <CardHeader className="flex flex-row items-start justify-between gap-4">
                <div className="grid gap-1.5">
                    <CardTitle>{title}</CardTitle>
                    <CardDescription>{description}</CardDescription>
                </div>
                {hasData && (
                    <button
                        type="button"
                        onClick={() => setAsTable(!asTable)}
                        className="text-xs text-muted-foreground underline-offset-4 hover:underline"
                    >
                        {asTable ? 'View as chart' : 'View as table'}
                    </button>
                )}
            </CardHeader>
            <CardContent>
                {!hasData ? (
                    <div className="grid h-52 place-items-center rounded-lg border border-dashed text-sm text-muted-foreground">
                        {empty}
                    </div>
                ) : asTable ? (
                    <table className="w-full text-sm">
                        <thead>
                            <tr className="border-b text-left text-muted-foreground">
                                <th className="py-2 font-medium">Month</th>
                                <th className="py-2 text-right font-medium">{valueLabel}</th>
                            </tr>
                        </thead>
                        <tbody>
                            {points.map((point) => (
                                <tr key={point.period} className="border-b last:border-0">
                                    <td className="py-2">{point.label}</td>
                                    <td className="py-2 text-right tabular-nums">{point.total.toLocaleString()}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                ) : (
                    <div className="flex h-52 gap-2">
                        <div className="relative w-8 shrink-0 text-right text-[11px] text-muted-foreground tabular-nums">
                            <div className="absolute inset-x-0 top-0 bottom-6">
                                {scale.map((tick) => (
                                    <span
                                        key={tick}
                                        className="absolute right-0 translate-y-1/2"
                                        style={{ bottom: `${(tick / top) * 100}%` }}
                                    >
                                        {formatCount(tick)}
                                    </span>
                                ))}
                            </div>
                        </div>
                        <div className="relative flex-1">
                            <div className="absolute inset-x-0 top-0 bottom-6">
                                {scale.map((tick) => (
                                    <div
                                        key={tick}
                                        className={cn(
                                            'absolute inset-x-0 h-px',
                                            tick === 0 ? 'bg-border' : 'bg-border/60',
                                        )}
                                        style={{ bottom: `${(tick / top) * 100}%` }}
                                    />
                                ))}
                                <div className="absolute inset-0 flex">
                                    {points.map((point, index) => (
                                        <div
                                            key={point.period}
                                            className="relative flex flex-1 items-end justify-center"
                                            onMouseEnter={() => setHovered(index)}
                                            onMouseLeave={() => setHovered(null)}
                                            onFocus={() => setHovered(index)}
                                            onBlur={() => setHovered(null)}
                                            tabIndex={0}
                                            aria-label={`${point.label}: ${point.total.toLocaleString()} ${valueLabel.toLowerCase()}`}
                                        >
                                            {hovered === index && (
                                                <div className="absolute inset-y-0 inset-x-1 rounded-md bg-muted/60" />
                                            )}
                                            <div
                                                className="relative w-full max-w-6 rounded-t bg-primary"
                                                style={{ height: `${(point.total / top) * 100}%` }}
                                            />
                                            {hovered === index && (
                                                <div
                                                    className="pointer-events-none absolute z-10 rounded-md border bg-popover px-2.5 py-1.5 text-xs whitespace-nowrap text-popover-foreground shadow-md"
                                                    style={{ bottom: `calc(${(point.total / top) * 100}% + 6px)` }}
                                                >
                                                    <p className="font-medium">{point.label}</p>
                                                    <p className="text-muted-foreground">
                                                        {valueLabel}:{' '}
                                                        <span className="text-foreground tabular-nums">
                                                            {point.total.toLocaleString()}
                                                        </span>
                                                    </p>
                                                </div>
                                            )}
                                        </div>
                                    ))}
                                </div>
                            </div>
                            <div className="absolute inset-x-0 bottom-0 flex h-6 items-end">
                                {points.map((point) => (
                                    <span
                                        key={point.period}
                                        className="flex-1 text-center text-[11px] text-muted-foreground"
                                    >
                                        {point.short}
                                    </span>
                                ))}
                            </div>
                        </div>
                    </div>
                )}
            </CardContent>
        </Card>
    );
}
