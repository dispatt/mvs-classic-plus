//! A package's rows in a shared entry (a menu list, the bot trees' list, the podium) as an additive patch of the
//! entry's JSON: what [`diff`] finds between the base's entry and the entry with the package, and what [`apply`] lays
//! on the player's entry (the base's, or a mod layer's rebuild of it).
//!
//! A patch adds object members and array items; an item it adds is placed after the item it followed in the entry it
//! was made from (or first), found by value. A member or item the package changed rather than added is a guarded
//! replacement: it applies only where the entry still holds the value it replaced. Anything else is a conflict, and
//! the entry is not given.
//!
//! The JSON is read and written here, not by `serde_json`: object members keep their order and a number keeps its
//! text, so an entry the importer wrote (compact, as `JSON.stringify` prints it) comes back byte for byte.

use serde::{Deserialize, Serialize};

/// A JSON value as the entry holds it: members in their order, a number as its text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum J {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

/// The patch of one value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Patch {
    /// An object: members added (after the member named, or first), members patched.
    Obj { add: Vec<(Option<String>, String, J)>, at: Vec<(String, Patch)> },
    /// An array: runs of items added after the item given (or first), items patched (found by their old value).
    Arr { add: Vec<(Option<J>, Vec<J>)>, at: Vec<(J, Patch)> },
    /// The value replaced, where it still is `was`.
    Set { was: J, now: J },
}

// ---- reading and writing

/// A shared entry's JSON: the entry itself, or the header of a container entry whose body is empty (a 4-byte tag, a
/// u32 header length, the header, and zeros to a 16-byte boundary or none, `padded`: the bot trees' list and the
/// podium pad, the init bank does not).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Json(J),
    Header { tag: [u8; 4], padded: bool, json: J },
}

impl Entry {
    /// Reads an entry's bytes: `None` when they are neither.
    pub fn read(b: &[u8]) -> Option<Entry> {
        if b.first().is_some_and(|c| matches!(c, b'{' | b'[')) {
            return parse(b).map(Entry::Json);
        }
        let tag: [u8; 4] = b.get(..4)?.try_into().ok()?;
        let n = u32::from_le_bytes(b.get(4..8)?.try_into().ok()?) as usize;
        let head = b.get(8..8 + n)?;
        // (a body after the header is not a list of rows: not read)
        let padded = b.len() != 8 + n;
        if padded && (b.len() != (8 + n).next_multiple_of(16) || b[8 + n..].iter().any(|&z| z != 0)) {
            return None;
        }
        parse(head).map(|json| Entry::Header { tag, padded, json })
    }

    pub fn json(&self) -> &J {
        match self {
            Entry::Json(j) | Entry::Header { json: j, .. } => j,
        }
    }

    pub fn json_mut(&mut self) -> &mut J {
        match self {
            Entry::Json(j) | Entry::Header { json: j, .. } => j,
        }
    }

    pub fn write(&self) -> Vec<u8> {
        match self {
            Entry::Json(j) => write(j),
            Entry::Header { tag, padded, json } => {
                let head = write(json);
                let mut out = Vec::with_capacity((8 + head.len()).next_multiple_of(16));
                out.extend_from_slice(tag);
                out.extend_from_slice(&u32::try_from(head.len()).expect("a header under 4 GB").to_le_bytes());
                out.extend_from_slice(&head);
                if *padded {
                    out.resize((8 + head.len()).next_multiple_of(16), 0);
                }
                out
            }
        }
    }
}

/// Reads a JSON text; `None` when it is not one.
pub fn parse(text: &[u8]) -> Option<J> {
    let mut p = Parser { b: text, at: 0 };
    let v = p.value()?;
    p.ws();
    (p.at == p.b.len()).then_some(v)
}

/// Writes `v` compact, strings escaped as `JSON.stringify` escapes them.
pub fn write(v: &J) -> Vec<u8> {
    let mut out = Vec::new();
    write_to(&mut out, v);
    out
}

fn write_to(out: &mut Vec<u8>, v: &J) {
    match v {
        J::Null => out.extend_from_slice(b"null"),
        J::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        J::Num(n) => out.extend_from_slice(n.as_bytes()),
        J::Str(s) => write_str(out, s),
        J::Arr(a) => {
            out.push(b'[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_to(out, x);
            }
            out.push(b']');
        }
        J::Obj(o) => {
            out.push(b'{');
            for (i, (k, x)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_str(out, k);
                out.push(b':');
                write_to(out, x);
            }
            out.push(b'}');
        }
    }
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    out.push(b'"');
    for c in s.chars() {
        match c {
            '"' => out.extend_from_slice(b"\\\""),
            '\\' => out.extend_from_slice(b"\\\\"),
            '\n' => out.extend_from_slice(b"\\n"),
            '\r' => out.extend_from_slice(b"\\r"),
            '\t' => out.extend_from_slice(b"\\t"),
            '\u{8}' => out.extend_from_slice(b"\\b"),
            '\u{c}' => out.extend_from_slice(b"\\f"),
            c if (c as u32) < 0x20 => out.extend_from_slice(format!("\\u{:04x}", c as u32).as_bytes()),
            c => {
                let mut b = [0u8; 4];
                out.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
            }
        }
    }
    out.push(b'"');
}

struct Parser<'a> {
    b: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.b.get(self.at).is_some_and(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.b.get(self.at) == Some(&c) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn lit(&mut self, s: &[u8]) -> bool {
        if self.b[self.at..].starts_with(s) {
            self.at += s.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> Option<J> {
        self.ws();
        match *self.b.get(self.at)? {
            b'n' => self.lit(b"null").then_some(J::Null),
            b't' => self.lit(b"true").then_some(J::Bool(true)),
            b'f' => self.lit(b"false").then_some(J::Bool(false)),
            b'"' => self.string().map(J::Str),
            b'[' => {
                self.at += 1;
                let mut a = Vec::new();
                if self.eat(b']') {
                    return Some(J::Arr(a));
                }
                loop {
                    a.push(self.value()?);
                    if self.eat(b']') {
                        return Some(J::Arr(a));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'{' => {
                self.at += 1;
                let mut o = Vec::new();
                if self.eat(b'}') {
                    return Some(J::Obj(o));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    o.push((k, self.value()?));
                    if self.eat(b'}') {
                        return Some(J::Obj(o));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'-' | b'0'..=b'9' => {
                let start = self.at;
                while self.b.get(self.at).is_some_and(|c| matches!(c, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) {
                    self.at += 1;
                }
                std::str::from_utf8(&self.b[start..self.at]).ok().map(|s| J::Num(s.to_owned()))
            }
            _ => None,
        }
    }

    fn string(&mut self) -> Option<String> {
        if self.b.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = *self.b.get(self.at)?;
            self.at += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.b.get(self.at)?;
                    self.at += 1;
                    let ch = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let mut u = self.hex4()?;
                            if (0xd800..0xdc00).contains(&u) && self.lit(b"\\u") {
                                let lo = self.hex4()?;
                                u = 0x10000 + ((u - 0xd800) << 10) + (lo - 0xdc00);
                            }
                            char::from_u32(u)?
                        }
                        _ => return None,
                    };
                    let mut b = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut b).as_bytes());
                }
                c => out.push(c),
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let s = std::str::from_utf8(self.b.get(self.at..self.at + 4)?).ok()?;
        self.at += 4;
        u32::from_str_radix(s, 16).ok()
    }
}

// ---- the patch

/// The patch that makes `new` of `base`: `None` when they are equal.
pub fn diff(base: &J, new: &J) -> Option<Patch> {
    if base == new {
        return None;
    }
    let set = || Some(Patch::Set { was: base.clone(), now: new.clone() });
    match (base, new) {
        (J::Obj(b), J::Obj(n)) => {
            // the base's members in the base's order, each still there
            let mut last = 0;
            for (k, _) in b {
                match n.iter().position(|(m, _)| m == k) {
                    Some(i) if i >= last => last = i,
                    _ => return set(),
                }
            }
            let mut add = Vec::new();
            let mut at = Vec::new();
            for (i, (k, v)) in n.iter().enumerate() {
                match b.iter().find(|(m, _)| m == k) {
                    Some((_, was)) => {
                        if let Some(p) = diff(was, v) {
                            at.push((k.clone(), p));
                        }
                    }
                    None => add.push((i.checked_sub(1).map(|j| n[j].0.clone()), k.clone(), v.clone())),
                }
            }
            Some(Patch::Obj { add, at })
        }
        (J::Arr(b), J::Arr(n)) => {
            // the base's items in order in the new array, each equal or (where the lengths match) patched
            if b.len() == n.len() {
                let at: Vec<(J, Patch)> = b.iter().zip(n).filter_map(|(x, y)| Some((x.clone(), diff(x, y)?))).collect();
                // (an item patched must be found again by its old value: two equal old items are ambiguous)
                if at.iter().all(|(x, _)| b.iter().filter(|y| *y == x).count() == 1) {
                    return Some(Patch::Arr { add: Vec::new(), at });
                }
                return set();
            }
            let mut j = 0;
            let mut runs: Vec<(Option<J>, Vec<J>)> = Vec::new();
            let mut prev: Option<J> = None;
            for x in b {
                let start = j;
                while j < n.len() && n[j] != *x {
                    j += 1;
                }
                if j == n.len() {
                    return set();
                }
                if j > start {
                    runs.push((prev.clone(), n[start..j].to_vec()));
                }
                prev = Some(x.clone());
                j += 1;
            }
            if j < n.len() {
                runs.push((prev, n[j..].to_vec()));
            }
            // (an anchor must be found again by its value)
            if runs.iter().any(|(a, _)| a.as_ref().is_some_and(|a| b.iter().filter(|y| *y == a).count() != 1)) {
                return set();
            }
            Some(Patch::Arr { add: runs, at: Vec::new() })
        }
        _ => set(),
    }
}

/// Lays `p` on `v`: an error naming where (`path`, a JSON pointer of keys and old items) when it does not fit.
pub fn apply(v: &mut J, p: &Patch) -> Result<(), String> {
    apply_at(v, p, "")
}

fn apply_at(v: &mut J, p: &Patch, path: &str) -> Result<(), String> {
    match (p, v) {
        (Patch::Set { was, now }, v) => {
            if v != was {
                return Err(format!("{path}: not the value the package replaced"));
            }
            *v = now.clone();
        }
        (Patch::Obj { add, at }, J::Obj(o)) => {
            for (k, q) in at {
                let Some((_, x)) = o.iter_mut().find(|(m, _)| m == k) else {
                    return Err(format!("{path}/{k}: gone"));
                };
                apply_at(x, q, &format!("{path}/{k}"))?;
            }
            for (after, k, x) in add {
                if o.iter().any(|(m, _)| m == k) {
                    return Err(format!("{path}/{k}: already there"));
                }
                let i = match after {
                    None => 0,
                    Some(a) => match o.iter().position(|(m, _)| m == a) {
                        Some(i) => i + 1,
                        None => return Err(format!("{path}/{a}: gone (the member {k} follows it)")),
                    },
                };
                o.insert(i, (k.clone(), x.clone()));
            }
        }
        (Patch::Arr { add, at }, J::Arr(a)) => {
            for (old, q) in at {
                let mut found = a.iter().enumerate().filter(|(_, x)| *x == old).map(|(i, _)| i);
                let (Some(i), None) = (found.next(), found.next()) else {
                    return Err(format!("{path}: an item it patches is not there once"));
                };
                apply_at(&mut a[i], q, &format!("{path}/{i}"))?;
            }
            for (after, items) in add {
                let i = match after {
                    None => 0,
                    Some(x) => {
                        let mut found = a.iter().enumerate().filter(|(_, y)| *y == x).map(|(i, _)| i);
                        match (found.next(), found.next()) {
                            (Some(i), None) => i + 1,
                            _ => return Err(format!("{path}: the item its rows follow is not there once")),
                        }
                    }
                };
                a.splice(i..i, items.iter().cloned());
            }
        }
        _ => return Err(format!("{path}: not an object or array as the package's base had")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(s: &str) -> J {
        parse(s.as_bytes()).unwrap_or_else(|| panic!("{s}"))
    }

    #[test]
    fn reads_and_writes_byte_for_byte() {
        for s in [
            r#"{"b":1,"a":[1.5,-2e-7,true,null,"x\"\\\n\u0001é"],"c":{}}"#,
            r#"[]"#,
            r#""\u001f""#,
            r#"{"10":0,"2":1}"#,
        ] {
            assert_eq!(String::from_utf8(write(&j(s))).unwrap(), s);
        }
        assert!(parse(b"{\"a\":1,}").is_none());
        assert!(parse(b"[1] x").is_none());
        let mut c = b"MVGD\x07\0\0\0{\"a\":1}".to_vec();
        c.resize(16, 0);
        let e = Entry::read(&c).unwrap();
        assert_eq!(e.json(), &j(r#"{"a":1}"#));
        assert_eq!(e.write(), c);
        c.push(1);
        assert!(Entry::read(&c).is_none(), "a body is not read");
        let bare = b"MVSB\x02\0\0\0[]".to_vec();
        assert_eq!(Entry::read(&bare).unwrap().write(), bare);
    }

    fn round(base: &str, new: &str) -> Patch {
        let (b, n) = (j(base), j(new));
        let p = diff(&b, &n).expect("they differ");
        let mut x = b.clone();
        apply(&mut x, &p).unwrap();
        assert_eq!(x, n, "{p:?}");
        // a patch survives a round trip through its own JSON
        let back: Patch = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
        p
    }

    #[test]
    fn adds_members_and_items_in_place() {
        let p = round(r#"{"a":1,"c":3}"#, r#"{"a":1,"b":2,"c":3,"d":4}"#);
        assert!(matches!(&p, Patch::Obj { add, at } if add.len() == 2 && at.is_empty()));
        round(r#"[1,2,3]"#, r#"[0,1,2,9,9,3,4]"#);
        round(r#"{"roster":[{"k":"a"},{"k":"b"}]}"#, r#"{"roster":[{"k":"a"},{"k":"j"},{"k":"b"}]}"#);
        // an item changed in place, the array's length kept
        let p = round(r#"[{"k":"a","n":1},{"k":"b"}]"#, r#"[{"k":"a","n":1,"x":2},{"k":"b"}]"#);
        assert!(matches!(&p, Patch::Arr { add, at } if add.is_empty() && at.len() == 1));
        // a value changed, a member gone, the members reordered: replacements
        assert!(matches!(round("1", "2"), Patch::Set { .. }));
        assert!(matches!(round(r#"{"a":1,"b":2}"#, r#"{"a":1}"#), Patch::Set { .. }));
        assert!(matches!(round(r#"{"a":1,"b":2}"#, r#"{"b":2,"a":1}"#), Patch::Set { .. }));
        assert!(matches!(round(r#"[1,2]"#, r#"[2,1,3]"#), Patch::Set { .. }));
    }

    #[test]
    fn lays_on_an_entry_a_mod_rebuilt() {
        // the package's rows: j after a, its member x
        let p = diff(&j(r#"{"l":["a","b"],"m":{"y":1}}"#), &j(r#"{"l":["a","j","b"],"m":{"y":1,"x":0}}"#)).unwrap();
        // a mod added an item and a member of its own
        let mut v = j(r#"{"l":["a","b","mod"],"m":{"y":1,"z":5},"n":0}"#);
        apply(&mut v, &p).unwrap();
        assert_eq!(v, j(r#"{"l":["a","j","b","mod"],"m":{"y":1,"x":0,"z":5},"n":0}"#));
        // a mod took the anchor away, or gave the member: conflicts
        assert!(apply(&mut j(r#"{"l":["b"],"m":{"y":1}}"#), &p).unwrap_err().contains("/l"));
        assert!(apply(&mut j(r#"{"l":["a","b"],"m":{"y":1,"x":9}}"#), &p).unwrap_err().contains("/m/x"));
        // a replacement over a value the mod changed
        let p = diff(&j(r#"{"n":1}"#), &j(r#"{"n":2}"#)).unwrap();
        assert!(apply(&mut j(r#"{"n":3}"#), &p).is_err());
    }
}
