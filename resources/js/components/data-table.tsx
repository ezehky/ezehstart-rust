import { router } from '@inertiajs/react';
import { ArrowDown, ArrowUp, ArrowUpDown, Columns3, Download, Trash2, X } from 'lucide-react';
import { useEffect, useMemo, useState, type ReactNode } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { Pagination } from '@/components/pagination';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { cn } from '@/lib/utils';
import type { Paginated } from '@/types';

export interface TableColumn {
    key: string;
    label: string;
    sortable: boolean;
    locked: boolean;
    exportable: boolean;
    visible: boolean;
}

/** What the server's `Table::props()` sends: the declared columns and the listing state. */
export interface TableState {
    key: string;
    columns: TableColumn[];
    sort: string | null;
    direction: 'asc' | 'desc';
    from: string | null;
    to: string | null;
}

export interface ActiveFilter {
    key: string;
    label: string;
    value: string;
}

type Params = Record<string, string | number | null | undefined>;

interface Props<T extends { id: number }> {
    table: TableState;
    page: Paginated<T>;
    url: string;
    /** The listing's own filters, carried along with every sort, page and export. */
    filters: Params;
    subject: string;
    toolbar?: ReactNode;
    activeFilters?: ActiveFilter[];
    dateLabel?: string;
    empty: string;
    cell: (row: T, key: string) => ReactNode;
    /**
     * Offer deleting the selection, confirmed first. The server re-reads the same filters and
     * selection, and still applies each row's own rules; pass it only to an account with full access.
     */
    bulkDelete?: { consequence: ReactNode };
}

/** Drop the blanks so the URL only says what's actually set. */
function clean(params: Params) {
    return Object.fromEntries(
        Object.entries(params).filter(([, value]) => value !== null && value !== undefined && value !== ''),
    ) as Record<string, string | number>;
}

/** Navigate the listing with these filters and the current table state, back to page one. */
export function visitListing(
    url: string,
    filters: Params,
    table: Pick<TableState, 'sort' | 'direction' | 'from' | 'to'>,
) {
    router.get(
        url,
        clean({
            ...filters,
            sort: table.sort,
            direction: table.sort ? table.direction : null,
            from: table.from,
            to: table.to,
        }),
        { preserveState: true, preserveScroll: true },
    );
}

export function DataTable<T extends { id: number }>({
    table,
    page,
    url,
    filters,
    subject,
    toolbar,
    activeFilters = [],
    dateLabel = 'Date',
    empty,
    cell,
    bulkDelete,
}: Props<T>) {
    const [selected, setSelected] = useState<Set<number>>(new Set());
    const [allMatching, setAllMatching] = useState(false);
    const [excluded, setExcluded] = useState<Set<number>>(new Set());

    const columns = table.columns.filter((column) => column.visible);
    const pageIds = page.data.map((row) => row.id);
    const isSelected = (id: number) => (allMatching ? !excluded.has(id) : selected.has(id));
    const pageSelected = pageIds.length > 0 && pageIds.every(isSelected);
    const selectedCount = allMatching ? Math.max(page.total - excluded.size, 0) : selected.size;

    const filterKey = JSON.stringify([filters, table.from, table.to]);

    // A selection describes the rows a filter matched; once the filter changes it means nothing...
    useEffect(() => clearSelection(), [filterKey]);

    function clearSelection() {
        setSelected(new Set());
        setAllMatching(false);
        setExcluded(new Set());
    }

    function toggleRow(id: number, checked: boolean) {
        const update = (set: Set<number>, add: boolean) => {
            const next = new Set(set);
            if (add) next.add(id);
            else next.delete(id);
            return next;
        };

        if (allMatching) {
            setExcluded(update(excluded, !checked));
        } else {
            setSelected(update(selected, checked));
        }
    }

    function togglePage(checked: boolean) {
        const update = (set: Set<number>, add: boolean) => {
            const next = new Set(set);
            pageIds.forEach((id) => (add ? next.add(id) : next.delete(id)));
            return next;
        };

        if (allMatching) {
            setExcluded(update(excluded, !checked));
        } else {
            setSelected(update(selected, checked));
        }
    }

    function sortBy(column: TableColumn) {
        const direction = table.sort === column.key && table.direction === 'asc' ? 'desc' : 'asc';

        visitListing(url, filters, { ...table, sort: column.key, direction });
    }

    function setRange(from: string | null, to: string | null) {
        visitListing(url, filters, { ...table, from, to });
    }

    function toggleColumn(column: TableColumn) {
        const hidden = table.columns
            .filter((other) => !other.locked && (other.key === column.key ? other.visible : !other.visible))
            .map((other) => other.key);

        router.put(
            `/app-splash/tables/${table.key}/columns`,
            { hidden },
            { preserveScroll: true, preserveState: true },
        );
    }

    const listingQuery = (extra: Params) =>
        new URLSearchParams(
            Object.entries(
                clean({
                    ...filters,
                    sort: table.sort,
                    direction: table.sort ? table.direction : null,
                    from: table.from,
                    to: table.to,
                    ...selection,
                    ...extra,
                }),
            ).map(([key, value]) => [key, String(value)]),
        ).toString();

    const selection = useMemo(
        () =>
            allMatching
                ? { all: 1, excluded: [...excluded].join(',') }
                : selected.size > 0
                  ? { ids: [...selected].join(',') }
                  : {},
        [allMatching, excluded, selected],
    );

    const rangeLabel =
        table.from && table.to
            ? `${table.from} to ${table.to}`
            : table.from
              ? `From ${table.from}`
              : table.to
                ? `Up to ${table.to}`
                : null;

    const chips = rangeLabel
        ? [...activeFilters, { key: 'date-range', label: dateLabel, value: rangeLabel }]
        : activeFilters;

    return (
        <div className="grid gap-4">
            <div className="flex flex-wrap items-end gap-2">
                {toolbar}

                <div className="flex items-center gap-1">
                    <Input
                        type="date"
                        aria-label={`${dateLabel} from`}
                        value={table.from ?? ''}
                        onChange={(event) => setRange(event.target.value || null, table.to)}
                        className="w-40"
                    />
                    <span className="text-muted-foreground">–</span>
                    <Input
                        type="date"
                        aria-label={`${dateLabel} to`}
                        value={table.to ?? ''}
                        onChange={(event) => setRange(table.from, event.target.value || null)}
                        className="w-40"
                    />
                </div>

                <div className="ml-auto flex gap-2">
                    <DropdownMenu>
                        <DropdownMenuTrigger asChild>
                            <Button variant="outline" size="sm">
                                <Columns3 /> Columns
                            </Button>
                        </DropdownMenuTrigger>
                        <DropdownMenuContent align="end" className="w-52">
                            <DropdownMenuLabel>Show columns</DropdownMenuLabel>
                            <DropdownMenuSeparator />
                            {table.columns.map((column) => (
                                <DropdownMenuItem
                                    key={column.key}
                                    disabled={column.locked}
                                    onSelect={(event) => {
                                        event.preventDefault();
                                        toggleColumn(column);
                                    }}
                                >
                                    <Checkbox checked={column.visible} tabIndex={-1} aria-hidden />
                                    {column.label}
                                </DropdownMenuItem>
                            ))}
                        </DropdownMenuContent>
                    </DropdownMenu>

                    <ExportDialog
                        table={table}
                        subject={subject}
                        selectedCount={selectedCount}
                        href={(format, keys) => `${url}/export?${listingQuery({ format, columns: keys.join(',') })}`}
                    />
                </div>
            </div>

            {chips.length > 0 && (
                <div className="flex flex-wrap items-center gap-2 text-sm">
                    {chips.map((chip) => (
                        <button
                            key={chip.key}
                            type="button"
                            onClick={() =>
                                chip.key === 'date-range'
                                    ? setRange(null, null)
                                    : visitListing(url, { ...filters, [chip.key]: null }, table)
                            }
                            className="flex items-center gap-1 rounded-full border px-3 py-1 hover:bg-accent"
                        >
                            <span className="text-muted-foreground">{chip.label}:</span> {chip.value}
                            <X className="size-3" />
                        </button>
                    ))}
                    <Button
                        variant="link"
                        size="sm"
                        onClick={() =>
                            visitListing(url, Object.fromEntries(Object.keys(filters).map((key) => [key, null])), {
                                ...table,
                                from: null,
                                to: null,
                            })
                        }
                    >
                        Clear all
                    </Button>
                </div>
            )}

            {selectedCount > 0 && (
                <div className="flex flex-wrap items-center gap-3 rounded-md border bg-muted/50 px-4 py-2 text-sm">
                    <span className="font-medium">
                        {selectedCount.toLocaleString()} {subject} selected
                    </span>
                    {pageSelected && !allMatching && page.total > selectedCount && (
                        <Button
                            variant="link"
                            size="sm"
                            className="px-0"
                            onClick={() => {
                                setAllMatching(true);
                                setExcluded(new Set());
                            }}
                        >
                            Select all {page.total.toLocaleString()} matching
                        </Button>
                    )}
                    <Button variant="link" size="sm" className="ml-auto px-0" onClick={clearSelection}>
                        Clear selection
                    </Button>
                    {bulkDelete && (
                        <ConfirmDialog
                            trigger={
                                <Button size="sm" variant="destructive">
                                    <Trash2 /> Delete
                                </Button>
                            }
                            title={`Delete ${selectedCount.toLocaleString()} ${subject}?`}
                            consequence={bulkDelete.consequence}
                            confirmLabel="Delete"
                            href={`${url}/selection?${listingQuery({})}`}
                            onSuccess={clearSelection}
                        />
                    )}
                </div>
            )}

            <Card className="py-0">
                <CardContent className="overflow-x-auto px-0">
                    <table className="w-full text-sm">
                        <thead className="border-b text-left text-muted-foreground">
                            <tr>
                                <th className="w-10 px-4 py-3">
                                    <Checkbox
                                        aria-label="Select this page"
                                        checked={pageSelected}
                                        onCheckedChange={(checked) => togglePage(checked === true)}
                                    />
                                </th>
                                {columns.map((column) => (
                                    <th key={column.key} className="px-4 py-3 font-medium whitespace-nowrap">
                                        {column.sortable ? (
                                            <button
                                                type="button"
                                                onClick={() => sortBy(column)}
                                                className="flex items-center gap-1 hover:text-foreground"
                                            >
                                                {column.label}
                                                {table.sort === column.key ? (
                                                    table.direction === 'asc' ? (
                                                        <ArrowUp className="size-3" />
                                                    ) : (
                                                        <ArrowDown className="size-3" />
                                                    )
                                                ) : (
                                                    <ArrowUpDown className="size-3 opacity-50" />
                                                )}
                                            </button>
                                        ) : (
                                            column.label
                                        )}
                                    </th>
                                ))}
                            </tr>
                        </thead>
                        <tbody className="divide-y">
                            {page.data.map((row) => (
                                <tr key={row.id} className={cn(isSelected(row.id) && 'bg-muted/40')}>
                                    <td className="px-4 py-3">
                                        <Checkbox
                                            aria-label="Select row"
                                            checked={isSelected(row.id)}
                                            onCheckedChange={(checked) => toggleRow(row.id, checked === true)}
                                        />
                                    </td>
                                    {columns.map((column) => (
                                        <td key={column.key} className="px-4 py-3">
                                            {cell(row, column.key)}
                                        </td>
                                    ))}
                                </tr>
                            ))}
                            {page.data.length === 0 && (
                                <tr>
                                    <td
                                        colSpan={columns.length + 1}
                                        className="px-4 py-8 text-center text-muted-foreground"
                                    >
                                        {empty}
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                </CardContent>
            </Card>

            <Pagination page={page} />
        </div>
    );
}

function ExportDialog({
    table,
    subject,
    selectedCount,
    href,
}: {
    table: TableState;
    subject: string;
    selectedCount: number;
    href: (format: string, columns: string[]) => string;
}) {
    const options = table.columns.filter((column) => column.exportable);
    const [open, setOpen] = useState(false);
    const [format, setFormat] = useState('csv');
    const [chosen, setChosen] = useState<string[]>([]);

    useEffect(() => {
        if (open) {
            setChosen(options.filter((column) => column.visible).map((column) => column.key));
        }
    }, [open]);

    function toggle(key: string, checked: boolean) {
        setChosen(checked ? [...chosen, key] : chosen.filter((other) => other !== key));
    }

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button variant="outline" size="sm">
                    <Download /> Export
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>Export {subject}</DialogTitle>
                    <DialogDescription>
                        {selectedCount > 0
                            ? `The ${selectedCount.toLocaleString()} selected ${subject}.`
                            : `Every ${subject.replace(/s$/, '')} the current filters match.`}
                    </DialogDescription>
                </DialogHeader>

                <div className="grid gap-5">
                    <div className="grid gap-2">
                        <span className="text-sm font-medium">Format</span>
                        <div className="flex gap-4">
                            {[
                                ['csv', 'CSV (.csv)'],
                                ['xlsx', 'Excel (.xlsx)'],
                                ['pdf', 'PDF (.pdf)'],
                            ].map(([value, label]) => (
                                <Label key={value} className="font-normal">
                                    <input
                                        type="radio"
                                        name="format"
                                        value={value}
                                        checked={format === value}
                                        onChange={() => setFormat(value)}
                                    />
                                    {label}
                                </Label>
                            ))}
                        </div>
                    </div>

                    <div className="grid gap-2">
                        <span className="text-sm font-medium">Columns</span>
                        <div className="grid grid-cols-2 gap-2">
                            {options.map((column) => (
                                <Label key={column.key} className="font-normal">
                                    <Checkbox
                                        checked={chosen.includes(column.key)}
                                        onCheckedChange={(checked) => toggle(column.key, checked === true)}
                                    />
                                    {column.label}
                                </Label>
                            ))}
                        </div>
                    </div>
                </div>

                <DialogFooter>
                    <DialogClose asChild>
                        <Button variant="outline">Cancel</Button>
                    </DialogClose>
                    <Button asChild disabled={chosen.length === 0} onClick={() => setOpen(false)}>
                        <a href={chosen.length === 0 ? undefined : href(format, chosen)} download>
                            Download
                        </a>
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}

/** A search box that applies on Enter, so typing doesn't fire a request per keystroke. */
export function SearchFilter({
    value,
    placeholder,
    onSearch,
}: {
    value: string | null;
    placeholder: string;
    onSearch: (value: string | null) => void;
}) {
    const [search, setSearch] = useState(value ?? '');

    useEffect(() => setSearch(value ?? ''), [value]);

    return (
        <form
            onSubmit={(event) => {
                event.preventDefault();
                onSearch(search.trim() || null);
            }}
        >
            <Input
                type="search"
                placeholder={placeholder}
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                className="w-64"
            />
        </form>
    );
}

export function SelectFilter({
    label,
    value,
    options,
    onChange,
}: {
    label: string;
    value: string | null;
    options: [string, string][];
    onChange: (value: string | null) => void;
}) {
    return (
        <select
            aria-label={label}
            className="h-9 rounded-md border border-input bg-transparent px-3 text-sm shadow-xs"
            value={value ?? ''}
            onChange={(event) => onChange(event.target.value || null)}
        >
            <option value="">{label}: any</option>
            {options.map(([option, optionLabel]) => (
                <option key={option} value={option}>
                    {optionLabel}
                </option>
            ))}
        </select>
    );
}
