//! The people kept for the user picker and the `user-name` format: when they are read again, what an answer of the API leads
//! to, and a read that outlives the picker that started it.

use super::*;
use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

fn refused(code: &str, message: &str) -> Refused {
    Refused {
        code: code.into(),
        message: message.into(),
        ..Refused::default()
    }
}

// The closest test is `only_a_refusal_for_the_grant_falls_back_to_the_signed_in_person_and_a_failure_is_never_a_name` below; it
// cannot be extended, because it reads one answer of the API, and this decides when the people are asked for again.
#[test]
fn a_failed_read_is_tried_again_when_a_picker_opens_and_a_forget_reads_the_people_again() {
    let kept = |key: &str, asked: u32, people: People| Kept {
        key: key.into(),
        asked,
        people,
    };
    let ready = People::Ready(vec![]);
    assert!(
        !wants_read(&Kept::default(), "", 0, true),
        "nobody is signed in"
    );
    assert!(
        wants_read(&Kept::default(), "u-1", 0, true),
        "the first read"
    );
    assert!(
        !wants_read(&kept("u-1", 0, ready.clone()), "u-1", 0, true),
        "read once for the person"
    );
    assert!(
        wants_read(&kept("u-1", 0, ready.clone()), "u-2", 0, false),
        "another person signed in"
    );
    assert!(
        wants_read(&kept("u-1", 0, ready), "u-1", 1, false),
        "a person was added or changed"
    );
    let failed = kept("u-1", 0, People::Failed("Network down".into()));
    assert!(
        wants_read(&failed, "u-1", 0, true),
        "a newly opened picker tries a failed read again"
    );
    assert!(
        !wants_read(&failed, "u-1", 0, false),
        "an effect that runs again does not ask in a loop"
    );
    assert!(
        !wants_read(&kept("u-1", 0, People::Loading), "u-1", 0, true),
        "a read under way is not asked twice"
    );
}

// The closest test is `picker::tests::a_person_is_offered_by_name_with_the_email_under_it_and_an_unknown_id_is_never_shown`;
// it cannot be extended, because it lays out the choices of the picker, and this reads the answers of the API that come first.
#[test]
fn only_a_refusal_for_the_grant_falls_back_to_the_signed_in_person_and_a_failure_is_never_a_name() {
    let erin = person("u-1", "Erin", "Editor", "editor@example.com");
    assert_eq!(
        settle(Ok(vec![erin.clone()])),
        Next::Done(People::Ready(vec![erin.clone()]))
    );
    assert_eq!(settle(Err(refused("PERMISSION_DENIED", "No"))), Next::AskMe);
    // A failed network or a broken server is said, not hidden behind a short list of people.
    assert_eq!(
        settle(Err(refused("", "Network down"))),
        Next::Done(People::Failed("Network down".into()))
    );
    assert_eq!(
        settle(Err(refused("INTERNAL", "Oops"))),
        Next::Done(People::Failed("Oops".into()))
    );
    assert_eq!(
        from_me(Err(Refused::plain("Network down"))),
        People::Failed("Network down".into())
    );
    // While the people are read, or when they could not be, a held id is given no name at all.
    assert_eq!(name_for(&People::Loading, "u-1"), None);
    assert_eq!(name_for(&People::Failed("x".into()), "u-1"), None);
    let ready = People::Ready(vec![erin]);
    assert_eq!(name_for(&ready, "u-1").as_deref(), Some("Erin Editor"));
    assert_eq!(
        name_for(&ready, "u-9"),
        Some(t!("users-picker-someone-else"))
    );
    assert_eq!(name_for(&ready, " "), None);
}

/// An answer of the API that comes when the test gives it: pending until then, and the task that waits is woken.
#[derive(Clone, Default)]
struct Later(Rc<RefCell<(Option<People>, Option<Waker>)>>);

impl Later {
    fn give(&self, people: People) {
        let mut slot = self.0.borrow_mut();
        slot.0 = Some(people);
        if let Some(waker) = slot.1.take() {
            waker.wake();
        }
    }
}

impl Future for Later {
    type Output = People;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<People> {
        let mut slot = self.0.borrow_mut();
        match slot.0.take() {
            Some(people) => Poll::Ready(people),
            None => {
                slot.1 = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

// The closest test is `a_failed_read_is_tried_again_when_a_picker_opens_and_a_forget_reads_the_people_again` above; it cannot
// be extended, because it decides only whether a read is asked, and this runs a read on a page whose picker leaves first.
#[test]
fn a_read_started_by_a_picker_that_leaves_the_page_still_keeps_the_people() {
    thread_local! { static ANSWER: Later = Later::default(); }
    fn app() -> Element {
        if dioxus::core::generation() == 0 {
            rsx! { Starter {} }
        } else {
            rsx! {}
        }
    }
    #[component]
    fn Starter() -> Element {
        use_hook(|| start_read("u-1".into(), 0, ANSWER.with(Later::clone)));
        rsx! {}
    }
    let kept = |dom: &VirtualDom| dom.in_scope(ScopeId::APP, || KEPT.peek().people.clone());
    let mut dom = VirtualDom::new(app);
    dom.rebuild(&mut dioxus::core::NoOpMutations);
    dom.process_events();
    assert_eq!(kept(&dom), People::Loading);
    // The picker leaves the page before the answer comes.
    dom.mark_dirty(ScopeId::APP);
    dom.render_immediate(&mut dioxus::core::NoOpMutations);
    let erin = person("u-1", "Erin", "Editor", "editor@example.com");
    ANSWER.with(|a| a.give(People::Ready(vec![erin.clone()])));
    dom.process_events();
    assert_eq!(kept(&dom), People::Ready(vec![erin]));
}

// Closest test: `only_a_refusal_for_the_grant_falls_back_to_the_signed_in_person_and_a_failure_is_never_a_name`, about who is known; this is about
// what tells two people apart in a value that goes live (issue #1936).
#[test]
fn a_person_in_a_draft_is_told_from_every_other_one() {
    let namesake = person("u2", "Ann", "Lee", "ann2@b.c");
    let unread = User {
        email: None,
        ..person("u3", "Ann", "Lee", "")
    };
    let nameless = person("u4", "", "", "x@b.c");
    let all = vec![
        person("u1", "Ann", "Lee", "ann@b.c"),
        namesake,
        unread,
        nameless,
    ];
    let people = People::Ready(all);
    let said = |people: &People, id: &str| told_apart(people, id);
    let named = |name: &str, mark: &str| (Some(name.to_string()), mark.to_string());
    assert_eq!(said(&people, "u1"), named("Ann Lee", "ann@b.c"));
    assert_eq!(said(&people, " u2 "), named("Ann Lee", "ann2@b.c"));
    assert_eq!(said(&people, "u3"), named("Ann Lee", "u3"));
    assert_eq!(said(&people, "u4"), (None, "x@b.c".into()), "said once");
    assert_eq!(
        said(&people, "gone"),
        named("Someone you cannot see", "gone")
    );
    for unknown in [People::Loading, People::Failed("offline".into())] {
        assert_eq!(said(&unknown, "u1"), (None, "u1".into()), "{unknown:?}");
    }
    crate::i18n::set_language("ar");
    let arabic = said(&people, "u1");
    crate::i18n::set_language("en");
    let apart = |text: &str| format!("\u{2068}{text}\u{2069}");
    assert_eq!(arabic, named(&apart("Ann Lee"), &apart("ann@b.c")));
}
