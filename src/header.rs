#[allow(dead_code)]
pub struct Header {
    magic_string: [u8; 16],       // 0..16
    page_size: [u8; 2],           // 16..18
    reserved: [u8; 6], // 18..24: format write/read version, reserved space, payload fractions
    file_change_counter: [u8; 4], // 24..28
    db_size: [u8; 4],  // 28..32
    freelist_info: [u8; 8], // 32..40: freelist trunk page + freelist page count
    schema_cookie: [u8; 4], // 40..44
    other: [u8; 56],   // 44..100
}

#[allow(dead_code)]
impl Header {
    pub fn new(raw_bytes: [u8; 100]) -> Self {
        Header {
            magic_string: raw_bytes[0..16].try_into().unwrap(),
            page_size: raw_bytes[16..18].try_into().unwrap(),
            reserved: raw_bytes[18..24].try_into().unwrap(),
            file_change_counter: raw_bytes[24..28].try_into().unwrap(),
            db_size: raw_bytes[28..32].try_into().unwrap(),
            freelist_info: raw_bytes[32..40].try_into().unwrap(),
            schema_cookie: raw_bytes[40..44].try_into().unwrap(),
            other: raw_bytes[44..100].try_into().unwrap(),
        }
    }

    pub fn magic_string(&self) -> &[u8] {
        &self.magic_string
    }
    pub fn is_valid_magic(&self) -> bool {
        &self.magic_string == b"SQLite format 3\0"
    }
    pub fn page_size(&self) -> usize {
        let raw = u16::from_be_bytes(self.page_size);
        if raw == 1 { 65536 } else { raw as usize }
    }
    pub fn reserved(&self) -> &[u8] {
        &self.reserved
    }
    pub fn file_change_counter(&self) -> u32 {
        u32::from_be_bytes(self.file_change_counter)
    }
    pub fn db_size(&self) -> u32 {
        u32::from_be_bytes(self.db_size)
    }
    pub fn freelist_info(&self) -> (u32, u32) {
        let trunk_page = u32::from_be_bytes(self.freelist_info[0..4].try_into().unwrap());
        let page_count = u32::from_be_bytes(self.freelist_info[4..8].try_into().unwrap());
        (trunk_page, page_count)
    }
    pub fn schema_cookie(&self) -> u32 {
        u32::from_be_bytes(self.schema_cookie)
    }
    pub fn other(&self) -> &[u8] {
        &self.other
    }
}
