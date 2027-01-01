//! Native 2.0's rules, as they read in the title's programs. `VIbe_OWN_PROGRAMS`: a folder with the programs of the player's own copy, as `.code`
//! files (GFX10 code as stored); nothing of theirs is in this source, and without the folder the tests look at the rules alone.
//!
//! Here, not in `src/`: a test there would change the key of every kept translation.
use std::path::Path;

fn number(text: &str) -> u64 {
    let text = text.trim().replace('_', "");
    text.strip_prefix("0x").map_or_else(|| text.parse().unwrap(), |hex| u64::from_str_radix(hex, 16).unwrap())
}

struct Ray {
    len: usize,
    fnv: u64,
    at: usize,
    to: u32,
    from: u32,
    then: usize,
    out: u32,
}

fn rays() -> Vec<Ray> {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/emit/by_hash/ray_index.rs")).unwrap();
    let rays = text.lines().filter_map(|line| line.trim().strip_prefix("ray_index!(")?.split(')').next().map(str::to_owned));
    rays.map(|line| {
        let n: Vec<u64> = line.split([',', '=']).map(number).collect();
        let [len, fnv, at, to, from, then, out] = n[..] else { panic!("{line}") };
        Ray { len: len as usize, fnv, at: at as usize, to: to as u32, from: from as u32, then: then as usize, out: out as u32 }
    })
    .collect()
}

#[test]
fn a_rays_number_is_exact_where_a_float_is_not() {
    // What the title computes, and what the rules make of it, at 3840 x 2160.
    let title = |x: u32, y: u32| ((x as f32 + y as f32 * 3840.0) * 3.0) as u32;
    let ours = |x: u32, y: u32| (x as f32 + y as f32 * 3840.0) as u32 * 3;
    let wrong = |f: &dyn Fn(u32, u32) -> u32| (0..2160).flat_map(|y| (0..3840).map(move |x| (x, y))).filter(|&(x, y)| f(x, y) != (x + y * 3840) * 3).map(|(_, y)| y).min();
    assert_eq!(wrong(&ours), None);
    assert!(wrong(&title).is_some_and(|row| (1450..1460).contains(&row)), "{:?}", wrong(&title));
}

#[test]
fn every_rule_lies_on_the_instructions_it_is_for() {
    let rays = rays();
    assert_eq!(rays.len(), 25);
    let Some(folder) = std::env::var_os("VIbe_OWN_PROGRAMS") else { return };
    let codes: Vec<Vec<u8>> = std::fs::read_dir(folder).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "code")).map(|f| std::fs::read(f.path()).unwrap()).collect();
    for ray in &rays {
        let code = codes.iter().find(|c| (c.len(), VIbe_shader::emit::code_key(c)) == (ray.len, ray.fnv)).unwrap_or_else(|| panic!("no program {:#x}", ray.fnv));
        let word = |at: usize| u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
        // v_mul_f32 or v_mul_legacy_f32 of 3.0 and the number; then v_cvt_u32_f32 of the product.
        let product = [0x1000_00FF, 0x0E00_00FF].map(|op| op | ray.to << 17 | ray.from << 9);
        assert!(product.contains(&word(ray.at)) && word(ray.at + 4) == 3f32.to_bits(), "{:#x}", ray.fnv);
        assert_eq!(word(ray.then), 0x7E00_0F00 | ray.out << 17 | ray.to, "{:#x}", ray.fnv);
    }
}

#[test]
fn every_branch_goes_behind_the_end_and_back() {
    // (Of the mirrors' program and the two that smooth the lamps' shadows: the branch's place and word, and where it goes.)
    let to = |at: usize, word: u32| (at as i64 + 4 + i64::from(word as u16 as i16) * 4) as usize;
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/emit/by_hash.rs")).unwrap();
    for (len, away, back) in [(2880, (0x760, 0xBF82_00F7), (0xb74, 0xBF82_FEFC, 0x768)), (9536, (0x2418, 0xBF82_0049), (0x254c, 0xBF82_FFB3, 0x241c)), (9536, (0x23e0, 0xBF82_0057), (0x254c, 0xBF82_FFA5, 0x23e4))] {
        assert_eq!(to(away.0, away.1), len);
        assert_eq!(to(back.0, back.1), back.2);
        for word in [away.1, back.1] {
            let word = format!("0x{:04X}_{:04X}", word >> 16, word & 0xFFFF);
            assert!(text.contains(&word), "{word}");
        }
    }
}

#[test]
fn a_pack_says_that_it_has_these_rules() {
    // (So neither method takes the other's pack, or a translation kept by the other, for its own.)
    assert!(VIbe_shader::SWITCHES.contains(&"VIbe_NATIVE_2"));
}
