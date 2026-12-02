//! A save keeps the resources a session holds as MS Project XML, and a P6 save lists them as left
//! out (tl#329). The file is that of `resource_filter`: Keel (id 1) holds Crew A, Deck (id 2) A and
//! B, Mast (id 4) B.

use crate::resource_filter::open;
use app::export::{export_mspdi, export_xer, xer_left_out};
use app::{document::Extras, load_bytes};
use engine::TaskId;
use import::ProjectSelection;

const EXTRAS: Extras<'_> = Extras {
    name: "r",
    notes: &[],
    source: None,
};

#[test]
fn an_ms_project_save_keeps_the_resources_with_the_edit_and_the_units() {
    let mut s = open();
    s.set_resources_text(TaskId(1), "Crew A [50%], Crew C")
        .expect("typed");
    let file = export_mspdi(&s, &EXTRAS).expect("writes");
    let back = load_bytes(&file.bytes, &ProjectSelection::Unspecified, &|| 0.0).expect("opens");
    let held: Vec<_> = (0..5).map(|id| s.resources(TaskId(id)).to_vec()).collect();
    assert_eq!(back.resources, held);
    assert_eq!((held[1][0].units, held[1][1].name.as_str()), (50, "Crew C"));
}

#[test]
fn a_p6_save_says_it_leaves_the_resources_out() {
    let s = open();
    let line = "the resources on 3 tasks are not written";
    assert_eq!(xer_left_out(&s), [line]);
    let left_out = export_xer(&s, &EXTRAS).expect("writes").left_out;
    assert!(left_out.iter().any(|l| l == line), "{left_out:?}");
}
