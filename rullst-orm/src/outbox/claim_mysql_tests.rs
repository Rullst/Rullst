use super::{SWEEP, Survey, WINDOWS, dead_letter_sql, lock_sql, padded, survey_sql};

#[test]
fn a_survey_separates_exhausted_and_eligible_rows() {
    let survey = Survey::of(vec![(0, 9), (1, 4), (2, 3), (1, 5)], 3);
    assert_eq!(survey.exhausted, [9]);
    assert_eq!(survey.eligible, [4, 3, 5]);
    assert!(!survey.more, "neither status fills the window");
    assert!(Survey::of(vec![(1, 4), (1, 5)], 2).more);
    assert!(Survey::of(vec![(2, 4), (2, 5)], 2).more);
    assert!(!Survey::of(vec![(1, 4), (2, 5)], 2).more);
    assert!(!Survey::of(vec![(0, 4), (0, 5)], 2).more);
    assert_eq!(Survey::of(Vec::new(), 1), Survey::default());
}

#[test]
fn a_full_list_of_exhausted_rows_is_read_again_unless_none_was_swept() {
    let exhausted = |count: usize| Survey {
        exhausted: vec![1; count],
        ..Survey::default()
    };
    assert!(exhausted(SWEEP).sweep_again(1));
    assert!(!exhausted(SWEEP).sweep_again(0));
    assert!(!exhausted(SWEEP - 1).sweep_again(63));
}

#[test]
fn ids_fill_every_placeholder() {
    assert_eq!(padded(&[7, 8], 4).collect::<Vec<_>>(), [7, 8, 8, 8]);
    assert_eq!(padded(&[7, 8], 2).collect::<Vec<_>>(), [7, 8]);
    assert_eq!(dead_letter_sql().matches('?').count(), 2 * SWEEP + 4);
    for window in WINDOWS {
        assert_eq!(lock_sql(window).matches('?').count(), 2 * window + 4);
        assert_eq!(survey_sql(window).matches('?').count(), 11);
    }
}

#[test]
fn only_rows_named_by_id_are_locked() {
    let survey = survey_sql(32);
    assert!(!survey.contains("FOR UPDATE"));
    assert_eq!(survey.matches("ORDER BY status, id LIMIT 32)").count(), 2);
    for locking in [lock_sql(32), dead_letter_sql()] {
        assert!(locking.contains("FORCE INDEX (PRIMARY)") && locking.contains("WHERE id IN (?"));
    }
    assert!(lock_sql(32).ends_with("ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED"));
}
