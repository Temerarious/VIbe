// The entries of `by_hash::IDLE_LDS_READS`: data only, read by the code there (which says what
// an entry means); not part of the translator's identity (`crate::sources`): each
// program's cache key takes what applies to it (`crate::emit::rules_for`).
&[
    // - compute_program_053-3: the lanes with an odd x or y at the reads of the 2 x 2 reduction
    //   (0x3d4-0x43c in the first, 0x338-0x398 in the others; the addresses are made under the
    //   same mask: v19 at 0x424 of the first still holds a gathered texel in the other lanes),
    //   three of four lanes at the second reduction (0x510-0x550 / 0x464-0x4ac), and every
    //   lane but thread 0 at 0x5dc / 0x534.
    // - compute_program_025: the lanes without work (s6 at 0x520) at the
    //   reads of the 8 x 8 cache (0x67c-0xb5c), and every lane but thread 0 at 0x1fc0.
    // - compute_program_054: the read at 0x7ad8, which the wave-wide branches keep
    //   under EXEC as a guard; compute_program_010 / _Raytraced: the same read at 0x7aa8 /
    //   0x7a18.
    // - compute_program_026: in the class loop the read of LDS[0] at 0x49c by the lanes
    //   that are not in it (their address register holds a gathered value's bits), and every
    //   lane but thread 0 at the read at 0x758 behind it.
    0x3c196d81eca7ff15, // compute_program_053
    0xacf14a70f37fb012, // compute_program_055
    0xf79824724d8e2daf, // compute_program_056
    0xf0aa2b1e79275592, // compute_program_057
    0x71883e40620a567a, // compute_program_025
    0x0a5ecfee6b79e13b, // compute_program_054
    0xbc76c37f9fa3672b, // compute_program_010
    0x12b0005a30bc18a9, // compute_program_058
    0x2cc4c197ee29e291, // compute_program_026
    // - compute_program_059: three reductions through LDS, each under an EXEC that a
    //   `v_cmpx_eq_u32` on the lane's coordinate bits narrows in front of an `s_cbranch_execz`
    //   the translation leaves out (0xf4 / 0xf8 with the reads 0x11c-0x188, 0x1e4 / 0x1e8 with
    //   0x22c-0x254, 0x2cc / 0x2d0 with 0x318-0x348); the address registers are made under the
    //   same mask, and a lane outside it holds a float's bits there: an NVIDIA card with its
    //   shader error reporting on stops the program at such a read ("Out-Of-Range Address").
    0x5b2ce592c3a5dd09, // compute_program_059
    // - compute_program_015 and title_program_046: the read of the tile's max and min words (LDS[0]
    //   and LDS[1], 0x4c4 / 0x4e4) by the lanes that `v_cmpx_eq_u32 exec, 0, v14` and the
    //   `s_andn2_b64` after it (0x454-0x470 / 0x468-0x490) take out of EXEC: v22, the address
    //   register, is set to 0 under that EXEC (0x4ac / 0x4d4), and a lane outside it still holds
    //   a gathered texel's bits there (`image_gather4_lz v[20:23]`, 0xe8 / 0xf8).
    0x5dc3b25986622949, // compute_program_015
    0x6f225b641c5b0708, // title_program_046
    // The other programs that read LDS in a form with skips or early-outs left out and have no
    // replacement shader: the same holds for each (every `ds_read` behind a branch left out is
    // reached by the lanes the console kept from it), the places not listed one by one.
    0x03e3e26783a5799b, // compute_program_028
    0x119ee96f602f1668, // compute_program_060
    0x55679a0547649d0b, // compute_program_061
    0x647443e8b7b68415, // compute_program_062
    0x7168dd781ca7efb9, // compute_program_063
    0x78c04f8d197a2904, // compute_program_064
    0x7c4002c5baa28f33, // compute_program_065
    0x89d08e561897d4e5, // compute_program_066
    0xd2b169b82f67ec5b, // compute_program_067
    0xdd411d22d78b3625, // compute_program_068
    0xdf3cf10a274e26ca, // compute_program_069
    0xe24dff38794241ab, // compute_program_070
    0xeae3498e6553afa8, // compute_program_071
    0xe798cc38df9dabc0, // compute_program_072
    0xf8f50ab85e7b10bb, // compute_program_073
    // The next six, and what is said of them, are from the translator the programs of Hustler's
    // pack were made with (D137's `idle_lds_reads.rs`).
    // - compute_program_038 (whole.rs, WaveWide): the read of LDS[0] at
    //   0x6324, whose address v1 is set to 0 at 0x631c under the EXEC of 0x6318 only.
    0xeb9a057a81d18c42, // compute_program_038
    // - compute_program_074: inactive lanes can keep a float's bits as the address of the read
    //   at 0x4128.
    0x06cf47dbd76827cd, // compute_program_074
    0xcbf9b65f2249ba96, // compute_program_005 (#3531 / #2404)
    0xbad01f53f53248e5, // plane-shot LDS fault (#3531 / #2410)
    // - title_program_041 and compute_program_075: a group-memory read from
    //   lanes outside EXEC (frontier 96e6ddc, larp PR #4059; via SousaTrashBin/larp 959b4f0).
    0x34992f2b65a789a5, // title_program_041
    0x67353810417f6c19, // compute_program_075
]
