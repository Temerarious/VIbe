//! 16-bit values handed on two to a dword ([`super::translate_tight`]).

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::through_memory_tests::containers;
use super::{lower, validator};

/// `VIbe_TEST_MADE=<a pack of finished programs>`: every one of them passes Microsoft's validator.
#[test]
#[ignore = "needs VIbe_TEST_MADE"]
fn finished_programs_pass_the_validator() {
    let data = std::fs::read(std::env::var_os("VIbe_TEST_MADE").expect("VIbe_TEST_MADE")).expect("the pack");
    let all = containers(&data);
    let (next, bad) = (AtomicUsize::new(0), Mutex::new(BTreeMap::<String, usize>::new()));
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                let mut v = validator::Validator::load(validator::Validator::default_path().as_deref()).expect("dxil.dll");
                while let Some(&bytes) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(e) = v.validate(&mut bytes.to_vec()) {
                        *bad.lock().unwrap().entry(format!("{e}").chars().take(400).collect()).or_default() += 1;
                    }
                }
            });
        }
    });
    let bad = bad.into_inner().unwrap();
    println!("{} programs, {} refused", all.len(), bad.values().sum::<usize>());
    assert!(!all.is_empty() && bad.is_empty(), "{:#?}", bad.iter().take(6).collect::<Vec<_>>());
}

/// Both programs of a pair declare an element alike: whole numbers, half as many, constant, and in a register nothing else is in.
#[test]
fn a_tight_element_has_a_register_of_its_own() {
    let e = |index: u32, row: u32, col: u8, cols: u8, half: bool| super::container::SigElement {
        name: "TEXCOORD".into(), index, kind: 0, comp: 9, interp: 2, row: Some(row), col, cols, usage: 0, half,
    };
    let all = vec![e(0, 0, 0, 4, false), e(1, 1, 0, 3, true), e(2, 2, 0, 2, false), e(3, 2, 2, 2, true), e(4, 3, 0, 1, true)];
    let (said, made) = lower::with_tight_halves(|| {
        let mut made = all.clone();
        (lower::declare_tight(&mut made), made)
    });
    assert!(said);
    let of = |i: usize| (made[i].comp, made[i].interp, made[i].row, made[i].col, made[i].cols);
    // Whole ones and a lone half stay as they are; three halves are two dwords; what shared a row gets one of its own.
    assert_eq!([of(0), of(1), of(2), of(3), of(4)], [(9, 2, Some(0), 0, 4), (5, 1, Some(1), 0, 2), (9, 2, Some(2), 0, 2), (5, 1, Some(4), 0, 1), (9, 2, Some(3), 0, 1)]);
    // Not asked for, nothing changes.
    let mut same = all.clone();
    assert!(lower::declare_tight(&mut same) && same == all);
}
