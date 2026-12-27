//! Canonical 5-bit word identities: A=1, ..., Z=26. Length and padding are explicit.
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodingError(pub &'static str);
impl fmt::Display for EncodingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for EncodingError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WordId {
    letters: u16,
    packed: Box<[u8]>,
}
impl WordId {
    pub fn encode(word: &str) -> Result<Self, EncodingError> {
        if word.is_empty()
            || word.len() > u16::MAX as usize
            || !word.bytes().all(|b| b.is_ascii_alphabetic())
        {
            return Err(EncodingError("word must contain 1–65535 ASCII letters"));
        }
        let mut bytes = vec![0u8; (word.len() * 5).div_ceil(8)];
        for (i, b) in word.bytes().enumerate() {
            let code = b.to_ascii_uppercase() - b'A' + 1;
            for bit in 0..5 {
                if code & (1 << (4 - bit)) != 0 {
                    let offset = i * 5 + bit;
                    bytes[offset / 8] |= 1 << (7 - offset % 8);
                }
            }
        }
        Ok(Self {
            letters: word.len() as u16,
            packed: bytes.into_boxed_slice(),
        })
    }
    pub fn from_packed(letters: u16, packed: Vec<u8>) -> Result<Self, EncodingError> {
        let bits = usize::from(letters) * 5;
        if letters == 0 || packed.len() != bits.div_ceil(8) {
            return Err(EncodingError("invalid packed record length"));
        }
        if (bits..packed.len() * 8).any(|i| packed[i / 8] & (1 << (7 - i % 8)) != 0) {
            return Err(EncodingError("noncanonical padding"));
        }
        let id = Self {
            letters,
            packed: packed.into_boxed_slice(),
        };
        if (0..usize::from(letters)).any(|i| !(1..=26).contains(&id.code(i))) {
            return Err(EncodingError("reserved letter code"));
        }
        Ok(id)
    }
    fn code(&self, index: usize) -> u8 {
        let mut result = 0;
        for bit in 0..5 {
            let offset = index * 5 + bit;
            result = (result << 1) | ((self.packed[offset / 8] >> (7 - offset % 8)) & 1);
        }
        result
    }
    pub fn decode(&self) -> String {
        (0..usize::from(self.letters))
            .map(|i| char::from(b'A' + self.code(i) - 1))
            .collect()
    }
    pub fn bits(&self) -> String {
        (0..usize::from(self.letters) * 5)
            .map(|i| {
                if self.packed[i / 8] & (1 << (7 - i % 8)) == 0 {
                    '0'
                } else {
                    '1'
                }
            })
            .collect()
    }
    pub fn from_bits(bits: &str) -> Result<Self, EncodingError> {
        if bits.is_empty()
            || !bits.len().is_multiple_of(5)
            || bits.len() / 5 > u16::MAX as usize
            || !bits.bytes().all(|b| b == b'0' || b == b'1')
        {
            return Err(EncodingError(
                "expected binary string with 5 bits per letter",
            ));
        }
        let mut packed = vec![0; bits.len().div_ceil(8)];
        for (i, b) in bits.bytes().enumerate() {
            if b == b'1' {
                packed[i / 8] |= 1 << (7 - i % 8);
            }
        }
        Self::from_packed((bits.len() / 5) as u16, packed)
    }
    pub fn letters(&self) -> u16 {
        self.letters
    }
    pub fn packed(&self) -> &[u8] {
        &self.packed
    }
}
