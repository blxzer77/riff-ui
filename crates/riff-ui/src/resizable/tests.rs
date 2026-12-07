use super::{PanelConfig, compute_initial_sizes, shift};

fn cfg(min: f32, max: f32, collapsible: bool, collapsed: f32, initial: Option<f32>) -> PanelConfig {
    PanelConfig {
        min,
        max,
        collapsible,
        collapsed,
        initial,
    }
}

#[test]
fn initial_sizes_fill_missing_and_normalize_to_100() {
    let cfgs = vec![
        cfg(0., 100., false, 0., Some(30.)),
        cfg(0., 100., false, 0., None),
    ];
    let sizes = compute_initial_sizes(&cfgs);
    assert!((sizes[0] - 30.).abs() < 0.01);
    assert!((sizes[1] - 70.).abs() < 0.01);

    let cfgs_over = vec![
        cfg(0., 100., false, 0., Some(60.)),
        cfg(0., 100., false, 0., Some(60.)),
    ];
    let norm = compute_initial_sizes(&cfgs_over);
    assert!((norm[0] - 50.).abs() < 0.01);
    assert!((norm[1] - 50.).abs() < 0.01);
}

#[test]
fn shift_clamps_to_min_max_and_snaps_collapsible_pane() {
    let cfgs = vec![
        cfg(20., 50., true, 0., Some(30.)),
        cfg(40., 100., false, 0., Some(70.)),
    ];
    // Grow pane 0 by 10 -> 40 / 60
    let s1 = shift(&[30., 70.], &cfgs, 0, 10., false);
    assert!((s1[0] - 40.).abs() < 0.01);
    assert!((s1[1] - 60.).abs() < 0.01);

    // Shrink pane 0 slightly past min (to 15, not past half of 20) -> stops at min 20
    let s2 = shift(&[30., 70.], &cfgs, 0, -15., false);
    assert!((s2[0] - 20.).abs() < 0.01);
    assert!((s2[1] - 80.).abs() < 0.01);

    // Shrink pane 0 well past half its min (-22 -> need 22 > room 10 + half_min 10) -> snaps to 0
    let s3 = shift(&[30., 70.], &cfgs, 0, -22., false);
    assert!((s3[0] - 0.).abs() < 0.01);
    assert!((s3[1] - 100.).abs() < 0.01);

    // Reopen via keyboard jumps straight to min (20)
    let s4 = shift(&[0., 100.], &cfgs, 0, 5., true);
    assert!((s4[0] - 20.).abs() < 0.01);
    assert!((s4[1] - 80.).abs() < 0.01);
}
