use super::*;

fn met(policy: &str, exits: &[(usize, u32)]) -> bool {
    let names = ["web".to_string(), "api".to_string()];
    policy.parse::<Success>().unwrap().met(&names, 3, exits)
}

#[test]
fn parses_every_form() {
    assert_eq!("all".parse(), Ok(Success::All));
    assert_eq!("first".parse(), Ok(Success::First));
    assert_eq!("last".parse(), Ok(Success::Last));
    assert_eq!(
        "!command-web".parse(),
        Ok(Success::Command {
            target: "web".to_string(),
            except: true
        })
    );
    assert!("some".parse::<Success>().is_err());
    assert!("!all".parse::<Success>().is_err());
    assert!("command-".parse::<Success>().is_err());
}

#[test]
fn all_needs_every_exit_to_be_clean() {
    assert!(met("all", &[(0, 0), (1, 0)]));
    assert!(!met("all", &[(0, 0), (1, 2)]));
}

#[test]
fn first_and_last_follow_exit_order() {
    let exits = [(1, 0), (0, 1)];
    assert!(met("first", &exits));
    assert!(!met("last", &exits));
}

#[test]
fn commands_still_running_at_quit_do_not_fail() {
    for policy in ["all", "first", "last", "command-web", "!command-web"] {
        assert!(met(policy, &[]), "{policy}");
    }
}

#[test]
fn command_matches_by_name_or_index() {
    let exits = [(0, 1), (1, 0), (2, 0)];
    assert!(!met("command-web", &exits));
    assert!(!met("command-0", &exits));
    assert!(met("command-api", &exits));
    assert!(met("command-2", &exits));
    assert!(met("!command-web", &exits));
    assert!(!met("!command-api", &exits));
}

#[test]
fn a_policy_naming_no_command_is_rejected() {
    let names = ["web".to_string(), "api".to_string()];
    let check = |policy: &str| policy.parse::<Success>().unwrap().check(&names, 3);
    for policy in [
        "all",
        "first",
        "last",
        "command-api",
        "!command-web",
        "command-2",
    ] {
        assert_eq!(check(policy), Ok(()), "{policy}");
    }
    for policy in ["command-nope", "!command-nope", "command-3"] {
        assert!(check(policy).is_err(), "{policy}");
    }
    assert!(
        check("!command-nope")
            .unwrap_err()
            .contains("'!command-nope'")
    );
}
