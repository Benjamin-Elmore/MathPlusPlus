//! EDITFLOW F2: maths blocks are grey boxes.

use mpp_ide::theme::Mode;

// ---- E5: grey boxes ----------------------------------------------------------------

#[test]
fn a_maths_box_is_a_neutral_grey() {
    for mode in [Mode::Light, Mode::Dark] {
        let pal = mode.palette();
        let (t, page) = (pal.maths_tint, pal.theme.background);
        let spread = t.r.max(t.g).max(t.b) - t.r.min(t.g).min(t.b);
        assert!(spread <= 2, "{mode:?}: {t:?} is tinted");
        let step = (i32::from(t.g) - i32::from(page.g)).abs();
        assert!(step >= 12, "{mode:?}: the box is lost on the page ({step})");
    }
}
