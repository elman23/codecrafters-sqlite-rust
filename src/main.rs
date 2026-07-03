use anyhow::{Result, bail};
use core::num;
use std::fs::File;
use std::io::{SeekFrom, prelude::*};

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
    match command.as_str() {
        ".dbinfo" => {
            let mut file = File::open(&args[1])?;
            let mut header = [0; 100];
            file.read_exact(&mut header)?;

            // The page size is stored at the 16th byte offset, using 2 bytes in big-endian order
            let page_size = u16::from_be_bytes([header[16], header[17]]);

            println!("database page size: {}", page_size);

            let mut number_of_cells = [0; 2];
            file.seek(SeekFrom::Start(103))?;
            file.read_exact(&mut number_of_cells)?;
            let number_of_cells = u16::from_be_bytes(number_of_cells);

            println!("number of tables: {}", number_of_cells);
        }
        _ => bail!("Missing or invalid command passed: {}", command),
    }

    Ok(())
}
