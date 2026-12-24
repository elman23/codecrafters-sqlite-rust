use anyhow::{Result, bail};
use header::Header;
use std::fs::File;
use std::io::{SeekFrom, prelude::*};
mod header;
mod schema_row;
mod utils;
mod value;
mod where_clause;
use schema_row::parse_schema_page;

fn main() -> Result<()> {
    // Parse arguments
    let args = std::env::args().collect::<Vec<String>>();
    match args.len() {
        0 | 1 => bail!("Missing <database path> and <command>"),
        2 => bail!("Missing <command>"),
        _ => {}
    }

    let mut file = File::open(&args[1])?;

    // Parse command and act accordingly
    let command = &args[2];
    match command.as_str() {
        cmd if cmd.to_lowercase().starts_with("select") => {
            // Esempio rudimentale per separare le colonne dalla tabella nel comando
            // (es. "SELECT id, name FROM apples")
            let upper_cmd = command.to_uppercase();
            let select_pos = 6; // lunghezza di "SELECT"
            let from_pos = upper_cmd.find(" FROM ").expect("manca la clausola FROM");

            let columns_part = &command[select_pos..from_pos].trim();
            let remaining = command[from_pos + 6..].trim();
            let upper_remaining = remaining.to_uppercase();
            let (table_name, where_part) = if let Some(where_pos) = upper_remaining.find(" WHERE ")
            {
                (
                    remaining[..where_pos].trim(),
                    Some(remaining[where_pos + 7..].trim()),
                )
            } else {
                (remaining, None)
            };
            //let table_name = command[from_pos + 6..].trim().to_string();

            let mut header_bytes = [0u8; 100];
            file.read_exact(&mut header_bytes)?;
            let header = Header::new(header_bytes);

            assert!(header.is_valid_magic(), "non è un file SQLite valido");
            let page_size = header.page_size();

            let mut page = vec![0u8; page_size];
            file.rewind()?;
            file.read_exact(&mut page)?; // <-- Modificato da &page a &mut page

            let rows = parse_schema_page(&page);

            if columns_part.eq_ignore_ascii_case("count(*)") {
                let count = utils::table_count(&mut file, page_size, &rows, &table_name)?;
                println!("{count}");
            } else {
                // Dividiamo le colonne richieste in base alla virgola
                let target_columns: Vec<&str> = columns_part.split(',').map(|s| s.trim()).collect();

                let rootpage = utils::find_rootpage(&rows, &table_name)
                    .unwrap_or_else(|| panic!("no such table: {table_name}"));

                // 1. Otteniamo gli indici di tutte le colonne richieste
                let col_indices =
                    schema_row::get_column_indices(&rows, &table_name, &target_columns);

                //let where_part = utils::extract_where_part(command);

                // 2. Recuperiamo tutte le righe della tabella
                //let table_rows = utils::fetch_table_rows(&mut file, rootpage as u32, page_size)?;
                let table_rows = if let Some(where_part) = where_part {
                    let mut clause =
                        utils::parse_where_clause(where_part).expect("invalid WHERE clause");

                    let where_columns = [clause.column_name.as_str()];

                    let where_indices =
                        schema_row::get_column_indices(&rows, &table_name, &where_columns);

                    clause.column_index = where_indices[0];

                    //utils::fetch_table_rows_where(&mut file, rootpage as u32, page_size, &clause)?

                    match (&clause.value, &clause.operator) {
                        (value::Value::Text(target), where_clause::CompareOp::Eq) => {
                            match utils::find_index(&rows, table_name, &clause.column_name) {
                                Some(index_root) => utils::fetch_rows_by_index(
                                    &mut file,
                                    index_root,
                                    rootpage as u32,
                                    page_size,
                                    target,
                                )?,
                                None => utils::fetch_table_rows_where(
                                    &mut file,
                                    rootpage as u32,
                                    page_size,
                                    &clause,
                                )?,
                            }
                        }
                        _ => utils::fetch_table_rows_where(
                            &mut file,
                            rootpage as u32,
                            page_size,
                            &clause,
                        )?,
                    }
                } else {
                    utils::fetch_table_rows(&mut file, rootpage as u32, page_size)?
                };

                // 3. Per ogni riga, estraiamo e stampiamo i valori delle colonne richieste
                for row in table_rows {
                    let values_to_print: Vec<String> = col_indices
                        .iter()
                        .map(|&idx| match row.get(idx) {
                            Some(value::Value::Text(s)) => s.clone(),
                            Some(value::Value::Int(i)) => i.to_string(),
                            Some(value::Value::Float(f)) => f.to_string(),
                            Some(value::Value::Null) => "NULL".to_string(),
                            Some(value::Value::Blob(b)) => format!("{:?}", b),
                            None => "".to_string(),
                        })
                        .collect();

                    // Di solito nelle sfide SQLite i campi multipli sono separati da '|'
                    println!("{}", values_to_print.join("|"));
                }
            }
        }
        ".dbinfo" => {
            let mut file = File::open(&args[1])?;
            let mut header_bytes = [0; 100];
            file.read_exact(&mut header_bytes)?;

            let header = Header::new(header_bytes);
            let page_size = header.page_size();
            println!("database page size: {}", page_size);

            let mut number_of_cells = [0; 2];
            file.seek(SeekFrom::Start(103))?;
            file.read_exact(&mut number_of_cells)?;
            let number_of_cells = u16::from_be_bytes(number_of_cells);

            println!("number of tables: {}", number_of_cells);
        }
        ".tables" => {
            let mut file = File::open(&args[1])?;
            let mut header_bytes = [0u8; 100];
            file.read_exact(&mut header_bytes)?;
            let header = Header::new(header_bytes);

            assert!(header.is_valid_magic(), "not a valid SQLite file");
            let page_size = header.page_size() as usize;

            // Re-read the whole first page (header included) from the start of the file
            let mut page = vec![0u8; page_size];
            file.rewind()?; // or seek back to 0
            file.read_exact(&mut page)?;

            let rows = parse_schema_page(&page);
            for row in rows {
                // println!("{}: {} -> {:?}", row.row_type(), row.name(), row.sql());
                print!("{} ", row.name());
            }
        }
        _ => bail!("Missing or invalid command passed: {}", command),
    }

    Ok(())
}
