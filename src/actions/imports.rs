//! The import half of a listing: a CSV or XLSX goes up and the screen writes it one row at a
//! time.
//!
//! A bad row doesn't stop the run. Half a file refused because line 40 has a typo is an import
//! nobody finishes, so each row is tried on its own and the lines that failed come back named in
//! the report, which the page shows after the redirect.

use std::collections::HashMap;
use std::io::Cursor;

use calamine::{Reader, Xlsx};
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{ActivityAction, ActivityLog, User};

/// Rows past this are refused with the file rather than read: split the file instead.
pub const MAX_ROWS: usize = 2000;

#[laravel::input]
#[validate(authenticated)]
pub struct ImportFile {
    #[validate(required, extensions("csv", "txt", "xlsx"), max_kilobytes(2048))]
    pub file: UploadedFile,
}

/// One record, keyed by its header in snake case.
pub struct Row {
    pub line: usize,
    cells: HashMap<String, String>,
}

impl Row {
    /// The trimmed cell under a header, or blank when the file has no such column.
    pub fn get(&self, key: &str) -> &str {
        self.cells.get(key).map_or("", String::as_str)
    }

    /// The first of several header spellings the file used.
    pub fn first_of(&self, keys: &[&str]) -> &str {
        keys.iter()
            .map(|key| self.get(key))
            .find(|value| !value.is_empty())
            .unwrap_or("")
    }
}

#[derive(Default, Serialize)]
pub struct Report {
    imported: usize,
    unchanged: usize,
    skipped: Vec<String>,
}

impl Report {
    /// `Ok(true)` wrote a row, `Ok(false)` found it already there, and an error names the line.
    pub fn record(&mut self, line: usize, outcome: Result<bool, String>) {
        match outcome {
            Ok(true) => self.imported += 1,
            Ok(false) => self.unchanged += 1,
            Err(reason) => self.skipped.push(format!("Line {line}: {reason}")),
        }
    }

    /// Log the run and carry the report to the page after the redirect.
    pub async fn finish(self, admin: &User, request: &Request, subject: &str) -> laravel::Result<Redirect> {
        let message = format!(
            "Imported {} {subject}{}{}.",
            self.imported,
            match self.unchanged {
                0 => String::new(),
                count => format!(", {count} already there"),
            },
            match self.skipped.len() {
                0 => String::new(),
                count => format!(", {count} skipped"),
            },
        );

        ActivityLog::entry(ActivityAction::Import, message.clone())
            .by(admin)
            .from(request)
            .save()
            .await?;

        Ok(Redirect::back().with("status", message).with("importReport", self))
    }
}

/// Read the first sheet of a CSV or XLSX. Blank lines are skipped, a column with no heading keeps
/// its place as `column_{n}`, and a file without one of `required` is refused whole.
pub async fn read(file: &UploadedFile, required: &[&str]) -> laravel::Result<Vec<Row>> {
    let extension = file
        .client_name()
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default();
    let bytes = file.bytes().await?;

    let lines = match extension.as_str() {
        "xlsx" => match xlsx_lines(bytes.to_vec()) {
            Some(lines) => lines,
            None => invalid!(file => "That spreadsheet couldn't be read. Save it again as .xlsx or .csv."),
        },
        _ => match csv_lines(&bytes) {
            Some(lines) => lines,
            None => invalid!(file => "That file couldn't be read as CSV."),
        },
    };

    let mut lines = lines
        .into_iter()
        .enumerate()
        .map(|(index, cells)| (index + 1, cells))
        .filter(|(_, cells)| cells.iter().any(|cell| !cell.is_empty()));

    let Some((_, header)) = lines.next() else {
        invalid!(file => "That file has no rows in it.");
    };
    let header: Vec<String> = header
        .iter()
        .enumerate()
        .map(|(index, cell)| match cell.squish() {
            heading if heading.is_empty() => format!("column_{index}"),
            heading => heading.to_lowercase().replace([' ', '-'], "_"),
        })
        .collect();

    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|column| !header.iter().any(|heading| heading == column))
        .collect();
    if !missing.is_empty() {
        invalid!(file => format!("That file is missing a column it needs: {}.", missing.join(", ")));
    }

    let rows: Vec<Row> = lines
        .take(MAX_ROWS + 1)
        .map(|(line, cells)| Row {
            line,
            cells: header
                .iter()
                .cloned()
                .zip(cells.into_iter().chain(std::iter::repeat(String::new())))
                .collect(),
        })
        .collect();

    if rows.is_empty() {
        invalid!(file => "That file has a header but no rows under it.");
    }
    if rows.len() > MAX_ROWS {
        invalid!(file => format!("An import is limited to {MAX_ROWS} rows. Split the file and send it up in parts."));
    }

    Ok(rows)
}

fn csv_lines(bytes: &[u8]) -> Option<Vec<Vec<String>>> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());

    reader
        .records()
        .map(|record| {
            record
                .ok()
                .map(|record| record.iter().map(|cell| cell.trim().to_owned()).collect())
        })
        .collect()
}

/// Only the first sheet: a second one is a lookup table or somebody's notes.
fn xlsx_lines(bytes: Vec<u8>) -> Option<Vec<Vec<String>>> {
    let mut workbook: Xlsx<_> = calamine::open_workbook_from_rs(Cursor::new(bytes)).ok()?;
    let range = workbook.worksheet_range_at(0)?.ok()?;

    Some(
        range
            .rows()
            .map(|row| row.iter().map(|cell| cell.to_string().trim().to_owned()).collect())
            .collect(),
    )
}
