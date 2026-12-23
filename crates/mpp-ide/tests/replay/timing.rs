//! The Smooth typing target, part (1): every key shows its character in the
//! same frame it is pressed, and that frame is quick, on a 200-line file in a
//! debug build. The 16 ms target is for a release build on a desktop; a debug
//! build on a shared CI machine is several times slower, so the bound checked
//! here is looser and the numbers are printed (`--nocapture`) for the record.

use std::time::Duration;

use mpp_ide::page::ViewMode;

use super::runner::{app_with, harness, run, Seen, Step};

/// A 200-line worksheet: headings, prose and maths lines with answers.
fn long_file() -> String {
    let mut s = String::from("# Timing\n\n");
    let mut lines = 1;
    let mut i = 0;
    while lines < 200 {
        match i % 4 {
            0 => s.push_str(&format!("## Part {i}\n\n")),
            1 => s.push_str(&format!("Some words about part {i}, to read.\n\n")),
            2 => s.push_str(&format!("$$ a_{{{i}}} := {i} $$\n\n")),
            _ => s.push_str(&format!("$$ 2 a_{{{}}} + 1 = $$\n\n", i - 1)),
        }
        lines += 2;
        i += 1;
    }
    s
}

/// The median frame of `steps` on the long file, in ms.
fn median(view: ViewMode, text: &str, at: usize, steps: &[Step], what: &str) -> f64 {
    let mut app = app_with(text);
    app.view_mode = view;
    app.doc_mut().expect("doc").editor.move_caret(at, false);
    let mut h = harness(app);
    h.run_steps(3);
    run(&mut h, &[Step::Pause], |_, _, _| {});
    let r = run(&mut h, steps, |_, _, s: &Seen| {
        assert!(s.drawn_now, "a key was drawn a frame late");
    });
    let mut ms: Vec<f64> = r
        .key_frames
        .iter()
        .map(|d| d.as_secs_f64() * 1000.0)
        .collect();
    ms.sort_by(f64::total_cmp);
    let m = ms[ms.len() / 2];
    println!(
        "E8c timing, {what}, {view:?}: median {m:.1} ms, max {:.1} ms",
        ms[ms.len() - 1]
    );
    m
}

/// Markers (E8c) cost little: typing on a line that shows them is as quick as
/// in Preview, and a move to another line, which lays the page out once more,
/// stays near a key. Compared with each other, so a busy machine slows both.
#[test]
fn showing_markers_keeps_keys_and_moves_quick() {
    let text = long_file().replace("about part 45", "**about** $x$ part 45");
    let at = text.find(" part 45").expect("the line") + 5;
    let keys = [Step::Type("more words typed on this line")];
    let mut moves = vec![Step::Key(egui::Key::ArrowUp); 30];
    moves.extend([Step::Key(egui::Key::ArrowDown); 30]);
    let (edit, clean) = (ViewMode::Edit, ViewMode::Preview);
    let plain = median(clean, &text, at, &keys, "typing");
    let typing = median(edit, &text, at, &keys, "typing");
    median(clean, &text, text.len(), &moves, "Up and Down");
    let moving = median(edit, &text, text.len(), &moves, "Up and Down");
    assert!(typing < plain * 1.5 + 5.0, "{typing:.1} ms, not {plain:.1}");
    assert!(moving < plain * 2.0 + 5.0, "{moving:.1} ms, not {plain:.1}");
}

#[test]
fn each_key_shows_in_its_own_frame_on_a_200_line_file() {
    let text = long_file();
    assert!(text.lines().count() >= 200);
    let mut h = harness(app_with(&text));
    h.run_steps(3);
    run(&mut h, &[Step::Pause], |_, _, _| {});
    let keys = "The answer is $x$ and more words here";
    let r = run(&mut h, &[Step::Type(keys)], |_, _, s: &Seen| {
        assert!(s.drawn_now, "a key was drawn a frame late");
    });
    assert_eq!(r.key_frames.len(), keys.chars().count());
    // The first frame after a pause pays for the answers that arrived; the
    // ones after it are what typing feels like.
    let mut ms: Vec<f64> = r
        .key_frames
        .iter()
        .map(|d| d.as_secs_f64() * 1000.0)
        .collect();
    let first = ms[0];
    ms.sort_by(f64::total_cmp);
    let median = ms[ms.len() / 2];
    let p90 = ms[ms.len() * 9 / 10];
    let max = ms[ms.len() - 1];
    println!(
        "U27 timing, 200-line file, debug build: first {first:.1} ms, median {median:.1} ms, \
         90th percentile {p90:.1} ms, max {max:.1} ms over {} keys",
        ms.len()
    );
    // Debug build: a loose bound (see the module note).
    let bound = Duration::from_millis(50).as_secs_f64() * 1000.0;
    assert!(median < bound, "median {median:.1} ms per key frame");
}
