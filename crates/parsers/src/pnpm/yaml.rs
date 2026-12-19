//! Consume individual events so no YAML aliases, tags or merge keys are ever expanded.
use std::collections::BTreeMap;
use yaml_rust2::parser::{Event, Parser};

pub type Mapping = BTreeMap<String, Node>;

#[derive(Debug)]
pub struct Node {
    pub line: u32,
    value: Value,
}

#[derive(Debug)]
enum Value {
    Scalar(String),
    Map(Mapping),
    Sequence,
}

impl Node {
    pub fn scalar(&self) -> Option<&str> {
        match &self.value {
            Value::Scalar(text) => Some(text),
            _ => None,
        }
    }

    pub fn map(&self) -> Option<&Mapping> {
        match &self.value {
            Value::Map(map) => Some(map),
            _ => None,
        }
    }
}

struct Reader<'a> {
    parser: Parser<std::str::Chars<'a>>,
    remaining: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<(Event, u32)> {
        self.remaining = self.remaining.checked_sub(1)?;
        let (event, mark) = self.parser.next_token().ok()?;
        Some((event, mark.line() as u32))
    }

    fn value(&mut self, event: Event, depth: usize) -> Option<Value> {
        if depth > 32 {
            return None;
        }
        match event {
            Event::Scalar(text, _, 0, None) if text.len() <= 65536 => Some(Value::Scalar(text)),
            Event::MappingStart(0, None) => {
                let mut map = Mapping::new();
                loop {
                    let (key, line) = self.next()?;
                    if key == Event::MappingEnd {
                        return Some(Value::Map(map));
                    }
                    let Event::Scalar(name, _, 0, None) = key else {
                        return None;
                    };
                    if name == "<<" || name.len() > 2048 || map.contains_key(&name) {
                        return None;
                    }
                    let (event, _) = self.next()?;
                    let value = self.value(event, depth + 1)?;
                    map.insert(name, Node { line, value });
                }
            }
            Event::SequenceStart(0, None) => {
                // Platform lists and other metadata must still pass the same safety checks.
                loop {
                    let (event, _) = self.next()?;
                    if event == Event::SequenceEnd {
                        return Some(Value::Sequence);
                    }
                    self.value(event, depth + 1)?;
                }
            }
            _ => None,
        }
    }
}

pub fn read(text: &str) -> Option<Mapping> {
    if text.len() > 16 * 1024 * 1024 || text.contains('\0') {
        return None;
    }
    let mut reader = Reader {
        parser: Parser::new_from_str(text),
        remaining: 500_000,
    };
    if reader.next()?.0 != Event::StreamStart || reader.next()?.0 != Event::DocumentStart {
        return None;
    }
    let (event, _) = reader.next()?;
    let Value::Map(map) = reader.value(event, 0)? else {
        return None;
    };
    (reader.next()?.0 == Event::DocumentEnd && reader.next()?.0 == Event::StreamEnd).then_some(map)
}
