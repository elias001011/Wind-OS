//! Partições dentro de um LVM, como o Ubuntu e o Fedora fazem quando o disco é protegido por senha. Só o mapa é lido, sem
//! ligar nada no sistema. Vale para o caso comum: partições inteiras neste mesmo disco.

use super::volume::{Disk, Result, Trouble, bytes, u32_at, u64_at};
use std::collections::HashMap;
use std::sync::Arc;

/// Uma partição de dentro, com o nome dela: "grupo/nome".
pub struct Inner {
    pub name: String,
    pub disk: Arc<dyn Disk>,
}

/// Pedaços de um disco que, juntos, formam outro.
struct Pieces {
    disk: Arc<dyn Disk>,
    /// Começo na partição de dentro, tamanho, e começo no disco.
    all: Vec<(u64, u64, u64)>,
}

impl Disk for Pieces {
    fn read_at(&self, mut at: u64, mut out: &mut [u8]) -> Result<()> {
        while !out.is_empty() {
            let (start, len, place) = self.all.iter().find(|(s, l, _)| at >= *s && at - s < *l).ok_or(Trouble::Disk)?;
            let inner = at - start;
            let n = (len - inner).min(out.len() as u64) as usize;
            let (now, rest) = out.split_at_mut(n);
            self.disk.read_at(place.checked_add(inner).ok_or(Trouble::Damaged)?, now)?;
            (out, at) = (rest, at.checked_add(n as u64).ok_or(Trouble::Damaged)?);
        }
        Ok(())
    }
}

const SECTOR: u64 = 512;

/// O disco começa com a marca do LVM?
pub fn is_lvm(disk: &dyn Disk) -> bool {
    label(disk).is_ok()
}

/// A marca fica em um dos quatro primeiros setores.
fn label(disk: &dyn Disk) -> Result<Vec<u8>> {
    let mut b = vec![0; 2048];
    disk.read_at(0, &mut b)?;
    let at = (0..2048).step_by(512).find(|at| &b[*at..at + 8] == b"LABELONE" && &b[at + 24..at + 32] == b"LVM2 001");
    Ok(b.split_off(at.ok_or(Trouble::Unsupported)?))
}

pub fn open(disk: Arc<dyn Disk>) -> Result<Vec<Inner>> {
    let label = label(&*disk)?;
    let head = u32_at(&label, 20)? as usize;
    let me = String::from_utf8_lossy(bytes(&label, head, 32)?).into_owned();
    // Duas listas de lugares, cada uma terminada por zeros: a dos dados e a dos mapas.
    let mut at = head + 40;
    let mut list = || -> Result<Vec<(u64, u64)>> {
        let mut out = Vec::new();
        loop {
            let one = (u64_at(&label, at)?, u64_at(&label, at + 8)?);
            at += 16;
            if one.0 == 0 {
                return Ok(out);
            }
            out.push(one);
        }
    };
    list()?;
    for (start, size) in list()? {
        if let Ok(text) = map(&*disk, start, size)
            && let Some((name, Value::Group(group))) = parse(&text)?.into_iter().find(|(_, v)| matches!(v, Value::Group(_)))
        {
            return inside(disk, &me, &name, &group);
        }
    }
    Err(Trouble::Damaged)
}

/// O texto do mapa em uso. A área dele dá a volta quando chega ao fim.
fn map(disk: &dyn Disk, start: u64, size: u64) -> Result<String> {
    let mut h = vec![0; 512];
    disk.read_at(start, &mut h)?;
    if &h[4..20] != b" LVM2 x[5A%r0N*>" {
        return Err(Trouble::Damaged);
    }
    let (at, len) = (u64_at(&h, 40)?, u64_at(&h, 48)?);
    if len == 0 || len > 16 << 20 || at < SECTOR || at >= size || len > size - SECTOR {
        return Err(Trouble::Damaged);
    }
    let mut b = vec![0; len as usize];
    let first = (size - at).min(len) as usize;
    disk.read_at(start.checked_add(at).ok_or(Trouble::Damaged)?, &mut b[..first])?;
    disk.read_at(start.checked_add(SECTOR).ok_or(Trouble::Damaged)?, &mut b[first..])?;
    Ok(String::from_utf8_lossy(&b).into_owned())
}

fn inside(disk: Arc<dyn Disk>, me: &str, name: &str, group: &Group) -> Result<Vec<Inner>> {
    let bytes = group.number("extent_size").and_then(|n| n.checked_mul(SECTOR)).ok_or(Trouble::Damaged)?;
    let disks = group.group("physical_volumes").ok_or(Trouble::Damaged)?;
    // O número de série é escrito com traços no mapa e sem eles na marca.
    let own = disks.iter().find_map(|(k, v)| match v {
        Value::Group(g) if g.text("id").is_some_and(|i| i.replace('-', "") == me) => Some((k.clone(), g.number("pe_start")? * SECTOR)),
        _ => None,
    });
    let (own, first) = own.ok_or(Trouble::Damaged)?;
    let one = |lv: &Group| -> Option<Vec<(u64, u64, u64)>> {
        let mut all = Vec::new();
        for i in 1..=lv.number("segment_count")?.min(10_000) {
            let s = lv.group(&format!("segment{i}"))?;
            let stripes = s.list("stripes")?;
            // Espelhos, reservas e discos somados não são o caso comum.
            let simple = s.text("type") == Some("striped") && s.number("stripe_count") == Some(1);
            let [Value::Text(on), Value::Number(at)] = stripes else { return None };
            if !simple || *on != own {
                return None;
            }
            let place = at.checked_mul(bytes)?.checked_add(first)?;
            all.push((s.number("start_extent")?.checked_mul(bytes)?, s.number("extent_count")?.checked_mul(bytes)?, place));
        }
        Some(all)
    };
    let lvs = group.group("logical_volumes").ok_or(Trouble::Unsupported)?;
    let out = lvs.iter().filter_map(|(k, v)| {
        let Value::Group(lv) = v else { return None };
        Some(Inner { name: format!("{name}/{k}"), disk: Arc::new(Pieces { disk: disk.clone(), all: one(lv)? }) })
    });
    Ok(out.collect())
}

/// O mapa é escrito como `nome = valor` e `nome { ... }`.
#[derive(Debug, PartialEq)]
enum Value {
    Number(u64),
    Text(String),
    List(Vec<Value>),
    Group(Group),
}

#[derive(Debug, PartialEq, Default)]
struct Group(HashMap<String, Value>);

impl IntoIterator for Group {
    type Item = (String, Value);
    type IntoIter = std::collections::hash_map::IntoIter<String, Value>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl Group {
    fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.0.iter()
    }

    fn number(&self, k: &str) -> Option<u64> {
        if let Some(Value::Number(n)) = self.0.get(k) { Some(*n) } else { None }
    }

    fn text(&self, k: &str) -> Option<&str> {
        if let Some(Value::Text(t)) = self.0.get(k) { Some(t) } else { None }
    }

    fn list(&self, k: &str) -> Option<&[Value]> {
        if let Some(Value::List(l)) = self.0.get(k) { Some(l) } else { None }
    }

    fn group(&self, k: &str) -> Option<&Group> {
        if let Some(Value::Group(g)) = self.0.get(k) { Some(g) } else { None }
    }
}

fn parse(text: &str) -> Result<Group> {
    let mut words = Vec::new();
    for line in text.trim_end_matches('\0').lines() {
        let mut rest = line.trim_start();
        while let Some(c) = rest.chars().next() {
            let end = match c {
                '#' => break,
                '"' => quoted(rest).ok_or(Trouble::Damaged)?,
                '{' | '}' | '[' | ']' | '=' | ',' => 1,
                _ => rest.find(|c: char| c.is_whitespace() || "{}[]=,\"#".contains(c)).unwrap_or(rest.len()),
            };
            words.push(&rest[..end]);
            rest = rest[end..].trim_start();
        }
    }
    let mut words = words.into_iter();
    group(&mut words, 0)
}

/// Onde acaba um texto entre aspas. Dentro dele, `\"` é uma aspa.
fn quoted(s: &str) -> Option<usize> {
    let mut skip = false;
    s.char_indices().skip(1).find_map(|(i, c)| {
        let end = c == '"' && !skip;
        skip = c == '\\' && !skip;
        end.then_some(i + 1)
    })
}

fn group<'a>(words: &mut impl Iterator<Item = &'a str>, depth: u32) -> Result<Group> {
    let mut out = Group::default();
    if depth > 8 {
        return Err(Trouble::Damaged);
    }
    while let Some(name) = words.next().filter(|w| *w != "}") {
        let value = match words.next() {
            Some("{") => Value::Group(group(words, depth + 1)?),
            Some("=") => match words.next().ok_or(Trouble::Damaged)? {
                "[" => {
                    let inside = words.take_while(|w| *w != "]").filter(|w| *w != ",");
                    Value::List(inside.map(single).collect())
                }
                w => single(w),
            },
            _ => return Err(Trouble::Damaged),
        };
        out.0.insert(name.to_string(), value);
    }
    Ok(out)
}

fn single(w: &str) -> Value {
    w.parse().map_or_else(|_| Value::Text(w.trim_matches('"').to_string()), Value::Number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_map() {
        let text = "vg {\nid = \"a-b\"\nextent_size = 8192 # 4 MB\nstatus = [\"RESIZEABLE\", \"READ\"]\nlogical_volumes {\nroot {\nsegment_count = 1\n}\n}\n}\nversion = 1\ndescription = \"feito com \\\"x { \\\"\"\n\0";
        let all = parse(text).unwrap();
        let vg = all.group("vg").unwrap();
        assert_eq!((vg.number("extent_size"), vg.text("id")), (Some(8192), Some("a-b")));
        assert!(all.text("description").unwrap().contains("feito com"));
        assert_eq!(vg.list("status").unwrap().len(), 2);
        assert_eq!(vg.group("logical_volumes").unwrap().group("root").unwrap().number("segment_count"), Some(1));
        assert!(parse("vg {\nid =").is_err() && parse("a = \"b\\\"").is_err() && parse(&"a {".repeat(100)).is_err());
    }

    #[test]
    fn reads_across_pieces() {
        struct Count;
        impl Disk for Count {
            fn read_at(&self, at: u64, out: &mut [u8]) -> Result<()> {
                out.iter_mut().enumerate().for_each(|(i, b)| *b = (at as usize + i) as u8);
                Ok(())
            }
        }
        let d = Pieces { disk: Arc::new(Count), all: vec![(0, 4, 100), (4, 4, 10)] };
        let mut b = [0; 5];
        d.read_at(2, &mut b).unwrap();
        assert_eq!(b, [102, 103, 10, 11, 12]);
        assert!(d.read_at(6, &mut b).is_err());
    }
}
