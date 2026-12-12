//! Structural checks for relocatable objects emitted by the supported Clang targets.
use nova_codegen::TargetSpec;

pub fn object_matches_target(target: TargetSpec, bytes: &[u8]) -> bool {
    match target {
        TargetSpec::WindowsX64Msvc => coff(bytes).is_some(),
        TargetSpec::LinuxX64Gnu => elf(bytes).is_some(),
        _ => false,
    }
}

fn u16_at(bytes: &[u8], start: usize) -> u16 {
    u16::from_le_bytes(bytes[start..start + 2].try_into().unwrap())
}

fn u32_at(bytes: &[u8], start: usize) -> u32 {
    u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
}

fn u64_at(bytes: &[u8], start: usize) -> u64 {
    u64::from_le_bytes(bytes[start..start + 8].try_into().unwrap())
}

fn region(bytes: &[u8], start: u64, size: u64) -> Option<&[u8]> {
    bytes.get(start.try_into().ok()?..start.checked_add(size)?.try_into().ok()?)
}

fn coff(bytes: &[u8]) -> Option<()> {
    const HEADER_SIZE: u64 = 20;
    const SECTION_SIZE: u64 = 40;
    const SYMBOL_SIZE: u64 = 18;
    const RELOCATION_SIZE: u64 = 10;
    const AMD64: u16 = 0x8664;
    const EXECUTABLE_OR_DLL: u16 = 0x2002;
    const UNINITIALIZED_DATA: u32 = 0x0000_0080;
    const EXTENDED_RELOCATIONS: u32 = 0x0100_0000;

    let header = region(bytes, 0, HEADER_SIZE)?;
    let sections = u64::from(u16_at(header, 2));
    if u16_at(header, 0) != AMD64
        || sections == 0
        || u16_at(header, 16) != 0
        || u16_at(header, 18) & EXECUTABLE_OR_DLL != 0
    {
        return None;
    }
    let section_table_end = HEADER_SIZE + sections * SECTION_SIZE;
    let table = region(bytes, HEADER_SIZE, sections * SECTION_SIZE)?;
    let symbols = u64::from(u32_at(header, 8));
    let symbol_count = u64::from(u32_at(header, 12));
    if symbols != 0 {
        if symbols < section_table_end {
            return None;
        }
        let strings = symbols + symbol_count * SYMBOL_SIZE;
        let string_size = u64::from(u32_at(region(bytes, strings, 4)?, 0));
        if string_size < 4 {
            return None;
        }
        region(bytes, strings, string_size)?;
    } else if symbol_count != 0 {
        return None;
    }
    for section in table.chunks_exact(SECTION_SIZE as usize) {
        let size = u64::from(u32_at(section, 16));
        let start = u64::from(u32_at(section, 20));
        let flags = u32_at(section, 36);
        if size != 0 && (start != 0 || flags & UNINITIALIZED_DATA == 0) {
            if start < section_table_end {
                return None;
            }
            region(bytes, start, size)?;
        }
        let relocations = u64::from(u32_at(section, 24));
        let mut count = u64::from(u16_at(section, 32));
        if flags & EXTENDED_RELOCATIONS != 0 {
            if count != u64::from(u16::MAX) {
                return None;
            }
            count = u64::from(u32_at(region(bytes, relocations, RELOCATION_SIZE)?, 0));
            if count <= u64::from(u16::MAX) {
                return None;
            }
        }
        if count != 0 {
            if relocations < section_table_end {
                return None;
            }
            region(bytes, relocations, count * RELOCATION_SIZE)?;
        }
    }
    Some(())
}

fn elf(bytes: &[u8]) -> Option<()> {
    const HEADER_SIZE: u64 = 64;
    const SECTION_SIZE: u64 = 64;
    const NOBITS: u32 = 8;
    const EXTENDED_SECTION_INDEX: u16 = 0xffff;

    let header = region(bytes, 0, HEADER_SIZE)?;
    if !header.starts_with(b"\x7fELF\x02\x01\x01")
        || u16_at(header, 16) != 1 // ET_REL
        || u16_at(header, 18) != 62 // EM_X86_64
        || u32_at(header, 20) != 1
        || u64_at(header, 32) != 0 // No program header table in Clang's relocatable objects.
        || u16_at(header, 52) != HEADER_SIZE as u16
        || u16_at(header, 56) != 0
        || u16_at(header, 58) != SECTION_SIZE as u16
    {
        return None;
    }
    let section_start = u64_at(header, 40);
    if section_start < HEADER_SIZE {
        return None;
    }
    let first = region(bytes, section_start, SECTION_SIZE)?;
    if u32_at(first, 4) != 0 {
        return None;
    }
    let count = match u16_at(header, 60) {
        0 => u64_at(first, 32),
        value => u64::from(value),
    };
    let names = match u16_at(header, 62) {
        EXTENDED_SECTION_INDEX => u64::from(u32_at(first, 40)),
        value => u64::from(value),
    };
    if count < 2 || names >= count {
        return None;
    }
    let sections = region(bytes, section_start, count.checked_mul(SECTION_SIZE)?)?;
    for section in sections.chunks_exact(SECTION_SIZE as usize).skip(1) {
        let kind = u32_at(section, 4);
        // SHT_NULL has no payload. SHT_NOBITS may have a memory size but no file bytes.
        if kind != 0 && kind != NOBITS {
            let start = u64_at(section, 24);
            let size = u64_at(section, 32);
            if size != 0 && start < HEADER_SIZE {
                return None;
            }
            region(bytes, start, size)?;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coff_requires_an_amd64_object_with_bounded_sections_and_tables() {
        let mut object = [0; 65];
        object[..2].copy_from_slice(&0x8664u16.to_le_bytes());
        object[2] = 1;
        object[36] = 5; // SizeOfRawData
        object[40] = 60; // PointerToRawData
        let target = TargetSpec::WindowsX64Msvc;
        assert!(object_matches_target(target, &object));
        for end in 0..object.len() {
            assert!(!object_matches_target(target, &object[..end]), "{end}");
        }
        for (offset, value) in [
            (0, 0),   // Different machine.
            (2, 2),   // Incomplete section table.
            (8, 63),  // Incomplete string table size.
            (16, 1),  // Optional image header.
            (18, 2),  // Executable image.
            (40, 59), // Raw data points into the section table.
            (52, 1),  // Missing relocation table.
        ] {
            let mut invalid = object;
            invalid[offset] = value;
            assert!(!object_matches_target(target, &invalid), "{offset}");
        }
        object[40] = 0;
        object[56] = 0x80; // An uninitialized section needs no file bytes.
        assert!(object_matches_target(target, &object[..60]));
    }

    #[test]
    fn elf_requires_a_little_endian_relocatable_object_with_bounded_sections() {
        let mut object = [0; 193];
        object[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        object[16] = 1;
        object[18] = 62;
        object[20] = 1;
        object[40] = 64;
        object[52] = 64;
        object[58] = 64;
        object[60] = 2;
        object[132] = 1; // SHT_PROGBITS
        object[152] = 192;
        object[160] = 1;
        let target = TargetSpec::LinuxX64Gnu;
        assert!(object_matches_target(target, &object));
        for end in 0..object.len() {
            assert!(!object_matches_target(target, &object[..end]), "{end}");
        }
        for (offset, value) in [
            (5, 2),    // Wrong endianness.
            (16, 2),   // Executable image.
            (18, 3),   // Wrong machine.
            (32, 64),  // Unexpected program header table.
            (47, 255), // Section table offset outside the file.
            (62, 2),   // Invalid string table index.
            (160, 2),  // Section extends past the final byte.
        ] {
            let mut invalid = object;
            invalid[offset] = value;
            assert!(!object_matches_target(target, &invalid), "{offset}");
        }
        object[132] = 8; // SHT_NOBITS has a size in memory only.
        assert!(object_matches_target(target, &object[..192]));
    }
}
