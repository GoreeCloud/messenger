use messenger_core::*;
use std::collections::BTreeSet;
fn set(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|s| s.to_string()).collect()
}
fn verify(c: &mut Call) {
    let m = c.members().clone();
    let epoch = c.epoch();
    let revision = c.revision();
    c.verified(
        &Evidence {
            call_id: "fixture-call",
            epoch,
            members: &m,
        },
        revision,
    )
    .unwrap();
}
fn call() -> Call {
    let mut c = Call::new("fixture-call".into(), set(&["a", "b"])).unwrap();
    verify(&mut c);
    c
}
#[test]
fn initial_requires_keys() {
    let c = Call::new("fixture-call".into(), set(&["a", "b"])).unwrap();
    let m = set(&["a", "b"]);
    assert!(!c.media_allowed(
        "a",
        &Evidence {
            call_id: "fixture-call",
            epoch: 0,
            members: &m
        },
        &m
    ));
}
#[test]
fn invite_preserves_epoch() {
    let mut c = call();
    let m = set(&["a", "b"]);
    let a = set(&["a", "b", "c"]);
    c.invite("a", "c", &a, 1).unwrap();
    let e = Evidence {
        call_id: "fixture-call",
        epoch: 0,
        members: &m,
    };
    assert_eq!(c.epoch(), 0);
    assert!(c.media_allowed("a", &e, &a));
    assert!(!c.media_allowed("c", &e, &a));
}
#[test]
fn invalid_invites() {
    let mut c = call();
    let a = set(&["a", "b", "c"]);
    assert_eq!(c.invite("x", "c", &a, 1), Err(Denial::Unauthorized));
    assert_eq!(c.invite("a", "x", &a, 1), Err(Denial::Unauthorized));
    assert_eq!(c.invite("a", "c", &a, 0), Err(Denial::Stale));
    c.invite("a", "c", &a, 1).unwrap();
    assert_eq!(c.invite("a", "c", &a, 2), Err(Denial::Duplicate));
}
#[test]
fn rekey_hold() {
    let mut c = call();
    let a = set(&["a", "b", "c"]);
    assert_eq!(c.accept("c", &a, 1), Err(Denial::Unauthorized));
    c.invite("a", "c", &a, 1).unwrap();
    assert_eq!(
        c.accept("c", &set(&["a", "b"]), 2),
        Err(Denial::Unauthorized)
    );
    c.accept("c", &a, 2).unwrap();
    let e = Evidence {
        call_id: "fixture-call",
        epoch: 1,
        members: &a,
    };
    assert!(!c.media_allowed("c", &e, &a));
    assert!(!c.media_allowed("a", &e, &a));
    verify(&mut c);
    assert!(c.media_allowed("c", &e, &a));
}
#[test]
fn scoped_evidence() {
    let mut c = call();
    let a = set(&["a", "b", "c"]);
    c.invite("a", "c", &a, 1).unwrap();
    c.accept("c", &a, 2).unwrap();
    let old = set(&["a", "b"]);
    for e in [
        Evidence {
            call_id: "wrong",
            epoch: 1,
            members: &a,
        },
        Evidence {
            call_id: "fixture-call",
            epoch: 0,
            members: &a,
        },
        Evidence {
            call_id: "fixture-call",
            epoch: 1,
            members: &old,
        },
    ] {
        assert_eq!(c.verified(&e, 3), Err(Denial::Evidence));
    }
    verify(&mut c);
    assert!(!c.media_allowed(
        "a",
        &Evidence {
            call_id: "fixture-call",
            epoch: 1,
            members: &a
        },
        &old
    ));
}
#[test]
fn revoke_and_rekey() {
    let mut c = call();
    let old = set(&["a", "b"]);
    c.revoke("b", 1).unwrap();
    assert!(!c.media_allowed(
        "a",
        &Evidence {
            call_id: "fixture-call",
            epoch: 0,
            members: &old
        },
        &old
    ));
    verify(&mut c);
    let m = set(&["a"]);
    let e = Evidence {
        call_id: "fixture-call",
        epoch: 1,
        members: &m,
    };
    assert!(c.media_allowed("a", &e, &m));
    assert!(!c.media_allowed("b", &e, &old));
}
#[test]
fn revoke_pending_invite() {
    let mut c = call();
    let a = set(&["a", "b", "c"]);
    c.invite("a", "c", &a, 1).unwrap();
    c.revoke("c", 2).unwrap();
    assert_eq!(c.epoch(), 0);
    assert_eq!(c.accept("c", &a, 3), Err(Denial::Unauthorized));
}
#[test]
fn empty_call_denied() {
    let mut c = Call::new("fixture-call".into(), set(&["a"])).unwrap();
    verify(&mut c);
    c.revoke("a", 1).unwrap();
    let m = set(&[]);
    assert_eq!(
        c.verified(
            &Evidence {
                call_id: "fixture-call",
                epoch: 1,
                members: &m
            },
            2
        ),
        Err(Denial::Evidence)
    );
    assert!(Call::new("".into(), m).is_err());
}
