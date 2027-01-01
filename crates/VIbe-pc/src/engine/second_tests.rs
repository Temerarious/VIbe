use std::sync::{Mutex, MutexGuard, PoisonError};

use super::*;

/// (The choices are the whole program's.) All are the engine's again at the end of a test.
struct One(#[allow(dead_code)] MutexGuard<'static, ()>);
impl Drop for One {
    fn drop(&mut self) {
        [Look::FieldOfView, Look::DistanceBlur, Look::Bloom, Look::ColourGrading, Look::TextureBias].iter().for_each(|&what| set(what, None));
    }
}
fn one() -> One {
    static ONE: Mutex<()> = Mutex::new(());
    One(ONE.lock().unwrap_or_else(PoisonError::into_inner))
}

fn tangent(angle: f32) -> f32 {
    (angle.to_radians() * 0.5).tan()
}

#[test]
fn every_zoom_shows_as_much_more_and_nothing_adds_up() {
    let _one = one();
    for angle in [10.0, 27.0, 54.0, 75.0] {
        for times in [0.8, 1.1, 1.5] {
            assert!((tangent(wider(angle, times)) / tangent(angle) - times).abs() < 1e-4);
        }
    }
    assert_eq!(wider(120.0, 1.5), WIDEST);
    for odd in [0.0, -1.0, 130.0, 140.0, f32::INFINITY] {
        assert_eq!(wider(odd, 1.5), odd);
    }
    assert!(wider(f32::NAN, 1.5).is_nan());
    // The engine's function leaves the angle of the copy alone; the view writes that anew for every frame.
    extern "system" fn engine(_: usize) {}
    ENGINES_LENS.iter().for_each(|lens| lens.store(engine as *const () as usize, Release));
    let mut view = [0f32; 0x180 / 4];
    let ask = |view: &mut [f32]| {
        view[ANGLE / 4] = 54.0;
        lens_0(view.as_mut_ptr() as usize);
        view[ANGLE / 4]
    };
    assert_eq!(ask(&mut view).to_bits(), 54f32.to_bits());
    set(Look::FieldOfView, Some(1.2));
    let first = ask(&mut view);
    assert!(first > 54.0);
    assert_eq!(ask(&mut view), first);
    assert_eq!(view.iter().filter(|&&v| v != 0.0).count(), 1);
}

#[test]
fn numbers_of_the_engines_are_its_own_again_afterwards() {
    let mut all = [0.3f32, 0.7];
    let at = [&raw mut all[0] as usize, &raw mut all[1] as usize];
    // SAFETY: this test's own.
    let kept = unsafe { multiply(at, 0.5) };
    assert_eq!(all, [0.15, 0.35]);
    // SAFETY: as above.
    unsafe { put_back(&kept) };
    assert_eq!(all, [0.3, 0.7]);
    // What the engine wrote in between is newer.
    // SAFETY: as above.
    let kept = unsafe { multiply(at, 0.0) };
    // SAFETY: as above.
    unsafe { (at[1] as *mut f32).write(0.9) };
    // SAFETY: as above.
    unsafe { put_back(&kept) };
    assert_eq!(all, [0.3, 0.9]);
}

#[test]
fn the_dark_has_no_blue_without_the_colours_of_the_day() {
    let _one = one();
    extern "system" fn engine(out: *mut [f32; 6], _: usize, _: usize) {
        // SAFETY: this test's.
        unsafe { *out = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0] };
    }
    ENGINES_DARK.store(engine as *const () as usize, Release);
    let ask = || {
        let mut out = [0.0; 6];
        dark(&mut out, 0, 0);
        out
    };
    assert_eq!(ask(), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    set(Look::ColourGrading, Some(0.0));
    assert_eq!(ask(), [1.0, 2.0, 3.0, 4.0, 0.0, 0.0]);
    // And nobody is asked for a balance. (There is no function to ask here.)
    balance(0, 0, 0, 0);
    set(Look::ColourGrading, Some(1.0));
    assert_eq!(ask()[5], 6.0);
}

#[test]
fn surfaces_are_as_sharp_as_the_engine_or_the_player_has_them() {
    let _one = one();
    extern "system" fn engine(drawn: i32, shown: i32) -> f32 {
        (drawn as f32 / shown as f32).log2() - 1.0
    }
    ENGINES_BIAS.store(engine as *const () as usize, Release);
    assert_eq!(bias(1920, 3840), -2.0);
    set(Look::TextureBias, Some(0.0));
    assert_eq!((bias(1920, 3840), bias(3840, 3840)), (-1.0, 0.0));
    set(Look::TextureBias, Some(-0.5));
    assert_eq!(bias(1920, 3840), -1.5);
}
