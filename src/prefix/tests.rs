use super::*;

fn render(prefix: &str) -> String {
    prefix.parse::<Prefix>().unwrap().render(&Fields {
        index: 2,
        name: "web",
        command: "npm run dev",
        pid: Some(4321),
        time: "12:00:00",
    })
}

#[test]
fn a_bare_word_is_short_for_its_placeholder() {
    assert_eq!(render("index"), "2");
    assert_eq!(render("name"), "web");
    assert_eq!(render("command"), "npm run dev");
    assert_eq!(render("pid"), "4321");
    assert_eq!(render("time"), "12:00:00");
}

#[test]
fn none_is_empty() {
    assert_eq!(render("none"), "");
}

#[test]
fn templates_mix_text_and_placeholders() {
    assert_eq!(render("{time} {name}#{index}"), "12:00:00 web#2");
    assert_eq!(render("[{pid}]"), "[4321]");
    assert_eq!(render("name: {name}{name}"), "name: webweb");
}

#[test]
fn other_braces_are_kept() {
    assert_eq!(render("{nope} {name"), "{nope} {name");
    assert_eq!(render("{{name}}"), "{web}");
    assert_eq!(render("}{"), "}{");
}

#[test]
fn a_missing_pid_is_empty() {
    let prefix: Prefix = "<{pid}>".parse().unwrap();
    let fields = Fields {
        index: 0,
        name: "",
        command: "",
        pid: None,
        time: "",
    };
    assert_eq!(prefix.render(&fields), "<>");
}

#[test]
fn only_templates_with_time_need_the_clock() {
    assert!("time".parse::<Prefix>().unwrap().has_time());
    assert!("{name} {time}".parse::<Prefix>().unwrap().has_time());
    assert!(!"name".parse::<Prefix>().unwrap().has_time());
}
