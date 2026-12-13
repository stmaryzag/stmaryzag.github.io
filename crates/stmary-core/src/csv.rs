//! CSV / tab-separated paste parsing + UTF-8-BOM CSV export.
//!
//! Replaces the live `xlsx` import (plan §14: xlsx import → CSV + paste, the
//! transliteration dictionary ported). Supports:
//! - UTF-8 BOM stripping on input and BOM emission on export (Excel parity);
//! - delimiter sniffing: TAB (paste), comma, or semicolon (whichever dominates);
//! - RFC-4180-style quoted fields with `""` escapes and embedded newlines;
//! - CRLF/CR line endings;
//! - flexible header-column matching (the live `getVal` semantics:
//!   trimmed case-insensitive equality OR containment);
//! - `looks_like_header_row` heuristic for the paste path.

/// Strip a leading UTF-8 BOM (U+FEFF) if present.
pub fn strip_bom(input: &str) -> &str {
    input.strip_prefix('\u{FEFF}').unwrap_or(input)
}

/// Sniff the delimiter: TAB if the first non-empty line contains one,
/// else comma if present, else semicolon, else ','.
pub fn sniff_delimiter(input: &str) -> char {
    let first_line = strip_bom(input)
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    if first_line.contains('\t') {
        '\t'
    } else if first_line.contains(';') && !first_line.contains(',') {
        ';'
    } else {
        ','
    }
}

/// Parse a pasted/CSV table into rows of cells (BOM stripped, CRLF handled,
/// quoted fields respected — quotes are removed and `""` unescaped).
pub fn parse_rows(input: &str) -> Vec<Vec<String>> {
    let text = strip_bom(input);
    let delim = sniff_delimiter(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            match c {
                '"' => {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        cell.push('"');
                    } else {
                        in_quotes = false;
                    }
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    cell.push('\n');
                }
                _ => cell.push(c),
            }
        } else {
            match c {
                '"' if cell.is_empty() => in_quotes = true,
                '\n' | '\r' => {
                    // Treat CRLF/CR as one terminator; skip fully-empty lines.
                    if c == '\r' && chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    let cell_val = take_cell(&mut cell);
                    if !row.is_empty() || !cell_val.is_empty() {
                        row.push(cell_val);
                        rows.push(std::mem::take(&mut row));
                    }
                }
                ch if ch == delim => row.push(take_cell(&mut cell)),
                _ => cell.push(c),
            }
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(take_cell(&mut cell));
        rows.push(row);
    }
    rows
}

fn take_cell(cell: &mut String) -> String {
    std::mem::take(cell).trim().to_string()
}

/// Does a cell need RFC-4180 quoting on export?
fn needs_quote(s: &str, delim: char) -> bool {
    s.contains(delim)
        || s.contains('"')
        || s.contains('\n')
        || s.contains('\r')
        || s.contains(';')
        || s.contains(',')
}

/// Quote a cell for CSV export.
fn quote_cell(s: &str, delim: char) -> String {
    if needs_quote(s, delim) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Serialize rows to CSV text WITH a leading UTF-8 BOM (Excel opens Arabic
/// content correctly — parity with the live export helpers).
pub fn to_csv_bom(rows: &[Vec<String>]) -> String {
    let mut out = String::from("\u{FEFF}");
    for row in rows {
        let cells: Vec<String> = row.iter().map(|c| quote_cell(c, ',')).collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out
}

/// Serialize rows to CSV without a BOM.
pub fn to_csv(rows: &[Vec<String>]) -> String {
    to_csv_bom(rows).trim_start_matches('\u{FEFF}').to_string()
}

/// Flexible column finder — port of the live `getVal` key matching: a header
/// matches when its trimmed lowercase form EQUALS the key or CONTAINS it.
pub fn find_column(headers: &[String], keys: &[&str]) -> Option<usize> {
    for key in keys {
        let k = key.trim().to_lowercase();
        for (i, h) in headers.iter().enumerate() {
            let hh = h.trim().to_lowercase();
            if hh == k || hh.contains(&k) {
                return Some(i);
            }
        }
    }
    None
}

/// Header aliases for the deacon-import columns (excelImport.ts `getVal` keys).
pub const DEACON_IMPORT_HEADERS: [&[&str]; 8] = [
    &["الاسم الكامل", "الاسم", "اسم الشماس", "Name", "FullName"],
    &["تاريخ الميلاد", "الميلاد", "BirthDate", "Birth"],
    &[
        "رقم الشماس",
        "رقم الهاتف",
        "الموبايل",
        "الهاتف",
        "Phone",
        "Mobile",
    ],
    &[
        "رقم الاب",
        "هاتف الاب",
        "موبايل الاب",
        "تليفون الاب",
        "DadPhone",
    ],
    &[
        "رقم الام",
        "هاتف الام",
        "موبايل الام",
        "تليفون الام",
        "MomPhone",
    ],
    &["هاتف الوالدين", "رقم الوالد", "رقم الوالدة", "ParentPhone"],
    &["العنوان", "العنوان بالتفصيل", "السكن", "المحل", "Address"],
    &["الصف", "الصف الدراسي", "المرحلة", "السنة الدراسية", "Grade"],
];

/// Heuristic: does the first row look like a header row (contains any of the
/// known deacon-import header tokens or no digits at all)?
pub fn looks_like_header_row(row: &[String]) -> bool {
    if row.is_empty() {
        return false;
    }
    for aliases in DEACON_IMPORT_HEADERS.iter() {
        if find_column(row, aliases).is_some() {
            return true;
        }
    }
    // No digits anywhere + short labels ⇒ header-ish.
    row.iter().all(|c| !c.chars().any(|ch| ch.is_ascii_digit()))
        && row.iter().all(|c| c.trim().chars().count() <= 40)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_stripped_on_parse() {
        let rows = parse_rows("\u{FEFF}الاسم,الهاتف\nيوسف,0100\n");
        assert_eq!(rows[0], vec!["الاسم".to_string(), "الهاتف".to_string()]);
        assert_eq!(rows[1], vec!["يوسف".to_string(), "0100".to_string()]);
        assert_eq!(strip_bom("\u{FEFF}abc"), "abc");
        assert_eq!(strip_bom("abc"), "abc");
    }

    #[test]
    fn tab_separated_paste() {
        let paste = "الاسم الكامل\tرقم الهاتف\nيوسف فايز\t01001234567\nبيشوي\t012345";
        let rows = parse_rows(paste);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0][0], "الاسم الكامل");
        assert_eq!(rows[1][0], "يوسف فايز");
        assert_eq!(rows[1][1], "01001234567");
        assert_eq!(rows[2][0], "بيشوي");
        assert_eq!(sniff_delimiter(paste), '\t');
    }

    #[test]
    fn semicolon_and_comma_sniffing() {
        assert_eq!(sniff_delimiter("a;b;c\n1;2;3"), ';');
        assert_eq!(sniff_delimiter("a,b,c\n1,2,3"), ',');
        assert_eq!(sniff_delimiter("a b c"), ',');
    }

    #[test]
    fn quoted_fields_and_escapes() {
        let csv = "name,notes\n\"يوسف, فايز\",\"قال \"\"مرحبا\"\"\"\n";
        let rows = parse_rows(csv);
        assert_eq!(rows[1][0], "يوسف, فايز");
        assert_eq!(rows[1][1], "قال \"مرحبا\"");
        // Quoted newline stays inside the cell.
        let multi = "a,\"line1\nline2\",b\n";
        let rows2 = parse_rows(multi);
        assert_eq!(rows2.len(), 1);
        assert_eq!(rows2[0][1], "line1\nline2");
    }

    #[test]
    fn crlf_and_lone_cr_endings() {
        let rows = parse_rows("a,b\r\n1,2\r\n");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], vec!["a".to_string(), "b".to_string()]);
        // Lone CR inside quotes becomes a newline (parity with sheet_to_json).
        let lone = "x,\"a\rb\"\n";
        let rows2 = parse_rows(lone);
        assert_eq!(rows2[0][1], "a\nb");
        // Blank lines are skipped.
        let blanks = parse_rows("a,b\n\n1,2\n");
        assert_eq!(blanks.len(), 2);
    }

    #[test]
    fn cells_are_trimmed() {
        let rows = parse_rows("  يوسف ,  0100  \n");
        assert_eq!(rows[0], vec!["يوسف".to_string(), "0100".to_string()]);
    }

    #[test]
    fn csv_export_with_bom_and_quoting() {
        let rows = vec![
            vec!["الاسم".to_string(), "ملاحظات".to_string()],
            vec!["يوسف".to_string(), "شماس, مقرّب".to_string()],
            vec!["a".to_string(), "quote \"x\"".to_string()],
        ];
        let out = to_csv_bom(&rows);
        assert!(out.starts_with('\u{FEFF}'));
        assert!(out.contains("\"شماس, مقرّب\""));
        assert!(out.contains("\"quote \"\"x\"\"\""));
        let plain = to_csv(&rows);
        assert!(!plain.starts_with('\u{FEFF}'));
        assert!(plain.starts_with("الاسم"));
    }

    #[test]
    fn round_trip_export_parse() {
        let rows = vec![
            vec!["الاسم".to_string(), "الهاتف".to_string()],
            vec!["يوسف فايز".to_string(), "01001234567".to_string()],
            vec!["مينا, جورج".to_string(), "0111111111".to_string()],
        ];
        let text = to_csv_bom(&rows);
        let back = parse_rows(&text);
        assert_eq!(back, rows);
    }

    #[test]
    fn find_column_flexible_matching() {
        let headers: Vec<String> = [" الاسم الكامل ", "رقم الهاتف", "هاتف الأب"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(find_column(&headers, &["الاسم الكامل", "الاسم"]), Some(0));
        assert_eq!(find_column(&headers, &["الاسم"]), Some(0)); // containment
        assert_eq!(find_column(&headers, &["رقم الهاتف", "Phone"]), Some(1));
        assert_eq!(find_column(&headers, &["MomPhone"]), None);
    }

    #[test]
    fn header_row_heuristic() {
        assert!(looks_like_header_row(&[
            "الاسم الكامل".to_string(),
            "رقم الهاتف".to_string()
        ]));
        assert!(!looks_like_header_row(&[
            "0100".to_string(),
            "012".to_string()
        ]));
        // Arabic label row without known headers: header-ish (no digits).
        assert!(looks_like_header_row(&[
            "عنوان".to_string(),
            "بيانات".to_string()
        ]));
    }
}
