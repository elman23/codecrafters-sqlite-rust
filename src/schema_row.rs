use crate::utils::{parse_record, read_varint};
use crate::value::Value;

#[derive(Debug)]
#[allow(dead_code)]
pub struct SchemaRow {
    row_type: String,
    name: String,
    tbl_name: String,
    rootpage: i64,
    sql: Option<String>,
}

#[allow(dead_code)]
impl SchemaRow {
    pub fn row_type(&self) -> &str {
        &self.row_type
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn tbl_name(&self) -> &str {
        &self.tbl_name
    }
    pub fn rootpage(&self) -> i64 {
        self.rootpage
    }
    pub fn sql(&self) -> &str {
        match &self.sql {
            Some(s) => &s,
            None => "",
        }
    }
}

pub fn parse_schema_page(page: &[u8]) -> Vec<SchemaRow> {
    // Page 1 has the 100-byte file header before the B-tree page header
    let base = 100;

    let page_type = page[base];
    assert_eq!(
        page_type, 0x0D,
        "expected a table leaf page for single-page schema"
    );

    let num_cells = u16::from_be_bytes(page[base + 3..base + 5].try_into().unwrap()) as usize;
    let cell_ptr_start = base + 8; // leaf page header is 8 bytes

    let mut rows = Vec::with_capacity(num_cells);

    for i in 0..num_cells {
        let ptr_offset = cell_ptr_start + i * 2;
        let cell_offset =
            u16::from_be_bytes(page[ptr_offset..ptr_offset + 2].try_into().unwrap()) as usize;

        let cell = &page[cell_offset..];
        let (payload_len, n1) = read_varint(cell);
        let (_rowid, n2) = read_varint(&cell[n1..]);
        let payload_start = n1 + n2;
        let payload = &cell[payload_start..payload_start + payload_len as usize];
        // NOTE: not handling overflow pages yet -- see caveat below

        let values = parse_record(payload);
        rows.push(values_to_schema_row(values));
    }

    // for row in &rows {
    //     println!("Row: {row:?}");
    // }

    rows
}

fn values_to_schema_row(values: Vec<Value>) -> SchemaRow {
    fn text(v: &Value) -> String {
        match v {
            Value::Text(s) => s.clone(),
            Value::Null => String::new(),
            other => panic!("expected text, got {other:?}"),
        }
    }
    fn opt_text(v: &Value) -> Option<String> {
        match v {
            Value::Text(s) => Some(s.clone()),
            Value::Null => None,
            other => panic!("expected text or null, got {other:?}"),
        }
    }
    fn int(v: &Value) -> i64 {
        match v {
            Value::Int(i) => *i,
            other => panic!("expected int, got {other:?}"),
        }
    }

    SchemaRow {
        row_type: text(&values[0]),
        name: text(&values[1]),
        tbl_name: text(&values[2]),
        rootpage: int(&values[3]),
        sql: opt_text(&values[4]),
    }
}

// pub fn get_column_index(schema_rows: &[SchemaRow], table_name: &str, column_name: &str) -> usize {
//     let schema_row = schema_rows
//         .iter()
//         .find(|r| r.row_type() == "table" && r.name() == table_name)
//         .unwrap_or_else(|| panic!("no such table: {table_name}"));

//     let sql = schema_row.sql();
//     // Estraiamo la parte tra parentesi tonde della definizione CREATE TABLE
//     let start = sql.find('(').unwrap() + 1;
//     let end = sql.rfind(')').unwrap();
//     let columns_def = &sql[start..end];

//     // Dividiamo per virgola e cerchiamo il nome della colonna
//     for (index, col_def) in columns_def.split(',').enumerate() {
//         let trimmed = col_def.trim();
//         let col_parts: Vec<&str> = trimmed.split_ascii_whitespace().collect();
//         if col_parts[0].eq_ignore_ascii_case(column_name) {
//             return index;
//         }
//     }

//     panic!("no such column: {column_name} in table {table_name}");
// }

// pub fn get_column_indices(
//     schema_rows: &[SchemaRow],
//     table_name: &str,
//     column_names: &[&str],
// ) -> Vec<usize> {
//     let schema_row = schema_rows
//         .iter()
//         .find(|r| r.row_type() == "table" && r.name() == table_name)
//         .unwrap_or_else(|| panic!("no such table: {table_name}"));

//     let sql = schema_row.sql();
//     let start = sql.find('(').unwrap() + 1;
//     let end = sql.rfind(')').unwrap();
//     let columns_def = &sql[start..end];

//     let table_columns: Vec<String> = columns_def
//         .split(',')
//         .map(|col_def| {
//             let trimmed = col_def.trim();
//             let col_parts: Vec<&str> = trimmed.split_ascii_whitespace().collect();
//             col_parts[0].to_lowercase()
//         })
//         .collect();

//     column_names
//         .iter()
//         .map(|col_name| {
//             let target = col_name.to_lowercase();
//             table_columns
//                 .iter()
//                 .position(|c| c == &target)
//                 .unwrap_or_else(|| panic!("no such column: {col_name} in table {table_name}"))
//         })
//         .collect()
// }

pub fn get_column_indices(rows: &[SchemaRow], table_name: &str, columns: &[&str]) -> Vec<usize> {
    let row = rows
        .iter()
        .find(|r| r.row_type() == "table" && r.name() == table_name)
        .unwrap_or_else(|| panic!("no such table: {table_name}"));

    // Debug formatting works whether sql() returns a String or an Option;
    // turn the escaped whitespace and quotes back into plain characters.
    let sql = format!("{:?}", row.sql())
        .replace("\\n", " ")
        .replace("\\t", " ")
        .replace("\\r", " ")
        .replace("\\\"", "\"");

    let start = sql.find('(').expect("no '(' in CREATE TABLE");
    let end = sql.rfind(')').expect("no ')' in CREATE TABLE");

    let names: Vec<&str> = sql[start + 1..end]
        .split(',')
        .filter_map(|def| def.split_whitespace().next())
        .map(|name| name.trim_matches(|c| matches!(c, '"' | '`' | '[' | ']')))
        .collect();

    columns
        .iter()
        .map(|wanted| {
            let pos = names
                .iter()
                .position(|name| name.eq_ignore_ascii_case(wanted))
                .unwrap_or_else(|| panic!("no such column: {wanted}"));
            pos + 1 // slot 0 of each row holds the rowid
        })
        .collect()
}
