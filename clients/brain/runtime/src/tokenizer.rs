//! Deterministic byte-fallback tokenizer with greedy vocabulary matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tokenizer { vocab: Vec<Vec<u8>>, max_token_bytes: usize }
impl Tokenizer {
    pub fn byte_fallback() -> Self {
        Self { vocab: (0u16..=255).map(|b| vec![b as u8]).collect(), max_token_bytes: 1 }
    }
    pub fn from_vocabulary(vocab: Vec<Vec<u8>>) -> Result<Self, String> {
        if vocab.len() < 256 { return Err("vocabulary must include 256 byte fallback tokens".into()); }
        for (i, token) in vocab.iter().take(256).enumerate() {
            if token.as_slice() != [i as u8] { return Err("first 256 tokens must be ordered byte values".into()); }
        }
        if vocab.iter().any(Vec::is_empty) { return Err("empty vocabulary token".into()); }
        let max_token_bytes = vocab.iter().map(Vec::len).max().unwrap_or(1);
        Ok(Self { vocab, max_token_bytes })
    }
    pub fn encode(&self, text: &str) -> Vec<u32> {
        let bytes = text.as_bytes(); let mut out = Vec::new(); let mut offset = 0;
        while offset < bytes.len() {
            let mut best: Option<(usize, usize)> = None;
            for (id, token) in self.vocab.iter().enumerate().skip(256) {
                if token.len() <= self.max_token_bytes.min(bytes.len()-offset)
                    && bytes[offset..offset+token.len()] == token[..]
                    && best.map_or(true, |(len, _)| token.len() > len) {
                    best = Some((token.len(), id));
                }
            }
            let (len, id) = best.unwrap_or((1, bytes[offset] as usize));
            out.push(id as u32); offset += len;
        }
        out
    }
    pub fn decode(&self, ids: &[u32]) -> Result<String, String> {
        let mut bytes=Vec::new();
        for id in ids { bytes.extend_from_slice(self.vocab.get(*id as usize).ok_or_else(|| format!("unknown token {id}"))?); }
        String::from_utf8(bytes).map_err(|e| e.to_string())
    }
    pub fn vocab_size(&self) -> usize { self.vocab.len() }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn byte_fallback_round_trips_utf8() {
        let t=Tokenizer::byte_fallback(); let s="Freefall বাংলা Android";
        assert_eq!(t.decode(&t.encode(s)).unwrap(),s);
    }
    #[test] fn greedy_vocabulary_match() {
        let mut v=(0u16..=255).map(|b|vec![b as u8]).collect::<Vec<_>>();
        v.push(b"freefall".to_vec()); let t=Tokenizer::from_vocabulary(v).unwrap();
        assert_eq!(t.encode("freefall"),vec![256]);
    }
}
