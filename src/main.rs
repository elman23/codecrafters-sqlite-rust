use anyhow::{Result, bail};
use header::Header;
use std::fs::File;
use std::io::{SeekFrom, prelude::*};
use utils::table_count;
mod header;
mod schema_row;
mod utils;
mod value;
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
            let tokens: Vec<&str> = command.split_ascii_whitespace().collect();
            // Esempio base di parsing: SELECT <column> FROM <table_name>
            let target_column = tokens.get(1).unwrap_or(&"").to_lowercase();
            let table_name = tokens.last().unwrap().to_string();

            let mut header_bytes = [0u8; 100];
            file.read_exact(&mut header_bytes)?;
            let header = Header::new(header_bytes);

            assert!(header.is_valid_magic(), "not a valid SQLite file");
            let page_size = header.page_size();

            let mut page = vec![0u8; page_size];
            file.rewind()?;
            file.read_exact(&mut page)?;

            let rows = parse_schema_page(&page);

            if target_column == "count(*)" {
                let count = utils::table_count(&mut file, page_size, &rows, &table_name)?;
                println!("{count}");
            } else {
                // 1. Trova la root page della tabella
                let rootpage = utils::find_rootpage(&rows, &table_name)
                    .unwrap_or_else(|| panic!("no such table: {table_name}"));

                // 2. Trova l'indice numerico della colonna richiesta
                let col_index = schema_row::get_column_index(&rows, &table_name, &target_column);

                // 3. Recupera tutte le righe della tabella come vettori di Value
                let table_rows = utils::fetch_table_rows(&mut file, rootpage as u32, page_size)?;

                // 4. Stampa il valore della colonna per ogni riga
                for row in table_rows {
                    if let Some(val) = row.get(col_index) {
                        match val {
                            value::Value::Text(s) => println!("{s}"),
                            value::Value::Int(i) => println!("{i}"),
                            value::Value::Float(f) => println!("{f}"),
                            value::Value::Null => println!("NULL"),
                            value::Value::Blob(b) => println!("{:?}", b),
                        }
                    }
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
