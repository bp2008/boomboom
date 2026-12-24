//! The names of all functions of a program, in a few hundred kilobytes at the end of its own file.
//!
//! Windows keeps them in a separate file many times larger than the game, which nobody would have at
//! hand when the game crashes. The list is made from the linker's map file, see `main.rs`.
#![forbid(unsafe_code)]

use std::{collections::HashSet, fs::File, io, io::Read, io::Seek, io::SeekFrom, path::Path};

const MARK: &[u8; 8] = b"BMBRSYM1";
/// The length of the list, then [`MARK`].
const TAIL: usize = 16;

/// Distances from the start of the program in memory, in rising order, with their names.
#[derive(Default, Debug, PartialEq)]
pub struct Symbols(Vec<(u32, String)>);

impl Symbols {
    /// Reads what a linker writes with /MAP: first the sections as `section:offset length name class`, then
    /// what is in them as `section:offset name address object`. Only Microsoft's marks functions with an
    /// `f` before the object, so they are told by the class of their section.
    pub fn from_map(text: &str) -> Self {
        let hex = |t: &str| u64::from_str_radix(t, 16).ok();
        let base = text.lines().find_map(|l| hex(l.trim().strip_prefix("Preferred load address is ")?)).unwrap_or(0);
        let section = |place: &str| place.split_once(':').map(|(section, _)| section.to_string());
        let code: HashSet<String> = text
            .lines()
            .filter_map(|line| match line.split_whitespace().collect::<Vec<_>>()[..] {
                [place, _, _, "CODE"] => section(place),
                _ => None,
            })
            .collect();
        let mut found: Vec<(u32, String)> = text
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let (place, name, address, _object) = (words.next()?, words.next()?, words.next()?, words.next()?);
                let is_function = code.contains(&section(place)?);
                Some((u32::try_from(hex(address)?.checked_sub(base)?).ok().filter(|_| is_function)?, name.to_string()))
            })
            .collect();
        found.sort();
        found.dedup_by_key(|f| f.0);
        Symbols(found)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The function at `address` and how far into it that is.
    pub fn find(&self, address: u32) -> Option<(String, u32)> {
        let (start, name) = &self.0[self.0.partition_point(|f| f.0 <= address).checked_sub(1)?];
        Some((format!("{:#}", rustc_demangle::demangle(name)), address - start))
    }

    /// What to put at the end of the program.
    pub fn pack(&self) -> Vec<u8> {
        let mut plain = vec![];
        let mut last = 0;
        for (start, _) in &self.0 {
            let mut step = start - last;
            last = *start;
            while step >= 0x80 {
                plain.push(step as u8 | 0x80);
                step >>= 7;
            }
            plain.push(step as u8);
        }
        for (_, name) in &self.0 {
            plain.extend_from_slice(name.as_bytes());
            plain.push(b'\n');
        }
        let mut packed = (self.0.len() as u32).to_le_bytes().to_vec();
        packed.extend(miniz_oxide::deflate::compress_to_vec(&plain, 9));
        let length = packed.len() as u64;
        packed.extend_from_slice(&length.to_le_bytes());
        packed.extend_from_slice(MARK);
        packed
    }

    fn unpack(packed: &[u8]) -> Option<Self> {
        let (count, packed) = packed.split_first_chunk()?;
        let plain = miniz_oxide::inflate::decompress_to_vec_with_limit(packed, 1 << 28).ok()?;
        let mut rest = plain.iter();
        let mut last = 0u32;
        let mut starts = vec![];
        for _ in 0..u32::from_le_bytes(*count) {
            let mut step = 0u32;
            for shift in (0..32).step_by(7) {
                let byte = *rest.next()?;
                step |= u32::from(byte & 0x7f) << shift;
                if byte < 0x80 {
                    break;
                }
            }
            last = last.checked_add(step)?;
            starts.push(last);
        }
        let names = std::str::from_utf8(rest.as_slice()).ok()?;
        Some(Symbols(starts.into_iter().zip(names.lines().map(str::to_string)).collect()))
    }

    /// The list at the end of a program, if it has one.
    pub fn read(program: &Path) -> Option<Self> {
        let mut file = File::open(program).ok()?;
        let length = file.metadata().ok()?.len();
        let (start, end) = place(&mut file, length).ok()??;
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut packed = vec![0; (end - start) as usize];
        file.read_exact(&mut packed).ok()?;
        Self::unpack(&packed)
    }
}

/// From where to where the list goes, without its tail.
fn place(file: &mut File, length: u64) -> io::Result<Option<(u64, u64)>> {
    let Some(end) = length.checked_sub(TAIL as u64) else { return Ok(None) };
    file.seek(SeekFrom::Start(end))?;
    let mut tail = [0; TAIL];
    file.read_exact(&mut tail)?;
    let (size, mark) = tail.split_at(8);
    let size = u64::from_le_bytes(size.try_into().expect("eight bytes"));
    Ok((mark == MARK).then(|| end.checked_sub(size)).flatten().map(|start| (start, end)))
}

/// Adds the list to a program, in place of one it may already have.
pub fn attach(program: &Path, symbols: &Symbols) -> io::Result<usize> {
    let mut file = File::options().read(true).write(true).open(program)?;
    let length = file.metadata()?.len();
    let end = place(&mut file, length)?.map_or(length, |(start, _)| start);
    let packed = symbols.pack();
    file.set_len(end)?;
    file.seek(SeekFrom::Start(end))?;
    io::Write::write_all(&mut file, &packed)?;
    Ok(packed.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = " boomboom

 Timestamp is 6769 (Mon)

 Preferred load address is 0000000140000000

 Start         Length     Name                   Class
 0001:00000000 0244c6d0H .text                   CODE

  Address         Publics by Value              Rva+Base               Lib:Object

 0000:00000000       __ImageBase                0000000140000000     <linker-defined>
 0001:00000000       _ZN8boomboom4main17h0123456789abcdefE 0000000140001000 f   boomboom.o
 0001:00000400       memcpy                     0000000140001400 f   vcruntime:memcpy.obj
 0002:00000000       some_data                  0000000142450000     boomboom.o

 entry point at        0001:0244c000

 Static symbols

 0001:00000200       _RNvCs1234_7mycrate3foo    0000000140001200 f   boomboom.o
";

    #[test]
    fn finds_functions_after_a_round_trip() {
        let made = Symbols::from_map(MAP);
        // As Rust's own linker writes it.
        assert_eq!(Symbols::from_map(&MAP.replace(" f  ", "    ")), made);
        assert_eq!(made.len(), 3);
        let packed = made.pack();
        let back = Symbols::unpack(&packed[..packed.len() - TAIL]).unwrap();
        assert_eq!(back, made);
        assert_eq!(back.find(0x1010), Some(("boomboom::main".into(), 0x10)));
        assert_eq!(back.find(0x1200), Some(("mycrate::foo".into(), 0)));
        assert_eq!(back.find(0x9999).unwrap().0, "memcpy");
        assert_eq!(back.find(0x10), None);
    }

    #[test]
    fn replaces_an_older_list_and_leaves_the_program_alone() {
        let file = std::env::temp_dir().join(format!("boomboom-symbols-{}", std::process::id()));
        std::fs::write(&file, b"the program itself").unwrap();
        assert_eq!(Symbols::read(&file), None);
        let made = Symbols::from_map(MAP);
        attach(&file, &Symbols::default()).unwrap();
        attach(&file, &made).unwrap();
        let bytes = std::fs::read(&file).unwrap();
        assert_eq!(Symbols::read(&file), Some(made));
        std::fs::remove_file(&file).unwrap();
        assert!(bytes.starts_with(b"the program itself"));
        assert_eq!(bytes.windows(8).filter(|w| w == MARK).count(), 1);
    }

    #[test]
    fn damaged_lists_do_no_harm() {
        let packed = Symbols::from_map(MAP).pack();
        for end in 0..packed.len() - TAIL {
            _ = Symbols::unpack(&packed[..end]);
        }
        assert_eq!(Symbols::unpack(&[255; 40]), None);
    }
}
