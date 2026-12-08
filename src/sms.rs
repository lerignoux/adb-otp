//! A text message as seen on the phone, and the parsing of the two text formats the
//! tool consumes: `content query` rows from the device, and fixture files used by
//! tests (`otp arm --fixture FILE`, see tests/fixtures).

use crate::util;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sms {
    /// Row id on the device. Used to claim a message: one id can only ever produce one copy.
    pub id: i64,
    pub address: String,
    pub body: String,
    /// Message timestamp, epoch ms as recorded by the phone.
    pub date_ms: i64,
}

fn digits_after(hay: &str, marker: &str) -> Option<i64> {
    let p = hay.find(marker)? + marker.len();
    let rest = hay[p..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    rest[..end].parse().ok()
}

/// Right-most `, date=` whose tail is purely digits. Walking right-to-left matters:
/// a message body may itself contain the text ", date=".
fn date_field(line: &str) -> Option<(usize, i64)> {
    let mut limit = line.len();
    while let Some(rel) = line[..limit].rfind(", date=") {
        let tail = line[rel + 7..].trim();
        if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(v) = tail.parse::<i64>() {
                return Some((rel, v));
            }
        }
        limit = rel;
    }
    None
}

/// Parse the text printed by `adb shell content query --uri content://sms/`.
///
/// Sample row (projection `_id:address:body:date`):
/// `Row: 0 _id=123, address=Microsoft, body=Your code is 418932, date=1712345678901`
pub fn parse_query_rows(out: &str) -> Vec<Sms> {
    let mut rows = Vec::new();
    for raw in out.lines() {
        let line = raw.trim_end();
        if !line.trim_start().starts_with("Row:") {
            continue;
        }
        let id = match digits_after(line, "_id=") {
            Some(v) => v,
            None => continue,
        };
        let (date_at, date_ms) = match date_field(line) {
            Some(v) => v,
            None => continue,
        };
        let address = match line.find(", address=") {
            Some(p) => {
                let start = p + 10;
                let end = line[start..date_at]
                    .find(", body=")
                    .map(|e| start + e)
                    .unwrap_or(date_at);
                line[start..end].trim().to_string()
            }
            None => String::new(),
        };
        let body = match line.find(", body=") {
            Some(p) => line[p + 7..date_at].trim().to_string(),
            None => String::new(),
        };
        rows.push(Sms {
            id,
            address,
            body,
            date_ms,
        });
    }
    rows
}

/// Fixture format used by tests and demos. Records separated by a line `---`:
///
/// ```text
/// id: 101
/// date: 1712345678901
/// address: Microsoft
/// body: Microsoft: 418932 is your Microsoft verification code.
/// ```
pub fn parse_fixture(text: &str) -> Vec<Sms> {
    let mut rows = Vec::new();
    for block in text.split("\n---") {
        let mut id: Option<i64> = None;
        let mut address = String::new();
        let mut body = String::new();
        let mut date_ms: i64 = 0;
        let mut any = false;
        for line in block.lines() {
            let line = line.trim_end();
            if let Some(v) = line.strip_prefix("id:") {
                id = v.trim().parse().ok();
                any = true;
            } else if let Some(v) = line.strip_prefix("address:") {
                address = util::single_line(v);
                any = true;
            } else if let Some(v) = line.strip_prefix("body:") {
                body = util::single_line(v);
                any = true;
            } else if let Some(v) = line.strip_prefix("date:") {
                date_ms = v.trim().parse().unwrap_or(0);
                any = true;
            }
        }
        if any {
            rows.push(Sms {
                id: id.unwrap_or(0),
                address,
                body,
                date_ms,
            });
        }
    }
    // Newest first, like the device query.
    rows.sort_by_key(|m| std::cmp::Reverse(m.date_ms));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: &str =
        "Row: 0 _id=42, address=Microsoft, body=Microsoft: 418932 is your code, date=1712345678901";

    #[test]
    fn parses_a_single_row() {
        let rows = parse_query_rows(ROW);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, 42);
        assert_eq!(rows[0].address, "Microsoft");
        assert_eq!(rows[0].body, "Microsoft: 418932 is your code");
        assert_eq!(rows[0].date_ms, 1712345678901);
    }

    #[test]
    fn parses_multiple_rows_and_ignores_noise() {
        let out = format!("Row: 0 _id=2, address=MyOperator, body=code 907145, date=1712345678999\n{ROW}\nquery total = 2");
        let rows = parse_query_rows(&out);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, 2);
        assert_eq!(rows[1].id, 42);
    }

    #[test]
    fn body_containing_the_word_date_does_not_break_the_date_field() {
        let line = "Row: 0 _id=7, address=Bank, body=note, date=01/01 is fine, code 418932, date=1712345678901";
        let rows = parse_query_rows(line);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].date_ms, 1712345678901);
        assert!(rows[0].body.contains("date=01/01"));
        assert_eq!(
            crate::extract::candidates(&rows[0].body),
            vec!["418932".to_string()]
        );
    }

    #[test]
    fn row_without_date_is_skipped() {
        assert!(parse_query_rows("Row: 0 _id=9, address=x, body=hi").is_empty());
    }

    #[test]
    fn fixture_file_is_parsed_and_sorted_newest_first() {
        let f = "id: 1\ndate: 100\naddress: A\nbody: code 111111\n---\nid: 2\ndate: 200\naddress: B\nbody: code 222222\n";
        let rows = parse_fixture(f);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, 2);
        assert_eq!(rows[1].id, 1);
    }

    #[test]
    fn empty_input_yields_no_rows() {
        assert!(parse_query_rows("").is_empty());
        assert!(
            parse_query_rows("content query : Result Row: java.lang.SecurityException").is_empty()
        );
        assert!(parse_fixture("").is_empty());
    }
}
