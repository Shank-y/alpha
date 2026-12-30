//! The general English vocabulary is deliberately independent of executable commands.
use crate::encoding::WordId;
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Read, Write},
    path::Path,
};
const MAGIC: &[u8; 8] = b"ALPHAV01";
#[derive(Debug, Default)]
pub struct Vocabulary {
    words: Vec<WordId>,
}
impl Vocabulary {
    pub fn from_words<'a>(words: impl IntoIterator<Item = &'a str>) -> Self {
        let unique: BTreeSet<_> = words
            .into_iter()
            .filter_map(|w| WordId::encode(w.trim()).ok())
            .collect();
        Self {
            words: unique.into_iter().collect(),
        }
    }
    pub fn from_directory(dir: &Path) -> io::Result<Self> {
        let mut unique = BTreeSet::new();
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().and_then(|e| e.to_str()) != Some("txt") {
                continue;
            }
            for line in fs::read_to_string(path)?.lines() {
                let word = line.trim();
                if word.is_empty() {
                    continue;
                }
                unique.insert(
                    WordId::encode(word)
                        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?,
                );
            }
        }
        Ok(Self {
            words: unique.into_iter().collect(),
        })
    }
    pub fn len(&self) -> usize {
        self.words.len()
    }
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
    pub fn contains(&self, word: &str) -> bool {
        WordId::encode(word).is_ok_and(|id| self.words.binary_search(&id).is_ok())
    }
    pub fn identities(&self) -> impl Iterator<Item = &WordId> {
        self.words.iter()
    }
    pub fn write(&self, mut writer: impl Write) -> io::Result<()> {
        if self.words.len() > 2_000_000 || self.words.iter().any(|id| id.letters() > 1024) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "vocabulary exceeds v1 safety limits",
            ));
        }
        writer.write_all(MAGIC)?;
        let count = u32::try_from(self.words.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "too many words"))?;
        writer.write_all(&count.to_le_bytes())?;
        for id in &self.words {
            writer.write_all(&id.letters().to_le_bytes())?;
            writer.write_all(id.packed())?;
        }
        Ok(())
    }
    pub fn read(mut reader: impl Read) -> io::Result<Self> {
        let invalid = |s: &'static str| io::Error::new(io::ErrorKind::InvalidData, s);
        let mut magic = [0; 8];
        reader.read_exact(&mut magic)?;
        if &magic != MAGIC {
            return Err(invalid("not an Alpha vocabulary v1 file"));
        }
        let mut count = [0; 4];
        reader.read_exact(&mut count)?;
        let count = u32::from_le_bytes(count);
        // Limit corrupt/untrusted input; v1 supports at most 2 million words and 1024 letters/word.
        if count > 2_000_000 {
            return Err(invalid("word count exceeds v1 safety limit"));
        }
        let mut words = Vec::new();
        for _ in 0..count {
            let mut length = [0; 2];
            reader.read_exact(&mut length)?;
            let length = u16::from_le_bytes(length);
            if length == 0 || length > 1024 {
                return Err(invalid("invalid vocabulary word length"));
            }
            let mut packed = vec![0; (usize::from(length) * 5).div_ceil(8)];
            reader.read_exact(&mut packed)?;
            let id = WordId::from_packed(length, packed)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            if words.last().is_some_and(|last| last >= &id) {
                return Err(invalid("duplicate or unsorted word identity"));
            }
            words.push(id);
        }
        let mut tail = [0];
        if reader.read(&mut tail)? != 0 {
            return Err(invalid("unexpected trailing bytes"));
        }
        Ok(Self { words })
    }
}
