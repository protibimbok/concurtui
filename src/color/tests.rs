use super::*;

fn colors(text: &str, count: usize) -> Vec<Color> {
    let theme = Theme::detect();
    text.parse::<PrefixColors>().unwrap().resolve(count, theme)
}

#[test]
fn names_map_to_the_terminal_colors() {
    assert_eq!(colors("red,cyanBright", 2), [Color::Red, Color::LightCyan]);
    assert_eq!(colors("gray,grey", 2), [Color::DarkGray, Color::DarkGray]);
    assert_eq!(colors("white,whiteBright", 2), [Color::Gray, Color::White]);
}

#[test]
fn hex_rgb_and_ansi256_forms() {
    assert_eq!(colors("#23de43", 1), [Color::Rgb(0x23, 0xde, 0x43)]);
    assert_eq!(colors("#f80", 1), [Color::Rgb(0xff, 0x88, 0x00)]);
    assert_eq!(colors("hex(#FF8800)", 1), [Color::Rgb(0xff, 0x88, 0x00)]);
    assert_eq!(colors("ansi256(208)", 1), [Color::Indexed(208)]);
}

#[test]
fn commas_inside_parentheses_do_not_split() {
    assert_eq!(
        colors("rgb(255,136,0), rgb( 1 , 2 , 3 ),red", 3),
        [Color::Rgb(255, 136, 0), Color::Rgb(1, 2, 3), Color::Red]
    );
}

#[test]
fn auto_takes_the_theme_colors_in_order() {
    let theme = Theme::detect();
    assert_eq!(
        colors("auto", 3),
        [theme.tab(0), theme.tab(1), theme.tab(2)]
    );
    assert_eq!(
        colors("auto,red,auto", 4),
        [theme.tab(0), Color::Red, theme.tab(1), theme.tab(2)]
    );
}

#[test]
fn the_last_color_is_repeated() {
    assert_eq!(
        colors("blue,red", 4),
        [Color::Blue, Color::Red, Color::Red, Color::Red]
    );
}

#[test]
fn extra_colors_are_ignored() {
    assert_eq!(colors("blue,red,green", 1), [Color::Blue]);
}

#[test]
fn anything_else_is_rejected() {
    for text in [
        "",
        "nope",
        "red.bold",
        "bold",
        "bgRed",
        "reset",
        "#12",
        "#12345g",
        "#1234567",
        "rgb(1,2)",
        "rgb(1,2,3,4)",
        "rgb(256,0,0)",
        "ansi256(256)",
        "red,,blue",
        "Red",
    ] {
        assert!(text.parse::<PrefixColors>().is_err(), "{text:?}");
    }
}
