//! Fix loop 4 of the persona panel: what the reviewer found typing again.

use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};

use super::runner::{run, Seen, Step, H};

fn t(h: &mut H, s: &'static str) {
    run(h, &[Step::Type(s)], |_, _, _| {});
}

fn k(h: &mut H, key: Key) {
    run(h, &[Step::Key(key)], |_, _, _| {});
}

fn pause(h: &mut H) {
    run(h, &[Step::Pause], |_, _, _| {});
}

/// L4-1: Ctrl+End lands on the true end, the empty bullet's caret stop. The
/// caret was put at the top the way a jump from the Problems panel does (no
/// key leaves the bullet, so it stays).
#[test]
fn ctrl_end_lands_in_the_trailing_empty_bullet() {
    let mut h = super::runner::fresh();
    t(&mut h, "Words.");
    k(&mut h, Key::Enter);
    t(&mut h, "- a");
    k(&mut h, Key::Enter);
    assert_eq!(Seen::of(&h).text, "Words.\n\n- a\n- ");
    h.state_mut()
        .doc_mut()
        .expect("doc")
        .editor
        .move_caret(0, false);
    pause(&mut h);
    super::runner::press(&mut h, Modifiers::COMMAND, Key::End);
    t(&mut h, "Done.");
    let s = Seen::of(&h);
    assert_eq!(s.text, "Words.\n\n- a\n- Done.");
}

fn typed_line(line: &'static str) -> H {
    let mut h = super::runner::fresh();
    t(&mut h, line);
    k(&mut h, Key::Enter);
    pause(&mut h);
    h
}

/// L4-2: a `_(` or `^(` group takes the whole balanced bracket as the script
/// (the brackets are dropped), and the sum answers.
#[test]
fn round_bracket_scripts_take_the_whole_group() {
    for (line, want) in [
        ("a_(n+1) =", "$$ a_{n+1} = $$"),
        ("x^(2n) =", "$$ x^{2n} = $$"),
        ("x_(12) =", "$$ x_{12} = $$"),
    ] {
        let h = typed_line(line);
        let text = Seen::of(&h).text;
        assert!(text.starts_with(want), "{line}: {text:?}");
    }
    let h = typed_line("∑_(n=1)^10 1/n^2 =");
    let s = Seen::of(&h);
    assert!(
        s.text.starts_with(r"$$ ∑_{n=1}^{10} \frac{1}{n^{2}} = $$"),
        "{:?}",
        s.text
    );
    assert!(
        s.answers.iter().any(|a| a.contains("1968329/1270080")),
        "the sum answers: {:?}",
        s.answers
    );
}

/// Every label on the page's accessibility tree.
fn labels(h: &H) -> Vec<String> {
    h.query_all(egui_kittest::kittest::by().predicate(|_| true))
        .filter_map(|n| n.accesskit_node().label().map(|l| l.to_string()))
        .collect()
}

/// L4-3: an inline answer is spoken the way a display answer is (`20 m/s`,
/// not LaTeX), in its label and in the polite announcement.
#[test]
fn inline_answers_are_spoken_like_display_answers() {
    let mut h = super::runner::fresh();
    t(&mut h, "v = 20 m/s");
    k(&mut h, Key::Enter);
    t(&mut h, "Half of v is v/2 =");
    super::runner::press(&mut h, Modifiers::COMMAND, Key::M);
    t(&mut h, " here.");
    pause(&mut h);
    let said = h.state().access.polite().to_string();
    let found: Vec<String> = labels(&h)
        .into_iter()
        .filter(|l| l.contains("over 2"))
        .collect();
    println!("{said:?} {found:?}");
    assert!(!said.contains("mathrm") && !found.iter().any(|l| l.contains("mathrm")));
    assert!(
        found.iter().any(|l| l.contains("equals 10 m/s")),
        "{found:?}"
    );
}
