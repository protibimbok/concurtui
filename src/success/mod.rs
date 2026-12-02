//! Which commands decide the exit code.

use std::str::FromStr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Success {
    All,
    First,
    Last,
    /// The commands with this name or index, or with `except` all the others.
    Command {
        target: String,
        except: bool,
    },
}

impl FromStr for Success {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (except, rest) = match text.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        match (rest.strip_prefix("command-"), except, rest) {
            (Some(target), _, _) if !target.is_empty() => Ok(Self::Command {
                target: target.to_string(),
                except,
            }),
            (None, false, "all") => Ok(Self::All),
            (None, false, "first") => Ok(Self::First),
            (None, false, "last") => Ok(Self::Last),
            _ => Err(
                "expected all, first, last, command-{name|index} or !command-{name|index}"
                    .to_string(),
            ),
        }
    }
}

impl Success {
    /// Commands that were still running at quit are stopped by us, so they don't count against the result.
    pub fn met(&self, names: &[String], count: usize, exits: &[(usize, u32)]) -> bool {
        let ok = |&(_, code): &(usize, u32)| code == 0;
        match self {
            Self::All => exits.iter().all(ok),
            Self::First => exits.first().is_none_or(ok),
            Self::Last => exits.last().is_none_or(ok),
            Self::Command { target, except } => {
                let targets = targets(target, names, count);
                exits
                    .iter()
                    .filter(|(pane, _)| targets.contains(pane) != *except)
                    .all(ok)
            }
        }
    }

    pub fn check(&self, names: &[String], count: usize) -> Result<(), String> {
        match self {
            Self::Command { target, except } if targets(target, names, count).is_empty() => {
                let not = if *except { "!" } else { "" };
                Err(format!(
                    "invalid value '{not}command-{target}' for '--success <POLICY>': \
                     no command is named or numbered `{target}`"
                ))
            }
            _ => Ok(()),
        }
    }
}

fn targets(target: &str, names: &[String], count: usize) -> Vec<usize> {
    let index = target.parse::<usize>().ok();
    (0..count)
        .filter(|&i| index == Some(i) || names.get(i).is_some_and(|n| n.trim() == target))
        .collect()
}

#[cfg(test)]
mod tests;
