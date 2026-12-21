//! Text to phonemes: dictionaries first (20,000 common words plus hand-tuned
//! exceptions), then suffix stripping, then letter-to-sound rules for
//! anything unknown. The data files live in `data/` and are compiled in.

use crate::markup::{PauseKind, Token};
use crate::phonemes::{find, PHONEMES};
use std::collections::HashMap;

/// (phoneme index, stressed)
pub type Ph = (usize, bool);

struct Rule {
    left: Vec<u8>,
    pat: Vec<u8>,
    right: Vec<u8>,
    out: Vec<Ph>,
}

pub struct Reciter {
    dict: HashMap<String, Vec<Ph>>,
    rules: Vec<Vec<Rule>>, // indexed by first letter of the match
}

const LETTERS: [&str; 26] = [
    "EY1", "B IY1", "S IY1", "D IY1", "IY1", "EH1 F", "JH IY1", "EY1 CH", "AY1", "JH EY1", "K EY1",
    "EH1 L", "EH1 M", "EH1 N", "OW1", "P IY1", "K Y UW1", "AA1 R", "EH1 S", "T IY1", "Y UW1",
    "V IY1", "D AH1 B AX L Y UW", "EH1 K S", "W AY1", "Z IY1",
];

/// Parse "HH EH1 L OW" into phonemes.
pub fn parse_phs(s: &str) -> Result<Vec<Ph>, String> {
    let mut out = Vec::new();
    for tok in s.split_whitespace() {
        let up = tok.to_ascii_uppercase();
        let (name, stress) = match up.as_bytes().last() {
            Some(d) if d.is_ascii_digit() => (&up[..up.len() - 1], *d != b'0'),
            _ => (&up[..], false),
        };
        match find(name) {
            Some(id) => out.push((id, stress)),
            None => return Err(format!("unknown phoneme '{tok}'")),
        }
    }
    Ok(out)
}

fn is_v(c: u8) -> bool {
    matches!(c, b'a' | b'e' | b'i' | b'o' | b'u' | b'y')
}
fn is_c(c: u8) -> bool {
    c.is_ascii_lowercase() && !is_v(c)
}
fn sym(p: u8, c: u8) -> bool {
    match p {
        b'#' => is_v(c),
        b'^' => is_c(c),
        b'+' => matches!(c, b'e' | b'i' | b'y'),
        _ => p == c,
    }
}
fn fwd(t: &[u8], pos: usize, pat: &[u8]) -> bool {
    let Some((&p, rest)) = pat.split_first() else { return true };
    if p == b':' {
        let mut q = pos;
        loop {
            if fwd(t, q, rest) {
                return true;
            }
            if q < t.len() && is_c(t[q]) {
                q += 1;
            } else {
                return false;
            }
        }
    }
    pos < t.len() && sym(p, t[pos]) && fwd(t, pos + 1, rest)
}
fn back(t: &[u8], pos: isize, pat: &[u8]) -> bool {
    let Some((&p, rest)) = pat.split_last() else { return true };
    if p == b':' {
        let mut q = pos;
        loop {
            if back(t, q, rest) {
                return true;
            }
            if q >= 0 && is_c(t[q as usize]) {
                q -= 1;
            } else {
                return false;
            }
        }
    }
    pos >= 0 && sym(p, t[pos as usize]) && back(t, pos - 1, rest)
}

impl Default for Reciter {
    fn default() -> Self {
        Self::new()
    }
}

impl Reciter {
    pub fn new() -> Self {
        let mut r = Reciter { dict: HashMap::new(), rules: (0..26).map(|_| Vec::new()).collect() };
        // common.txt is generated from the CMU dictionary; dict.txt is hand-tuned and wins
        r.add_dict(include_str!("../data/common.txt")).expect("built-in common words");
        r.add_dict(include_str!("../data/dict.txt")).expect("built-in dictionary");
        r.add_rules(include_str!("../data/rules.txt")).expect("built-in rules");
        r
    }

    /// Add `word=PHONEMES` lines. Later entries replace earlier ones.
    pub fn add_dict(&mut self, text: &str) -> Result<(), String> {
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            let (w, p) = line.split_once('=').ok_or_else(|| format!("dict line {}: missing '='", n + 1))?;
            let phs = parse_phs(p).map_err(|e| format!("dict line {}: {e}", n + 1))?;
            self.dict.insert(w.trim().to_ascii_lowercase(), phs);
        }
        Ok(())
    }

    fn add_rules(&mut self, text: &str) -> Result<(), String> {
        for (n, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with(';') {
                continue;
            }
            let err = || format!("rules line {}: expected left[match]right=PHONEMES", n + 1);
            let (ctx, out) = line.split_once('=').ok_or_else(err)?;
            let (left, rest) = ctx.split_once('[').ok_or_else(err)?;
            let (pat, right) = rest.split_once(']').ok_or_else(err)?;
            let first = *pat.as_bytes().first().ok_or_else(err)?;
            if !first.is_ascii_lowercase() {
                return Err(err());
            }
            self.rules[(first - b'a') as usize].push(Rule {
                left: left.as_bytes().to_vec(),
                pat: pat.as_bytes().to_vec(),
                right: right.as_bytes().to_vec(),
                out: parse_phs(out).map_err(|e| format!("rules line {}: {e}", n + 1))?,
            });
        }
        Ok(())
    }

    /// Letter-to-sound rules only, for a lower-case a-z word. Used when the
    /// dictionaries don't know the word.
    pub fn by_rules(&self, w: &str) -> Vec<Ph> {
        let t = format!(" {w} ").into_bytes();
        let mut out = Vec::new();
        let mut i = 1;
        while i + 1 < t.len() {
            let c = t[i];
            let mut step = 1;
            if c.is_ascii_lowercase() {
                for r in &self.rules[(c - b'a') as usize] {
                    if t[i..].starts_with(&r.pat)
                        && fwd(&t, i + r.pat.len(), &r.right)
                        && back(&t, i as isize - 1, &r.left)
                    {
                        out.extend_from_slice(&r.out);
                        step = r.pat.len();
                        break;
                    }
                }
            }
            i += step;
        }
        if let Some(p) = out.iter_mut().find(|p| PHONEMES[p.0].vowel) {
            p.1 = true;
        }
        out
    }

    /// Dictionary word plus a regular ending (plays, wanted, going, quickly).
    fn by_stem(&self, w: &str) -> Option<Vec<Ph>> {
        let name = |p: &Ph| PHONEMES[p.0].name;
        let ph = |s: &str| (find(s).unwrap(), false);
        for suf in ["ing", "ed", "s", "ly", "er"] {
            if !w.ends_with(suf) || w.len() <= suf.len() + 1 {
                continue;
            }
            let stem = &w[..w.len() - suf.len()];
            let sb = stem.as_bytes();
            let mut cands = vec![format!("{stem}e"), stem.to_string()];
            if sb.len() > 2 && sb[sb.len() - 1] == sb[sb.len() - 2] && is_c(sb[sb.len() - 1]) {
                cands.push(stem[..stem.len() - 1].to_string());
            }
            if suf == "s" {
                cands.remove(0);
            }
            for c in cands {
                let Some(base) = self.dict.get(&c) else { continue };
                let mut out = base.clone();
                let last = out.last().map(name).unwrap_or("");
                match suf {
                    "ing" => out.extend([ph("IH"), ph("NG")]),
                    "ly" => out.extend([ph("L"), ph("IY")]),
                    "er" => out.push(ph("ER")),
                    "s" => match last {
                        "S" | "Z" | "SH" | "ZH" | "CH" | "JH" => out.extend([ph("IH"), ph("Z")]),
                        "P" | "T" | "K" | "F" | "TH" => out.push(ph("S")),
                        _ => out.push(ph("Z")),
                    },
                    _ => match last {
                        "T" | "D" => out.extend([ph("IH"), ph("D")]),
                        "P" | "K" | "F" | "TH" | "S" | "SH" | "CH" => out.push(ph("T")),
                        _ => out.push(ph("D")),
                    },
                }
                return Some(out);
            }
        }
        None
    }

    /// Phonemes for one word.
    pub fn word(&self, word: &str) -> Vec<Ph> {
        let lower = word.to_lowercase().replace('\u{2019}', "'");
        if let Some(p) = self.dict.get(&lower) {
            return p.clone();
        }
        let w: String = lower.chars().filter(|c| c.is_ascii_lowercase()).collect();
        if w.is_empty() {
            return Vec::new();
        }
        if let Some(p) = self.dict.get(&w) {
            return p.clone();
        }
        // single letters and vowel-less words (tv, dj, html) are spelled out
        if w.len() == 1 || !w.bytes().any(is_v) {
            return w.bytes().flat_map(|b| parse_phs(LETTERS[(b - b'a') as usize]).unwrap()).collect();
        }
        self.by_stem(&w).unwrap_or_else(|| self.by_rules(&w))
    }

    fn push_word(&self, w: &str, out: &mut Vec<Token>, words: &mut Vec<String>) {
        let phs = self.word(w);
        if phs.is_empty() {
            return;
        }
        out.push(Token::Word(words.len() as u32));
        words.push(w.to_lowercase());
        out.extend(phs.into_iter().map(|(id, stress)| Token::Phon { id, stress }));
    }

    fn push_number(&self, s: &str, out: &mut Vec<Token>, words: &mut Vec<String>) {
        let clean = s.replace(',', "");
        let (int, frac) = match clean.split_once('.') {
            Some((a, b)) => (a, Some(b)),
            None => (&clean[..], None),
        };
        match int.parse::<u64>() {
            Ok(n) if int.len() <= 15 => {
                for w in number_words(n) {
                    self.push_word(&w, out, words);
                }
            }
            _ => {
                for d in int.bytes() {
                    self.push_word(ONES[(d - b'0') as usize], out, words);
                }
            }
        }
        if let Some(f) = frac {
            self.push_word("point", out, words);
            for d in f.bytes().filter(u8::is_ascii_digit) {
                self.push_word(ONES[(d - b'0') as usize], out, words);
            }
        }
    }

    /// Turn plain text into tokens.
    pub fn text(&self, text: &str, out: &mut Vec<Token>, words: &mut Vec<String>) {
        let ch: Vec<char> = text.chars().collect();
        let mut i = 0;
        while i < ch.len() {
            let c = ch[i];
            if c.is_ascii_alphabetic() {
                let s = i;
                while i < ch.len() && (ch[i].is_ascii_alphabetic() || ch[i] == '\'' || ch[i] == '\u{2019}') {
                    i += 1;
                }
                let w: String = ch[s..i].iter().collect();
                self.push_word(&w, out, words);
                continue;
            }
            if c.is_ascii_digit() {
                let s = i;
                while i < ch.len()
                    && (ch[i].is_ascii_digit()
                        || ((ch[i] == ',' || ch[i] == '.') && i + 1 < ch.len() && ch[i + 1].is_ascii_digit()))
                {
                    i += 1;
                }
                let n: String = ch[s..i].iter().collect();
                self.push_number(&n, out, words);
                continue;
            }
            match c {
                '.' | ';' => out.push(Token::Pause(PauseKind::Period)),
                '!' => out.push(Token::Pause(PauseKind::Exclaim)),
                '?' => out.push(Token::Pause(PauseKind::Question)),
                ',' | ':' | '\u{2014}' | '\u{2013}' => out.push(Token::Pause(PauseKind::Comma)),
                '&' => self.push_word("and", out, words),
                '%' => self.push_word("percent", out, words),
                '+' => self.push_word("plus", out, words),
                '=' => self.push_word("equals", out, words),
                '@' => self.push_word("at", out, words),
                '$' => self.push_word("dollars", out, words),
                _ => {}
            }
            i += 1;
        }
    }
}

const ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// 1234 -> ["one", "thousand", "two", "hundred", "thirty", "four"]
pub fn number_words(n: u64) -> Vec<String> {
    fn under_1000(n: u64, out: &mut Vec<String>) {
        if n >= 100 {
            out.push(ONES[(n / 100) as usize].into());
            out.push("hundred".into());
        }
        let r = n % 100;
        if r >= 20 {
            out.push(TENS[(r / 10) as usize].into());
            if r % 10 > 0 {
                out.push(ONES[(r % 10) as usize].into());
            }
        } else if r > 0 {
            out.push(ONES[r as usize].into());
        }
    }
    if n == 0 {
        return vec!["zero".into()];
    }
    let mut out = Vec::new();
    let scales = [(1_000_000_000_000u64, "trillion"), (1_000_000_000, "billion"), (1_000_000, "million"), (1000, "thousand")];
    let mut n = n;
    for (v, name) in scales {
        if n >= v {
            under_1000(n / v % 1000, &mut out);
            out.push(name.into());
            n %= v;
        }
    }
    under_1000(n, &mut out);
    out
}
