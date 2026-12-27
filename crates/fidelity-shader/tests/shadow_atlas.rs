//! Issue #2806: the shadow-mask atlas of the constant-cost local shadows is
//! written and read as `round(63 v) << 2 | min(class, 3)` by its seven
//! replacements and by the rule of the translated FullRes writer, so that the
//! tiled lighting's byte / 255 reads the visibility: the value above the class,
//! and the value itself. With its square root there (`round(63 sqrt(v)) << 2`,
//! as the console packs it and as the Checkerboard writer's rule still stores
//! it: its shortcut in `code.rs`) the lighting shows sqrt(v), a pixel 5% lit as
//! 22%. No replacement of the atlas keeps the console's `class << 6 | value`.
//!
//! The atlas's two denoise programs also store, in a lane of their eight lane
//! reads, the mean of the nine values: the console stores their sum, up to 9
//! where the byte's 6 bits hold 0..1.
//!
//! Here, not in `src/`: `emit/by_hash.rs` is among `fidelity_shader::sources`, and
//! a test added to it would change the key of every kept translation. The rules
//! are read from the text of `emit/by_hash/code.rs`, whose table is the
//! crate's own. That ties this test to the layout of `code.rs`: each rule
//! starting at `Code {`, its `fnv: 0x..,` on one line and its `words: &[`
//! list closed by `]` outside comments. A reflow of that file that breaks
//! these can fail this test without any regression in the rules.

mod own;


/// The words of every rule of `code.rs` whose `fnv` is `fnv`, in table order.
fn rule_words(fnv: &str) -> Vec<u32> {
    let text = own::table();
    let mut words = Vec::new();
    for rule in text.split("Code {").skip(1) {
        if !rule.contains(&format!("fnv: {fnv},")) {
            continue;
        }
        let list = rule.split("words: &[").nth(1).unwrap();
        // Up to the list's `]`, past the comments (which name registers as `s[36:37]`).
        for line in list.lines().map(|l| l.split("//").next().unwrap().trim()) {
            let (line, end) = match line.split_once(']') {
                Some((line, _)) => (line, true),
                None => (line, false),
            };
            for word in line.split(',').map(str::trim).filter(|w| !w.is_empty()) {
                let hex = word.trim_start_matches("0x").replace('_', "");
                words.push(u32::from_str_radix(&hex, 16).unwrap());
            }
            if end {
                break;
            }
        }
    }
    assert!(!words.is_empty(), "no rule with fnv {fnv}");
    words
}

/// `words` in SP3 syntax.
fn text(words: &[u32]) -> Vec<String> {
    let mut bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    bytes.extend(0xBF81_0000u32.to_le_bytes()); // s_endpgm, so the decoder ends there
    let insts = fidelity_shader::gfx10::decode(&bytes).unwrap();
    insts[..insts.len() - 1]
        .iter()
        .map(|i| i.text(false))
        .collect()
}

#[test]
#[ignore = "needs programs of the player's own copy (VIbe_OWN_PROGRAMS)"]
fn translated_writers_keep_the_visibility_in_the_high_bits() {
    // e6ac855a4cddb16d shifts the value it
    // stores with class 0 and puts the value above the class in the one it
    // encodes.
    assert_eq!(
        text(&rule_words("0x342a_9848_c7dc_1377")),
        [
            "s_and_b32 s39, s80, exec_lo",
            "s_mov_b32 s36, exec_lo",
            "v_fma_f32 v9, lit(0x427c0000), v9, 0.5",
            "v_cvt_u32_f32 v5, v9",
            "v_lshlrev_b32 v5, 2, v5",
            "v_lshl_or_b32 v6, v6, 2, v7",
        ]
    );
    // eb9a057a81d18c42 squares the square root it is
    // given, rounds 63 times that and shifts it, class 0, with the exec save it
    // drops read from the one it keeps.
    assert_eq!(
        text(&rule_words("0x40c3_10aa_bce1_82f4")),
        [
            "s_mov_b64 s[36:37], exec",
            "v_mul_f32 v5, v5, v5",
            "v_mul_f32 v5, lit(0x427c0000), v5",
            "v_cvt_rpi_i32_f32 v5, v5",
            "v_lshlrev_b32 v5, 2, v5",
            "s_mov_b64 exec, s[36:37]",
        ]
    );
}

/// The FullRes writer's stored byte for a visibility `v`, as its rule computes it on the
/// square root the title gives it: `floor(63 (sqrt v)^2 + 0.5) << 2`, in f32 as the card does.
fn full_res_byte(v: f32) -> u32 {
    let root = v.sqrt();
    let x = 63.0f32 * (root * root);
    // v_cvt_rpi_i32_f32: floor(x + 0.5), 0 for NaN.
    let r = if x.is_nan() { 0 } else { (x + 0.5).floor() as i32 as u32 };
    r << 2
}

#[test]
fn full_res_writer_stores_the_value_itself() {
    // The value above the two class bits is v rounded to 6 bits, as the replacements read it
    // (times 1/63), and the lighting's byte / 255 is v to within 5/255 (that rounding, and 252
    // for 1), not sqrt(v): 5% lit shows as 5%, not 22%.
    for i in 0..=1000 {
        let v = i as f32 / 1000.0;
        let byte = full_res_byte(v);
        assert_eq!(byte & 3, 0, "{v}: class bits");
        let value = byte >> 2;
        assert!(value <= 63, "{v}: {byte}");
        assert!((value as f32 / 63.0 - v).abs() <= 0.5 / 63.0 + 1e-6, "{v}: read as {value}/63");
        let shown = byte as f32 / 255.0;
        assert!((shown - v).abs() <= 5.0 / 255.0, "{v}: shown as {shown}");
    }
    assert_eq!(full_res_byte(0.05) >> 2, 3);
    assert_eq!(full_res_byte(1.0) >> 2, 63);
    assert_eq!(full_res_byte(0.0), 0);
    assert_eq!(full_res_byte(f32::NAN), 0);
}



