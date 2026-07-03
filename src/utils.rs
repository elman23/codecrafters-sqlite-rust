use crate::value::Value;

pub fn read_varint(buf: &[u8]) -> (i64, usize) {
    let mut result: i64 = 0;
    for i in 0..9 {
        let byte = buf[i];
        if i == 8 {
            // 9th byte: all 8 bits contribute, no continuation bit
            result = (result << 8) | byte as i64;
            return (result, 9);
        }
        result = (result << 7) | (byte & 0x7F) as i64;
        if byte & 0x80 == 0 {
            return (result, i + 1);
        }
    }
    unreachable!()
}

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
            b[1..4].copy_from_slice(&buf[0..3]);
            let v = i32::from_be_bytes(b) << 8 >> 8; // sign-extend 24-bit
            (Value::Int(v as i64), 3)
        }
        4 => (
            Value::Int(i32::from_be_bytes(buf[0..4].try_into().unwrap()) as i64),
            4,
        ),
        5 => {
            let mut b = [0u8; 8];
            b[2..8].copy_from_slice(&buf[0..6]);
            let v = i64::from_be_bytes(b) << 16 >> 16; // sign-extend 48-bit
            (Value::Int(v), 6)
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
            (Value::Blob(buf[0..len].to_vec()), len)
        }
        n if n >= 13 && n % 2 == 1 => {
            let len = ((n - 13) / 2) as usize;
            let s = String::from_utf8_lossy(&buf[0..len]).into_owned();
            (Value::Text(s), len)
        }
        _ => panic!("invalid serial type: {serial_type}"),
    }
}

pub fn parse_record(record: &[u8]) -> Vec<Value> {
    let (header_len, hdr_varint_size) = read_varint(record);
    let header_len = header_len as usize;

    // Walk the header to collect serial types
    let mut serial_types = Vec::new();
    let mut pos = hdr_varint_size;
    while pos < header_len {
        let (st, n) = read_varint(&record[pos..]);
        serial_types.push(st);
        pos += n;
    }

    // Walk the body using those serial types
    let mut values = Vec::with_capacity(serial_types.len());
    let mut body_pos = header_len;
    for st in serial_types {
        let (value, size) = read_value(&record[body_pos..], st);
        values.push(value);
        body_pos += size;
    }
    values
}
