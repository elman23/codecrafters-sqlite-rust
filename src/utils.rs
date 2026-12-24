use crate::where_clause::WhereClause;
use crate::{schema_row::SchemaRow, value::Value, where_clause::CompareOp};
use std::fs::File;
use std::io::{Read, Seek};

// pub fn read_varint(buf: &[u8]) -> (i64, usize) {
//     let mut result: i64 = 0;
//     for i in 0..9 {
//         let byte = buf[i];
//         if i == 8 {
//             // 9th byte: all 8 bits contribute, no continuation bit
//             result = (result << 8) | byte as i64;
//             return (result, 9);
//         }
//         result = (result << 7) | (byte & 0x7F) as i64;
//         if byte & 0x80 == 0 {
//             return (result, i + 1);
//         }
//     }
//     unreachable!()
// }

pub fn read_varint(buf: &[u8]) -> (i64, usize) {
    let mut result: u64 = 0;

    for i in 0..9 {
        let byte = buf[i];

        if i == 8 {
            result = (result << 8) | byte as u64;
            return (result as i64, 9);
        }

        result = (result << 7) | (byte & 0x7F) as u64;

        if byte & 0x80 == 0 {
            return (result as i64, i + 1);
        }
    }

    unreachable!()
}

// pub fn read_value(buf: &[u8], serial_type: i64) -> (Value, usize) {
//     match serial_type {
//         0 => (Value::Null, 0),
//         1 => (Value::Int(buf[0] as i8 as i64), 1),
//         2 => (
//             Value::Int(i16::from_be_bytes(buf[0..2].try_into().unwrap()) as i64),
//             2,
//         ),
//         3 => {
//             let mut b = [0u8; 4];
//             b[1..4].copy_from_slice(&buf[0..3]);
//             let v = i32::from_be_bytes(b) << 8 >> 8; // sign-extend 24-bit
//             (Value::Int(v as i64), 3)
//         }
//         4 => (
//             Value::Int(i32::from_be_bytes(buf[0..4].try_into().unwrap()) as i64),
//             4,
//         ),
//         5 => {
//             let mut b = [0u8; 8];
//             b[2..8].copy_from_slice(&buf[0..6]);
//             let v = i64::from_be_bytes(b) << 16 >> 16; // sign-extend 48-bit
//             (Value::Int(v), 6)
//         }
//         6 => (
//             Value::Int(i64::from_be_bytes(buf[0..8].try_into().unwrap())),
//             8,
//         ),
//         7 => (
//             Value::Float(f64::from_be_bytes(buf[0..8].try_into().unwrap())),
//             8,
//         ),
//         8 => (Value::Int(0), 0),
//         9 => (Value::Int(1), 0),
//         n if n >= 12 && n % 2 == 0 => {
//             let len = ((n - 12) / 2) as usize;
//             (Value::Blob(buf[0..len].to_vec()), len)
//         }
//         n if n >= 13 && n % 2 == 1 => {
//             let len = ((n - 13) / 2) as usize;
//             let s = String::from_utf8_lossy(&buf[0..len]).into_owned();
//             (Value::Text(s), len)
//         }
//         _ => panic!("invalid serial type: {serial_type}"),
//     }
// }

pub fn read_value(buf: &[u8], serial_type: i64) -> (Value, usize) {
    match serial_type {
        0 => (Value::Null, 0),
        1 => (Value::Int(buf[0] as i8 as i64), 1),
        2 => (
            Value::Int(i16::from_be_bytes(buf[0..2].try_into().unwrap()) as i64),
            2,
        ),
        3 => {
            let mut b = [0u8; 4];
            b[1..].copy_from_slice(&buf[0..3]);
            (Value::Int((i32::from_be_bytes(b) << 8 >> 8) as i64), 3)
        }
        4 => (
            Value::Int(i32::from_be_bytes(buf[0..4].try_into().unwrap()) as i64),
            4,
        ),
        5 => {
            let mut b = [0u8; 8];
            b[2..].copy_from_slice(&buf[0..6]);
            (Value::Int(i64::from_be_bytes(b) << 16 >> 16), 6)
        }
        6 => (
            Value::Int(i64::from_be_bytes(buf[0..8].try_into().unwrap())),
            8,
        ),
        7 => (
            Value::Float(f64::from_be_bytes(buf[0..8].try_into().unwrap())),
            8,
        ),
        8 => (Value::Int(0), 0),
        9 => (Value::Int(1), 0),
        n if n >= 12 && n % 2 == 0 => {
            let len = ((n - 12) / 2) as usize;
            (Value::Blob(buf[..len].to_vec()), len)
        }
        n if n >= 13 && n % 2 == 1 => {
            let len = ((n - 13) / 2) as usize;
            (
                Value::Text(String::from_utf8_lossy(&buf[..len]).into_owned()),
                len,
            )
        }
        _ => panic!("invalid serial type: {serial_type}"),
    }
}

// pub fn parse_record(record: &[u8]) -> Vec<Value> {
//     let (header_len, hdr_varint_size) = read_varint(record);
//     let header_len = header_len as usize;

//     // Walk the header to collect serial types
//     let mut serial_types = Vec::new();
//     let mut pos = hdr_varint_size;
//     while pos < header_len {
//         let (st, n) = read_varint(&record[pos..]);
//         serial_types.push(st);
//         pos += n;
//     }

//     // Walk the body using those serial types
//     let mut values = Vec::with_capacity(serial_types.len());
//     let mut body_pos = header_len;
//     for st in serial_types {
//         let (value, size) = read_value(&record[body_pos..], st);
//         values.push(value);
//         body_pos += size;
//     }
//     values
// }

pub fn parse_record(record: &[u8]) -> Vec<Value> {
    let (header_len, hdr_varint_size) = read_varint(record);
    let header_len = header_len as usize;

    assert!(header_len >= hdr_varint_size);
    assert!(header_len <= record.len());

    let mut serial_types = Vec::new();
    let mut pos = hdr_varint_size;

    while pos < header_len {
        let (st, n) = read_varint(&record[pos..header_len]);
        serial_types.push(st);
        pos += n;
    }

    let mut values = Vec::with_capacity(serial_types.len());
    let mut body_pos = header_len;

    for st in serial_types {
        let (value, size) = read_value(&record[body_pos..], st);
        values.push(value);
        body_pos += size;
    }

    values
}

pub fn find_rootpage(rows: &[SchemaRow], table_name: &str) -> Option<i64> {
    rows.iter()
        .find(|r| r.row_type() == "table" && r.name() == table_name)
        .map(|r| r.rootpage())
}

fn read_page(file: &mut File, page_num: u32, page_size: usize) -> std::io::Result<Vec<u8>> {
    let offset = (page_num as u64 - 1) * page_size as u64; // pages are 1-indexed
    let mut buf = vec![0u8; page_size];
    file.seek(std::io::SeekFrom::Start(offset))?;
    file.read_exact(&mut buf)?;
    Ok(buf)
}

fn count_rows(file: &mut File, page_num: u32, page_size: usize) -> std::io::Result<u64> {
    let page = read_page(file, page_num, page_size)?;
    let is_page1 = page_num == 1;
    let base = if is_page1 { 100 } else { 0 };

    let page_type = page[base];
    let num_cells = u16::from_be_bytes(page[base + 3..base + 5].try_into().unwrap()) as usize;

    match page_type {
        0x0D => {
            // table leaf: each cell is one row
            Ok(num_cells as u64)
        }
        0x05 => {
            // table interior: recurse into every child, plus the right-most pointer
            let header_size = 12;
            let cell_ptr_start = base + header_size;

            let mut total = 0u64;
            for i in 0..num_cells {
                let ptr_offset = cell_ptr_start + i * 2;
                let cell_offset =
                    u16::from_be_bytes(page[ptr_offset..ptr_offset + 2].try_into().unwrap())
                        as usize;
                // interior cell: first 4 bytes = child page number, then a varint rowid (ignored)
                let child_page =
                    u32::from_be_bytes(page[cell_offset..cell_offset + 4].try_into().unwrap());
                total += count_rows(file, child_page, page_size)?;
            }

            // right-most pointer, at offset 8 in the page header
            let right_most = u32::from_be_bytes(page[base + 8..base + 12].try_into().unwrap());
            total += count_rows(file, right_most, page_size)?;

            Ok(total)
        }
        other => panic!("unexpected page type in table btree: {other:#x}"),
    }
}

pub fn table_count(
    file: &mut File,
    page_size: usize,
    rows: &[SchemaRow],
    table_name: &str,
) -> std::io::Result<u64> {
    let rootpage =
        find_rootpage(rows, table_name).unwrap_or_else(|| panic!("no such table: {table_name}"));
    count_rows(file, rootpage as u32, page_size)
}

// pub fn fetch_table_rows(
//     file: &mut File,
//     page_num: u32,
//     page_size: usize,
// ) -> std::io::Result<Vec<Vec<Value>>> {
//     let page = read_page(file, page_num, page_size)?;
//     let is_page1 = page_num == 1;
//     let base = if is_page1 { 100 } else { 0 };

//     let page_type = page[base];
//     let num_cells = u16::from_be_bytes(page[base + 3..base + 5].try_into().unwrap()) as usize;

//     let mut rows = Vec::new();

//     match page_type {
//         0x0D => {
//             // Tabella foglia (Table Leaf Page): ogni cella contiene un record
//             let cell_ptr_start = base + 8;
//             for i in 0..num_cells {
//                 let ptr_offset = cell_ptr_start + i * 2;
//                 let cell_offset =
//                     u16::from_be_bytes(page[ptr_offset..ptr_offset + 2].try_into().unwrap())
//                         as usize;

//                 let cell = &page[cell_offset..];
//                 let (payload_len, n1) = read_varint(cell);
//                 let (_rowid, n2) = read_varint(&cell[n1..]);
//                 let payload_start = n1 + n2;
//                 let payload = &cell[payload_start..payload_start + payload_len as usize];

//                 // Analizziamo il record usando parse_record già esistente
//                 let values = parse_record(payload);
//                 rows.push(values);
//             }
//         }
//         0x05 => {
//             // Tabella interna (Table Interior Page): ricorsione sui figli
//             let header_size = 12;
//             let cell_ptr_start = base + header_size;
//             for i in 0..num_cells {
//                 let ptr_offset = cell_ptr_start + i * 2;
//                 let cell_offset =
//                     u16::from_be_bytes(page[ptr_offset..ptr_offset + 2].try_into().unwrap())
//                         as usize;
//                 let child_page =
//                     u32::from_be_bytes(page[cell_offset..cell_offset + 4].try_into().unwrap());

//                 let mut child_rows = fetch_table_rows(file, child_page, page_size)?;
//                 rows.append(&mut child_rows);
//             }
//             // Puntatore più a destra (right-most pointer)
//             let right_most = u32::from_be_bytes(page[base + 8..base + 12].try_into().unwrap());
//             let mut right_rows = fetch_table_rows(file, right_most, page_size)?;
//             rows.append(&mut right_rows);
//         }
//         other => panic!("unexpected page type in table btree: {other:#x}"),
//     }

//     Ok(rows)
// }

pub fn fetch_table_rows(
    file: &mut File,
    page_num: u32,
    page_size: usize,
) -> std::io::Result<Vec<Vec<Value>>> {
    let page = read_page(file, page_num, page_size)?;

    let base = if page_num == 1 { 100 } else { 0 };
    let page_type = page[base];

    let num_cells = u16::from_be_bytes(page[base + 3..base + 5].try_into().unwrap()) as usize;

    let mut rows = Vec::new();

    match page_type {
        0x0D => {
            let cell_ptr_start = base + 8;
            let usable_size = page_size;

            let max_local = usable_size - 35;
            let min_local = ((usable_size - 12) * 32 / 255).saturating_sub(23);

            for i in 0..num_cells {
                let ptr_offset = cell_ptr_start + i * 2;

                let cell_offset =
                    u16::from_be_bytes(page[ptr_offset..ptr_offset + 2].try_into().unwrap())
                        as usize;

                let cell = &page[cell_offset..];

                let (payload_len, n1) = read_varint(cell);
                let (rowid, n2) = read_varint(&cell[n1..]);

                let payload_len = payload_len as usize;
                let payload_start = n1 + n2;

                let local_payload = if payload_len <= max_local {
                    payload_len
                } else {
                    let k = min_local + (payload_len - min_local) % (usable_size - 4);

                    if k <= max_local { k } else { min_local }
                };

                let mut payload = cell[payload_start..payload_start + local_payload].to_vec();

                if payload_len > local_payload {
                    let mut overflow_page = u32::from_be_bytes(
                        cell[payload_start + local_payload..payload_start + local_payload + 4]
                            .try_into()
                            .unwrap(),
                    );

                    while overflow_page != 0 && payload.len() < payload_len {
                        let overflow = read_page(file, overflow_page, page_size)?;

                        let next = u32::from_be_bytes(overflow[0..4].try_into().unwrap());

                        let remaining = payload_len - payload.len();
                        let available = (page_size - 4).min(remaining);

                        payload.extend_from_slice(&overflow[4..4 + available]);

                        overflow_page = next;
                    }
                }

                let mut values = parse_record(&payload);

                // An INTEGER PRIMARY KEY is stored as NULL in the record;
                // its real value is the rowid. Assumes it's the first column.
                if let Some(first @ Value::Null) = values.first_mut() {
                    *first = Value::Int(rowid);
                }

                // Keep the rowid slot so existing column indexes still line up.
                values.insert(0, Value::Int(rowid));

                rows.push(values);
            }
        }

        0x05 => {
            let cell_ptr_start = base + 12;

            for i in 0..num_cells {
                let ptr_offset = cell_ptr_start + i * 2;

                let cell_offset =
                    u16::from_be_bytes(page[ptr_offset..ptr_offset + 2].try_into().unwrap())
                        as usize;

                let child_page =
                    u32::from_be_bytes(page[cell_offset..cell_offset + 4].try_into().unwrap());

                rows.extend(fetch_table_rows(file, child_page, page_size)?);
            }

            let right_most = u32::from_be_bytes(page[base + 8..base + 12].try_into().unwrap());

            rows.extend(fetch_table_rows(file, right_most, page_size)?);
        }

        other => panic!("unexpected page type in table btree: {other:#x}"),
    }

    Ok(rows)
}

fn matches_where(row: &[Value], clause: &WhereClause) -> bool {
    let Some(column_value) = row.get(clause.column_index) else {
        return false;
    };
    match (column_value, &clause.value) {
        (Value::Int(a), Value::Int(b)) => compare_values(*a, *b, &clause.operator),
        (Value::Float(a), Value::Float(b)) => compare_values(*a, *b, &clause.operator),
        (Value::Text(a), Value::Text(b)) => compare_values(a, b, &clause.operator),
        _ => false,
    }
}

fn compare_values<T: PartialOrd + PartialEq>(a: T, b: T, op: &CompareOp) -> bool {
    match op {
        CompareOp::Eq => a == b,
        CompareOp::Ne => a != b,
        CompareOp::Gt => a > b,
        CompareOp::Ge => a >= b,
        CompareOp::Lt => a < b,
        CompareOp::Le => a <= b,
    }
}

pub fn fetch_table_rows_where(
    file: &mut File,
    page_num: u32,
    page_size: usize,
    clause: &WhereClause,
) -> std::io::Result<Vec<Vec<Value>>> {
    let rows = fetch_table_rows(file, page_num, page_size)?;

    // eprintln!(
    //     "DEBUG rows={} column={} index={}",
    //     rows.len(),
    //     clause.column_name,
    //     clause.column_index
    // );
    // if let Some(row) = rows.first() {
    //     for (i, v) in row.iter().enumerate() {
    //         match v {
    //             Value::Text(s) => eprintln!("DEBUG [{i}] text {s:?}"),
    //             Value::Int(n) => eprintln!("DEBUG [{i}] int {n}"),
    //             _ => eprintln!("DEBUG [{i}] other"),
    //         }
    //     }
    // }

    Ok(rows
        .into_iter()
        .filter(|row| matches_where(row, clause))
        .collect())
}

pub fn parse_where_clause(where_part: &str) -> Option<WhereClause> {
    let operators = [">=", "<=", "!=", "=", ">", "<"];

    for op in operators {
        if let Some((column, value)) = where_part.split_once(op) {
            let column = column.trim().to_string();
            let value = value.trim();

            let value = if value.starts_with('\'') && value.ends_with('\'') {
                Value::Text(value[1..value.len() - 1].to_string())
            } else if let Ok(i) = value.parse::<i64>() {
                Value::Int(i)
            } else if let Ok(f) = value.parse::<f64>() {
                Value::Float(f)
            } else {
                Value::Text(value.to_string())
            };

            let operator = match op {
                "=" => CompareOp::Eq,
                "!=" => CompareOp::Ne,
                ">" => CompareOp::Gt,
                ">=" => CompareOp::Ge,
                "<" => CompareOp::Lt,
                "<=" => CompareOp::Le,
                _ => return None,
            };

            return Some(WhereClause {
                column_index: 0,
                column_name: column,
                operator,
                value,
            });
        }
    }

    None
}

// pub fn extract_where_part(query: &str) -> Option<&str> {
//     let upper = query.to_uppercase();

//     upper.find(" WHERE").map(|pos| query[pos + 7..].trim())
// }

/// Returns the root page of an index whose first column is `column`.
pub fn find_index(rows: &[SchemaRow], table: &str, column: &str) -> Option<u32> {
    let quotes = |c: char| c.is_whitespace() || matches!(c, '"' | '`' | '[' | ']' | '\\');

    rows.iter()
        .filter(|r| r.row_type() == "index")
        .find(|r| {
            let sql = format!("{:?}", r.sql())
                .replace("\\n", " ")
                .replace("\\t", " ")
                .replace("\\r", " ")
                .to_lowercase();
            let Some((_, target)) = sql.split_once(" on ") else {
                return false;
            };
            let Some((tbl, cols)) = target.split_once('(') else {
                return false;
            };
            let first = cols.split([',', ')']).next().unwrap_or("");

            tbl.trim_matches(quotes).eq_ignore_ascii_case(table)
                && first.trim_matches(quotes).eq_ignore_ascii_case(column)
        })
        .map(|r| r.rootpage() as u32)
}

/// Reads a cell's payload, following overflow pages if needed.
fn read_payload(
    file: &mut File,
    cell: &[u8],
    len: usize,
    max_local: usize,
    page_size: usize,
) -> std::io::Result<Vec<u8>> {
    let min_local = (page_size - 12) * 32 / 255 - 23;
    let local = if len <= max_local {
        len
    } else {
        let k = min_local + (len - min_local) % (page_size - 4);
        if k <= max_local { k } else { min_local }
    };

    let mut payload = cell[..local].to_vec();
    if len > local {
        let mut next = u32::from_be_bytes(cell[local..local + 4].try_into().unwrap());
        while next != 0 && payload.len() < len {
            let page = read_page(file, next, page_size)?;
            next = u32::from_be_bytes(page[..4].try_into().unwrap());
            let n = (len - payload.len()).min(page_size - 4);
            payload.extend_from_slice(&page[4..4 + n]);
        }
    }
    Ok(payload)
}

fn cell_offset(page: &[u8], pointers: usize, i: usize) -> usize {
    let p = pointers + i * 2;
    u16::from_be_bytes([page[p], page[p + 1]]) as usize
}

fn be_u32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes(bytes[..4].try_into().unwrap())
}

/// Collects the rowids of all index entries equal to `target`.
fn search_index(
    file: &mut File,
    page_num: u32,
    page_size: usize,
    target: &str,
    rowids: &mut Vec<i64>,
) -> std::io::Result<()> {
    use std::cmp::Ordering;

    let page = read_page(file, page_num, page_size)?;
    let interior = match page[0] {
        0x02 => true,
        0x0A => false,
        other => panic!("unexpected page type in index btree: {other:#x}"),
    };
    let num_cells = u16::from_be_bytes([page[3], page[4]]) as usize;
    let pointers = if interior { 12 } else { 8 };
    let max_local = (page_size - 12) * 64 / 255 - 23;

    for i in 0..num_cells {
        let mut pos = cell_offset(&page, pointers, i);
        let child = if interior {
            pos += 4;
            Some(be_u32(&page[pos - 4..]))
        } else {
            None
        };

        let (len, n) = read_varint(&page[pos..]);
        let payload = read_payload(file, &page[pos + n..], len as usize, max_local, page_size)?;
        let record = parse_record(&payload);

        // SQLite sorts NULLs and numbers before text, and blobs after it.
        let order = match &record[0] {
            Value::Text(s) => s.as_str().cmp(target),
            Value::Blob(_) => Ordering::Greater,
            _ => Ordering::Less,
        };

        if order == Ordering::Less {
            continue;
        }
        // The left child can hold matches when this key is >= target.
        if let Some(child) = child {
            search_index(file, child, page_size, target, rowids)?;
        }
        if order == Ordering::Greater {
            return Ok(());
        }
        if let Some(Value::Int(rowid)) = record.last() {
            rowids.push(*rowid);
        }
    }

    if interior {
        search_index(file, be_u32(&page[8..]), page_size, target, rowids)?;
    }
    Ok(())
}

/// Walks the table B-tree straight to one rowid.
fn fetch_row_by_rowid(
    file: &mut File,
    mut page_num: u32,
    page_size: usize,
    wanted: i64,
) -> std::io::Result<Option<Vec<Value>>> {
    loop {
        let page = read_page(file, page_num, page_size)?;
        let base = if page_num == 1 { 100 } else { 0 };
        let num_cells = u16::from_be_bytes([page[base + 3], page[base + 4]]) as usize;

        match page[base] {
            0x05 => {
                page_num = be_u32(&page[base + 8..]); // right-most child
                for i in 0..num_cells {
                    let pos = cell_offset(&page, base + 12, i);
                    let (key, _) = read_varint(&page[pos + 4..]);
                    if wanted <= key {
                        page_num = be_u32(&page[pos..]);
                        break;
                    }
                }
            }
            0x0D => {
                for i in 0..num_cells {
                    let pos = cell_offset(&page, base + 8, i);
                    let (len, n1) = read_varint(&page[pos..]);
                    let (rowid, n2) = read_varint(&page[pos + n1..]);
                    if rowid != wanted {
                        continue;
                    }
                    let start = pos + n1 + n2;
                    let payload = read_payload(
                        file,
                        &page[start..],
                        len as usize,
                        page_size - 35,
                        page_size,
                    )?;
                    let mut values = parse_record(&payload);
                    if let Some(first @ Value::Null) = values.first_mut() {
                        *first = Value::Int(rowid);
                    }
                    values.insert(0, Value::Int(rowid));
                    return Ok(Some(values));
                }
                return Ok(None);
            }
            other => panic!("unexpected page type in table btree: {other:#x}"),
        }
    }
}

pub fn fetch_rows_by_index(
    file: &mut File,
    index_root: u32,
    table_root: u32,
    page_size: usize,
    target: &str,
) -> std::io::Result<Vec<Vec<Value>>> {
    let mut rowids = Vec::new();
    search_index(file, index_root, page_size, target, &mut rowids)?;

    let mut rows = Vec::with_capacity(rowids.len());
    for rowid in rowids {
        rows.extend(fetch_row_by_rowid(file, table_root, page_size, rowid)?);
    }
    Ok(rows)
}
