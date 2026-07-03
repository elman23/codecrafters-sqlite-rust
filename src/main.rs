use anyhow::{Result, bail};
use core::num;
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
    let args = std::env::args().collect::<Vec<_>>();
    match args.len() {
        0 | 1 => bail!("Missing <database path> and <command>"),
        2 => bail!("Missing <command>"),
        _ => {}
    }

    // Parse command and act accordingly
    let command = &args[2];
    if command.to_lowercase().starts_with("select") {
        let mut file = File::open(&args[1])?;
        let table_name = &args[2].split_ascii_whitespace().last().unwrap();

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

        let count = table_count(&mut file, page_size, &rows, table_name)?;
        println!("{count}");
        return Ok(());
    }
    match command.as_str() {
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
