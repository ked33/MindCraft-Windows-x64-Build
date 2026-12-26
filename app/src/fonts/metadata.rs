//! Read only the SFNT directory and tables used to identify a font.
//! TTC/OTC table offsets are absolute, even for faces after the first one.
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use ttf_parser::{Face, RawFace, RawFaceTables, Tag};

pub(super) fn visit(path: &Path, visit_face: impl FnMut(u32, &Face<'_>)) {
    let Ok(mut file) = File::open(path) else { return };
    let Ok(meta) = file.metadata() else { return };
    if meta.is_file() && meta.len() <= super::MAX_FONT_BYTES {
        scan(&mut file, meta.len(), visit_face);
    }
}

fn scan(
    file: &mut (impl Read + Seek),
    len: u64,
    mut visit_face: impl FnMut(u32, &Face<'_>),
) {
    let mut header = [0; 12];
    if file.read_exact(&mut header).is_err() {
        return;
    }
    if let Some(count) = ttf_parser::fonts_in_collection(&header) {
        if count > 1024 || 12 + u64::from(count) * 4 > len {
            return;
        }
        let mut offsets = vec![0; count as usize * 4];
        if file.read_exact(&mut offsets).is_err() {
            return;
        }
        for (index, bytes) in offsets.chunks_exact(4).enumerate() {
            let offset = u32::from_be_bytes(bytes.try_into().unwrap());
            if u64::from(offset) < 12 + offsets.len() as u64
                || file.seek(SeekFrom::Start(offset.into())).is_err()
                || file.read_exact(&mut header).is_err()
            {
                continue;
            }
            read_face(file, len, header, |face| visit_face(index as u32, face));
        }
    } else {
        read_face(file, len, header, |face| visit_face(0, face));
    }
}

fn read_face(
    file: &mut (impl Read + Seek),
    len: u64,
    header: [u8; 12],
    visit_face: impl FnOnce(&Face<'_>),
) -> Option<()> {
    let count = u16::from_be_bytes([header[4], header[5]]) as usize;
    if count > 4096 || &header[..4] == b"ttcf" {
        return None;
    }
    let mut directory = vec![0; 12 + count * 16];
    directory[..12].copy_from_slice(&header);
    file.read_exact(&mut directory[12..]).ok()?;
    let raw = RawFace::parse(&directory, 0).ok()?;
    let mut tables = std::collections::BTreeMap::new();
    let mut budget = 8 * 1024 * 1024usize;
    for record in raw.table_records {
        if !matches!(&record.tag.to_bytes(), b"head" | b"hhea" | b"maxp" | b"cmap" | b"name" | b"OS/2" | b"post") {
            continue;
        }
        let start = u64::from(record.offset);
        if start + u64::from(record.length) > len || tables.contains_key(&record.tag) {
            return None;
        }
        budget = budget.checked_sub(record.length as usize)?;
        let mut bytes = vec![0; record.length as usize];
        file.seek(SeekFrom::Start(start)).ok()?;
        file.read_exact(&mut bytes).ok()?;
        tables.insert(record.tag, bytes);
    }
    let table = |tag: &[u8; 4]| tables.get(&Tag::from_bytes(tag)).map(Vec::as_slice);
    let face = Face::from_raw_tables(RawFaceTables {
        head: table(b"head")?,
        hhea: table(b"hhea")?,
        maxp: table(b"maxp")?,
        cmap: table(b"cmap"),
        name: table(b"name"),
        os2: table(b"OS/2"),
        post: table(b"post"),
        ..Default::default()
    }).ok()?;
    visit_face(&face);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const FONT: &[u8] = include_bytes!("../../lucide.ttf");

    #[test]
    fn standalone_and_collection_metadata_match_the_full_face() {
        let full = Face::parse(FONT, 0).unwrap();
        let mut collection = b"ttcf\0\x01\0\0\0\0\0\x02".to_vec();
        // A bad first face must not hide a valid second face.
        collection.extend_from_slice(&u32::MAX.to_be_bytes());
        collection.extend_from_slice(&20u32.to_be_bytes());
        collection.extend_from_slice(FONT);
        let count = u16::from_be_bytes([FONT[4], FONT[5]]) as usize;
        for record in collection[32..32 + count * 16].chunks_exact_mut(16) {
            let offset = u32::from_be_bytes(record[8..12].try_into().unwrap());
            record[8..12].copy_from_slice(&(offset + 20).to_be_bytes());
        }
        for (index, bytes) in [(0, FONT), (1, collection.as_slice())] {
            let mut seen = Vec::new();
            scan(&mut Cursor::new(bytes), bytes.len() as u64, |i, face| {
                seen.push(i);
                assert_eq!(super::super::family_names(face), super::super::family_names(&full));
                assert_eq!(face.glyph_index('\u{e0f8}'), full.glyph_index('\u{e0f8}'));
                assert_eq!(face.is_bold(), full.is_bold());
                assert_eq!(face.is_italic(), full.is_italic());
                assert_eq!(face.is_regular(), full.is_regular());
                assert!(face.tables().glyf.is_none());
            });
            assert_eq!(seen, [index]);
        }
    }

    #[test]
    fn rejects_truncated_directories_and_out_of_bounds_tables() {
        for bytes in [&FONT[..13], &FONT[..FONT.len() / 8], b"ttcf\0\x01\0\0\xff\xff\xff\xff"] {
            scan(&mut Cursor::new(bytes), bytes.len() as u64, |_, _| panic!("invalid font accepted"));
        }
    }
}
