//! A listing as a printable PDF: a heading, the date and the rows under repeated column headings,
//! on landscape A4.
//!
//! Set in Helvetica, one of the fonts every PDF reader carries, so nothing is embedded and no
//! binary has to be installed. Its encoding covers Latin-1; anything outside it prints as `?`,
//! which is why CSV and XLSX stay the exports for data, and this one is for reading.

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};

const PAGE: (f32, f32) = (842.0, 595.0);
const MARGIN: f32 = 36.0;
const TEXT: f32 = 8.0;
const ROW: f32 = 15.0;
const PADDING: f32 = 4.0;
const WIDEST_COLUMN: f32 = 240.0;

const REGULAR: Name = Name(b"F1");
const BOLD: Name = Name(b"F2");

pub fn render(title: &str, subtitle: &str, headings: &[&str], rows: &[Vec<String>]) -> Vec<u8> {
    let widths = column_widths(headings, rows);
    let top = PAGE.1 - MARGIN - 44.0;
    let per_page = (((top - MARGIN - 20.0) / ROW).floor() as usize - 1).max(1);
    let pages: Vec<&[Vec<String>]> = match rows.is_empty() {
        true => vec![&[]],
        false => rows.chunks(per_page).collect(),
    };

    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let (regular, bold) = (Ref::new(3), Ref::new(4));
    let page_ids: Vec<Ref> = (0..pages.len()).map(|index| Ref::new(5 + 2 * index as i32)).collect();

    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).kids(page_ids.iter().copied()).count(pages.len() as i32);
    for (font, base) in [(regular, &b"Helvetica"[..]), (bold, &b"Helvetica-Bold"[..])] {
        pdf.type1_font(font)
            .base_font(Name(base))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
    }

    for (index, chunk) in pages.iter().enumerate() {
        let (page_id, content_id) = (page_ids[index], Ref::new(page_ids[index].get() + 1));
        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, PAGE.0, PAGE.1));
        page.parent(tree);
        page.contents(content_id);
        page.resources().fonts().pair(REGULAR, regular).pair(BOLD, bold);
        page.finish();

        let mut content = Content::new();
        text(&mut content, BOLD, 15.0, MARGIN, PAGE.1 - MARGIN - 12.0, title);
        text(&mut content, REGULAR, 9.0, MARGIN, PAGE.1 - MARGIN - 28.0, subtitle);

        let mut y = top;
        content.set_fill_gray(0.93);
        content.rect(MARGIN, y - ROW + 4.0, widths.iter().sum(), ROW);
        content.fill_nonzero();
        content.set_fill_gray(0.0);
        let headings: Vec<String> = headings.iter().map(|heading| (*heading).to_owned()).collect();
        line(&mut content, BOLD, &widths, y, &headings);

        content.set_stroke_gray(0.85);
        content.set_line_width(0.5);
        for row in chunk.iter() {
            y -= ROW;
            line(&mut content, REGULAR, &widths, y, row);
            content.move_to(MARGIN, y - ROW + 4.0);
            content.line_to(MARGIN + widths.iter().sum::<f32>(), y - ROW + 4.0);
            content.stroke();
        }
        if rows.is_empty() {
            text(
                &mut content,
                REGULAR,
                TEXT,
                MARGIN + PADDING,
                y - ROW,
                "Nothing matched.",
            );
        }

        let footer = format!("Page {} of {}", index + 1, pages.len());
        text(
            &mut content,
            REGULAR,
            TEXT,
            PAGE.0 - MARGIN - measure(&footer, TEXT),
            MARGIN - 12.0,
            &footer,
        );

        pdf.stream(content_id, &content.finish());
    }

    pdf.finish()
}

/// Each column as wide as its widest cell, up to a cap, then scaled together to the page.
fn column_widths(headings: &[&str], rows: &[Vec<String>]) -> Vec<f32> {
    let natural: Vec<f32> = headings
        .iter()
        .enumerate()
        .map(|(index, heading)| {
            rows.iter()
                .filter_map(|row| row.get(index))
                .map(|cell| measure(cell, TEXT))
                .fold(measure(heading, TEXT) * 1.1, f32::max)
                .min(WIDEST_COLUMN)
                + 2.0 * PADDING
        })
        .collect();
    let available = PAGE.0 - 2.0 * MARGIN;
    let total: f32 = natural.iter().sum();

    natural
        .into_iter()
        .map(|width| width * available / total.max(1.0))
        .collect()
}

fn line(content: &mut Content, font: Name, widths: &[f32], y: f32, cells: &[String]) {
    let mut x = MARGIN;
    for (width, cell) in widths.iter().zip(cells) {
        text(
            content,
            font,
            TEXT,
            x + PADDING,
            y - ROW + 8.0,
            &fit(cell, width - 2.0 * PADDING),
        );
        x += width;
    }
}

fn text(content: &mut Content, font: Name, size: f32, x: f32, y: f32, value: &str) {
    content.begin_text();
    content.set_font(font, size);
    content.next_line(x, y);
    content.show(Str(&encode(value)));
    content.end_text();
}

/// Cut a cell to its column, ending in "..." when something was cut.
fn fit(value: &str, width: f32) -> String {
    let value: String = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if measure(&value, TEXT) <= width {
        return value;
    }
    let mut cut = String::new();
    for character in value.chars() {
        if measure(&format!("{cut}{character}..."), TEXT) > width {
            break;
        }
        cut.push(character);
    }

    format!("{}...", cut.trim_end())
}

/// WinAnsi bytes: Latin-1 passes through, anything else is a question mark.
fn encode(value: &str) -> Vec<u8> {
    value
        .chars()
        .map(|character| match character as u32 {
            code @ (0x20..=0x7e | 0xa0..=0xff) => code as u8,
            _ => b'?',
        })
        .collect()
}

fn measure(value: &str, size: f32) -> f32 {
    value.chars().map(glyph_width).sum::<u32>() as f32 * size / 1000.0
}

/// Helvetica's advance widths for printable ASCII, from its font metrics; the rest of Latin-1
/// is taken at a typical letter width, which only ever makes a column a little generous.
fn glyph_width(character: char) -> u32 {
    const ASCII: [u16; 95] = [
        278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556,
        556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667,
        556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556,
        556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722,
        500, 500, 500, 334, 260, 334, 584,
    ];

    match character as u32 {
        code @ 0x20..=0x7e => ASCII[(code - 0x20) as usize] as u32,
        _ => 556,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_cells_are_cut_to_their_column() {
        let cut = fit("A rather long description that cannot fit", 60.0);
        assert!(cut.ends_with("..."));
        assert!(measure(&cut, TEXT) <= 60.0);
        assert_eq!(fit("Short", 60.0), "Short");
    }

    #[test]
    fn text_outside_latin_1_prints_as_a_question_mark() {
        assert_eq!(encode("Café ₦5"), b"Caf\xe9 ?5");
    }

    #[test]
    fn a_long_listing_runs_over_several_pages() {
        let rows: Vec<Vec<String>> = (0..100).map(|n| vec![format!("Row {n}"), "x".into()]).collect();
        let pdf = render("Members", "Today", &["Name", "Other"], &rows);
        assert!(pdf.starts_with(b"%PDF"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 4") || text.contains("/Count 3"));
    }
}
