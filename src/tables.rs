//! The machinery behind every admin listing. A listing declares its columns once, and the
//! header, the column manager, the sort and the export all read that one declaration.
//!
//! What can leave in an export is what the account can already see: the route's gate decides
//! whether it may export at all, and the declared columns decide what the file can hold.

mod pdf;

use laravel::db::{Builder, col};
use laravel::http::Download;
use laravel::model::Model;
use laravel::prelude::*;
use laravel::time::civil::Date;
use rust_xlsxwriter::Workbook;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::models::{ActivityAction, ActivityLog, User};

/// One column of a listing. The key is the column on the query, so only a real column may sort.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    pub key: &'static str,
    pub label: &'static str,
    pub sortable: bool,
    /// The column that says which row this is; the manager can't hide it.
    pub locked: bool,
    pub exportable: bool,
}

impl Column {
    pub const fn new(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            sortable: false,
            locked: false,
            exportable: true,
        }
    }

    pub const fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    pub const fn locked(mut self) -> Self {
        self.locked = true;
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Asc,
    #[default]
    Desc,
}

/// The listing state every table reads from the query string, beside its own filters.
#[laravel::query]
#[derive(Clone, Serialize)]
pub struct TableState {
    #[validate(max_length(50))]
    pub sort: Option<String>,
    pub direction: Option<Direction>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

/// Which rows an action covers: the ticked ones, or everything the filters match less the
/// ones unticked since. Read from the query string so a download can be a plain link.
#[laravel::query]
#[derive(Clone)]
pub struct Selection {
    #[default]
    pub all: bool,
    /// Comma-separated ids, so a long selection stays one parameter...
    #[default]
    pub ids: String,
    #[default]
    pub excluded: String,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        !self.all && ids(&self.ids).is_empty()
    }

    /// The rows a bulk action works on. Unlike `apply`, nothing selected is refused: a delete
    /// that read an empty selection as "everything" would empty the listing.
    pub fn targets<M: Model>(&self, query: Builder<M>) -> laravel::Result<Builder<M>> {
        laravel::abort_if(self.is_empty(), 422)?;

        Ok(self.apply(query))
    }

    /// Narrow a listing's query to the selection. Nothing selected means the whole listing.
    pub fn apply<M: Model>(&self, query: Builder<M>) -> Builder<M> {
        match self.all {
            true => match ids(&self.excluded) {
                excluded if excluded.is_empty() => query,
                excluded => query.filter(col("id").is_not_in(excluded)),
            },
            false => match ids(&self.ids) {
                selected if selected.is_empty() => query,
                selected => query.filter(col("id").is_in(selected)),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    #[default]
    Csv,
    Xlsx,
    /// For reading and printing rather than for data: see `pdf`.
    Pdf,
}

/// What the export dialog sends: a format and the columns, in the order they were ticked.
#[laravel::query]
pub struct ExportOptions {
    #[default]
    pub format: ExportFormat,
    #[default]
    #[validate(max_length(1000))]
    pub columns: String,
}

pub struct Table {
    key: &'static str,
    columns: &'static [Column],
    state: TableState,
    hidden: Vec<String>,
    date_column: &'static str,
}

impl Table {
    pub fn new(key: &'static str, columns: &'static [Column], state: TableState, user: &User) -> Self {
        Self {
            key,
            columns,
            state,
            hidden: user.hidden_columns(key),
            date_column: "created_at",
        }
    }

    pub fn date_column(mut self, column: &'static str) -> Self {
        self.date_column = column;
        self
    }

    /// The date range, then the sort when it names a sortable column, else the fallback order.
    pub fn apply<M: Model>(&self, mut query: Builder<M>, fallback: &'static str) -> Builder<M> {
        if let Some(from) = self.state.from.and_then(start_of) {
            query = query.filter(col(self.date_column).ge(from));
        }

        // Up to and including the last day...
        if let Some(to) = self.state.to.and_then(|to| to.tomorrow().ok()).and_then(start_of) {
            query = query.filter(col(self.date_column).lt(to));
        }

        let sort = self.sort_column().unwrap_or(fallback);

        match self.sort_column().map(|_| self.state.direction.unwrap_or_default()) {
            Some(Direction::Asc) => query.order_by(col(sort).asc()),
            Some(Direction::Desc) | None => query.order_by(col(sort).desc()),
        }
        .order_by(col("id").desc())
    }

    pub fn props(&self) -> Value {
        let columns: Vec<Value> = self
            .columns
            .iter()
            .map(|column| {
                json!({
                    "key": column.key,
                    "label": column.label,
                    "sortable": column.sortable,
                    "locked": column.locked,
                    "exportable": column.exportable,
                    "visible": column.locked || !self.hidden.iter().any(|hidden| hidden == column.key),
                })
            })
            .collect();

        json!({
            "key": self.key,
            "columns": columns,
            "sort": self.sort_column(),
            "direction": self.state.direction.unwrap_or_default(),
            "from": self.state.from,
            "to": self.state.to,
        })
    }

    /// The columns an export holds: the ones asked for that may be exported, or the visible
    /// ones when none were named.
    pub fn export_columns(&self, options: &ExportOptions) -> Vec<Column> {
        let requested: Vec<&str> = options
            .columns
            .split(',')
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .collect();

        match requested.is_empty() {
            true => self
                .columns
                .iter()
                .filter(|column| {
                    column.exportable && (column.locked || !self.hidden.iter().any(|hidden| hidden == column.key))
                })
                .copied()
                .collect(),
            false => requested
                .iter()
                .filter_map(|key| {
                    self.columns
                        .iter()
                        .find(|column| column.key == *key && column.exportable)
                })
                .copied()
                .collect(),
        }
    }

    fn sort_column(&self) -> Option<&'static str> {
        let sort = self.state.sort.as_deref()?;

        self.columns
            .iter()
            .find(|column| column.sortable && column.key == sort)
            .map(|column| column.key)
    }
}

/// Log the export, then write the rows as a file named after the listing and today's date.
pub async fn export(
    admin: &User,
    request: &Request,
    subject: &str,
    columns: &[Column],
    rows: Vec<Vec<String>>,
    format: ExportFormat,
) -> laravel::Result<Download> {
    laravel::abort_if(columns.is_empty(), 422)?;

    let extension = match format {
        ExportFormat::Csv => "csv",
        ExportFormat::Xlsx => "xlsx",
        ExportFormat::Pdf => "pdf",
    };

    ActivityLog::entry(
        ActivityAction::Export,
        format!("Exported {} {subject} as {}.", rows.len(), extension.to_uppercase()),
    )
    .by(admin)
    .from(request)
    .save()
    .await?;

    let filename = format!("{}-{}.{extension}", subject.replace(' ', "-"), laravel::time::today());

    Ok(match format {
        ExportFormat::Csv => Download::new(filename, csv(columns, &rows)),
        ExportFormat::Xlsx => Download::new(filename, xlsx(columns, &rows)?),
        ExportFormat::Pdf => {
            let headings: Vec<&str> = columns.iter().map(|column| column.label).collect();
            let title = subject.upper_first();
            let subtitle = format!(
                "{} row(s), exported {}",
                rows.len(),
                laravel::now().format("%Y-%m-%d %H:%M")
            );
            Download::new(filename, pdf::render(&title, &subtitle, &headings, &rows))
        }
    })
}

/// An optional timestamp as export text, blank when it's missing.
pub fn date(value: Option<laravel::time::Timestamp>) -> String {
    value
        .map(|at| at.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

fn csv(columns: &[Column], rows: &[Vec<String>]) -> String {
    let header = columns.iter().map(|column| column.label.to_owned());

    std::iter::once(header.map(|label| csv_field(&label)).collect::<Vec<_>>().join(","))
        .chain(
            rows.iter()
                .map(|row| row.iter().map(|value| csv_field(value)).collect::<Vec<_>>().join(",")),
        )
        .map(|line| line + "\r\n")
        .collect()
}

/// Quote where needed, and defuse a value a spreadsheet would run as a formula...
fn csv_field(value: &str) -> String {
    let value = match value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        true => format!("'{value}"),
        false => value.to_owned(),
    };

    match value.contains([',', '"', '\n', '\r']) {
        true => format!("\"{}\"", value.replace('"', "\"\"")),
        false => value,
    }
}

fn xlsx(columns: &[Column], rows: &[Vec<String>]) -> laravel::Result<Vec<u8>> {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    let failure = |error: rust_xlsxwriter::XlsxError| laravel::Error::msg(error.to_string());

    for (index, column) in columns.iter().enumerate() {
        sheet.write_string(0, index as u16, column.label).map_err(failure)?;
    }

    for (row_index, row) in rows.iter().enumerate() {
        for (index, value) in row.iter().enumerate() {
            sheet
                .write_string(row_index as u32 + 1, index as u16, value)
                .map_err(failure)?;
        }
    }

    workbook.save_to_buffer().map_err(failure)
}

fn start_of(date: Date) -> Option<laravel::time::Timestamp> {
    date.at(0, 0, 0, 0).in_tz("UTC").ok().map(|zoned| zoned.timestamp())
}

fn ids(list: &str) -> Vec<u64> {
    list.split(',').filter_map(|id| id.trim().parse().ok()).collect()
}
