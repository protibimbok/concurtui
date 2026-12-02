//! The colors given with `--prefix-colors`.

use std::str::FromStr;

use ratatui::style::Color;

use crate::ui::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrefixColor {
    /// The next color of the theme.
    Auto,
    Fixed(Color),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrefixColors(Vec<PrefixColor>);

impl FromStr for PrefixColors {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        split_outside_parens(text)
            .into_iter()
            .map(|entry| parse(entry.trim()))
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

impl PrefixColors {
    /// One color per command. When there are more commands than colors, the
    /// last color is repeated, or the theme's colors go on if it was `auto`.
    pub fn resolve(&self, count: usize, theme: &Theme) -> Vec<Color> {
        let mut autos = 0;
        (0..count)
            .map(|i| match self.0.get(i).or(self.0.last()) {
                Some(PrefixColor::Fixed(color)) => *color,
                Some(PrefixColor::Auto) | None => {
                    autos += 1;
                    theme.tab(autos - 1)
                }
            })
            .collect()
    }
}

/// Splits at commas, except those inside parentheses as in `rgb(1,2,3)`.
fn split_outside_parens(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0usize, 0);
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

fn parse(entry: &str) -> Result<PrefixColor, String> {
    if entry == "auto" {
        return Ok(PrefixColor::Auto);
    }
    let call = |name: &str| {
        entry
            .strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('('))
            .and_then(|rest| rest.strip_suffix(')'))
            .map(str::trim)
    };
    let color = if let Some(color) = named(entry) {
        Some(color)
    } else if entry.starts_with('#') {
        hex(entry)
    } else if let Some(arg) = call("hex") {
        hex(arg)
    } else if let Some(args) = call("rgb") {
        rgb(args)
    } else if let Some(arg) = call("ansi256") {
        arg.parse().ok().map(Color::Indexed)
    } else {
        None
    };
    color.map(PrefixColor::Fixed).ok_or_else(|| {
        format!(
            "`{entry}` is not a color: expected auto, a color name such as red or \
             redBright, #RRGGBB, rgb(R,G,B) or ansi256(N)"
        )
    })
}

fn named(name: &str) -> Option<Color> {
    Some(match name {
        "black" => Color::Black,
        "red" => Color::Red,
        "green" => Color::Green,
        "yellow" => Color::Yellow,
        "blue" => Color::Blue,
        "magenta" => Color::Magenta,
        "cyan" => Color::Cyan,
        "white" => Color::Gray,
        "gray" | "grey" | "blackBright" => Color::DarkGray,
        "redBright" => Color::LightRed,
        "greenBright" => Color::LightGreen,
        "yellowBright" => Color::LightYellow,
        "blueBright" => Color::LightBlue,
        "magentaBright" => Color::LightMagenta,
        "cyanBright" => Color::LightCyan,
        "whiteBright" => Color::White,
        _ => return None,
    })
}

/// `#RGB` or `#RRGGBB`.
fn hex(text: &str) -> Option<Color> {
    let digits = text.strip_prefix('#')?;
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize, len: usize| u8::from_str_radix(&digits[at..at + len], 16).ok();
    match digits.len() {
        3 => Some(Color::Rgb(
            channel(0, 1)? * 17,
            channel(1, 1)? * 17,
            channel(2, 1)? * 17,
        )),
        6 => Some(Color::Rgb(channel(0, 2)?, channel(2, 2)?, channel(4, 2)?)),
        _ => None,
    }
}

fn rgb(args: &str) -> Option<Color> {
    let mut channels = args.split(',').map(|n| n.trim().parse::<u8>().ok());
    let color = Color::Rgb(channels.next()??, channels.next()??, channels.next()??);
    channels.next().is_none().then_some(color)
}

#[cfg(test)]
mod tests;
