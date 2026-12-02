//! The text each line of the stream is labelled with, from `--prefix`.

use std::str::FromStr;

/// A template in which `{index}`, `{name}`, `{command}`, `{pid}` and `{time}`
/// stand for the command the line came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefix(String);

pub struct Fields<'a> {
    pub index: usize,
    pub name: &'a str,
    pub command: &'a str,
    pub pid: Option<u32>,
    pub time: &'a str,
}

impl FromStr for Prefix {
    type Err = std::convert::Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self(match text {
            "none" => String::new(),
            "index" | "name" | "command" | "pid" | "time" => format!("{{{text}}}"),
            template => template.to_string(),
        }))
    }
}

impl Prefix {
    pub fn has_time(&self) -> bool {
        self.0.contains("{time}")
    }

    /// Braces around anything else are left as they are.
    pub fn render(&self, fields: &Fields) -> String {
        let mut out = String::new();
        let mut rest = self.0.as_str();
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            rest = &rest[open..];
            let key = rest.find('}').map_or("", |close| &rest[1..close]);
            let value = match key {
                "index" => fields.index.to_string(),
                "name" => fields.name.to_string(),
                "command" => fields.command.to_string(),
                "pid" => fields.pid.map(|pid| pid.to_string()).unwrap_or_default(),
                "time" => fields.time.to_string(),
                _ => {
                    out.push('{');
                    rest = &rest[1..];
                    continue;
                }
            };
            out.push_str(&value);
            rest = &rest[key.len() + 2..];
        }
        out.push_str(rest);
        out
    }
}

#[cfg(test)]
mod tests;
