//! A small JSON reader, enough for GitHub's answers about releases
//! (`crate::update`): the launcher keeps to no networking or JSON libraries.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

impl Value {
    /// A field of an object.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(m) => m.get(key),
            _ => None,
        }
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn num(&self, key: &str) -> Option<f64> {
        match self.get(key)? {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        match self.get(key)? {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn array(&self, key: &str) -> &[Value] {
        match self.get(key) {
            Some(Value::Array(a)) => a,
            _ => &[],
        }
    }
}

/// The value a text holds, if it is JSON (nothing but spaces after it).
pub fn parse(text: &str) -> Option<Value> {
    let mut p = Parser { s: text.as_bytes(), at: 0, depth: 0 };
    let v = p.value()?;
    p.space();
    (p.at == p.s.len()).then_some(v)
}

struct Parser<'a> {
    s: &'a [u8],
    at: usize,
    depth: u32,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.at < self.s.len() && matches!(self.s[self.at], b' ' | b'\t' | b'\n' | b'\r') {
            self.at += 1;
        }
    }

    fn eat(&mut self, word: &[u8]) -> bool {
        if self.s[self.at..].starts_with(word) {
            self.at += word.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> Option<Value> {
        self.space();
        // Deep nesting is no answer of GitHub's: stop well before the stack would.
        if self.depth > 128 {
            return None;
        }
        match *self.s.get(self.at)? {
            b'{' => {
                self.at += 1;
                self.depth += 1;
                let mut m = BTreeMap::new();
                self.space();
                if !self.eat(b"}") {
                    loop {
                        self.space();
                        let k = self.string()?;
                        self.space();
                        if !self.eat(b":") {
                            return None;
                        }
                        let v = self.value()?;
                        m.insert(k, v);
                        self.space();
                        if self.eat(b",") {
                            continue;
                        }
                        if self.eat(b"}") {
                            break;
                        }
                        return None;
                    }
                }
                self.depth -= 1;
                Some(Value::Object(m))
            }
            b'[' => {
                self.at += 1;
                self.depth += 1;
                let mut a = Vec::new();
                self.space();
                if !self.eat(b"]") {
                    loop {
                        a.push(self.value()?);
                        self.space();
                        if self.eat(b",") {
                            continue;
                        }
                        if self.eat(b"]") {
                            break;
                        }
                        return None;
                    }
                }
                self.depth -= 1;
                Some(Value::Array(a))
            }
            b'"' => self.string().map(Value::String),
            b't' => self.eat(b"true").then_some(Value::Bool(true)),
            b'f' => self.eat(b"false").then_some(Value::Bool(false)),
            b'n' => self.eat(b"null").then_some(Value::Null),
            _ => self.number(),
        }
    }

    fn number(&mut self) -> Option<Value> {
        let start = self.at;
        while self.at < self.s.len() && matches!(self.s[self.at], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
            self.at += 1;
        }
        std::str::from_utf8(&self.s[start..self.at]).ok()?.parse().ok().map(Value::Number)
    }

    fn hex4(&mut self) -> Option<u32> {
        let h = std::str::from_utf8(self.s.get(self.at..self.at + 4)?).ok()?;
        self.at += 4;
        u32::from_str_radix(h, 16).ok()
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat(b"\"") {
            return None;
        }
        let mut out = Vec::new();
        loop {
            let c = *self.s.get(self.at)?;
            self.at += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.s.get(self.at)?;
                    self.at += 1;
                    let ch = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let hi = self.hex4()?;
                            let code = if (0xD800..0xDC00).contains(&hi) && self.eat(b"\\u") {
                                let lo = self.hex4()?;
                                0x10000 + ((hi - 0xD800) << 10) + (lo.checked_sub(0xDC00)? & 0x3FF)
                            } else {
                                hi
                            };
                            char::from_u32(code).unwrap_or('\u{FFFD}')
                        }
                        _ => return None,
                    };
                    let mut b = [0; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut b).as_bytes());
                }
                _ => out.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_release_answer() {
        let text = r#"{"tag_name":"v0.2.0","draft":false,"prerelease":false,"name":"Launcher 0.2.0",
            "body":"Line one\r\nCafé 😀 \"quoted\"",
            "assets":[{"name":"a.exe","size":123,"browser_download_url":"https://x/a.exe","digest":"sha256:ab"}, {"name":"b","size":1.5e3}],
            "author":null}"#;
        let v = parse(text).unwrap();
        assert_eq!(v.str("tag_name"), Some("v0.2.0"));
        assert_eq!(v.bool("draft"), Some(false));
        assert_eq!(v.str("body"), Some("Line one\r\nCafé 😀 \"quoted\""));
        let a = v.array("assets");
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].num("size"), Some(123.0));
        assert_eq!(a[1].num("size"), Some(1500.0));
        assert_eq!(v.get("author"), Some(&Value::Null));
        assert!(v.array("missing").is_empty());
    }

    #[test]
    fn refuses_what_is_not_json() {
        for bad in ["", "{", r#"{"a":}"#, r#"{"a":1,}"#, "[1 2]", r#""\x""#, "{} x", &"[".repeat(500)] {
            assert!(parse(bad).is_none(), "{bad:.20}");
        }
        assert_eq!(parse(" [ ] "), Some(Value::Array(vec![])));
    }
}
