// The entries of `by_hash::STRIPPED_GONE`: data only, read by the code there (which says what
// an entry means); not part of the translator's identity (`crate::sources`): each
// program's cache key takes what applies to it (`crate::emit::rules_for`).
&[
    // What in the console code asks for it is the same in each: an `s_cbranch_execz` that the
    // console takes when no lane of the wave is left, in front of scalar code. The console then
    // runs none of it; the stripped form, which needs every lane at the group barriers of its
    // exchanges, walked it with the wave's scalars as they were: scalar loads at offsets taken from
    // registers or from loaded records the console never reads (compute_program_061: 0x58 loads the
    // group's record offset into s88 before the test at 0x78-0x7c, and behind it 0x84.. loads at
    // s88 + 52 and + 40 and 0x124-0x128 picks a descriptor by a loaded index), and loops on those
    // values to the translation's limit of 4,096 iterations a loop
    // (compute_program_087: the loop 0x14d8-0x1680, left only by the tests
    // at 0x1624 / 0x1644 behind its body). The offsets are the first branch each program has left
    // out. compute_program_015 (not its first): the skip at 0x2da8, taken when no lane of the march is
    // the tile's max lane, in front of the `v_readfirstlane_b32` at 0x2e1c / 0x2e20 and the loop
    // 0x2e60-0x2eb4, whose exit test at 0x2e8c lies behind the `s_cbranch_execz` at 0x2e6c; a
    // wave with no lane that walked it could go round to the limit and leave the program before
    // its stores at 0x3814-0x382c.
    0xe75ab410050ae3e0, // (without skips; 4 branches left out)
    0x5c6224a6bc3a4066, // compute_program_088 (without early-outs; 3 branches left out)
    0x9bdd33d77fb8ca0f, // compute_program_089 (without early-outs; 3 branches left out)
    0xe24dff38794241ab, // compute_program_070 (without skips; 5 branches left out)
    0x78c04f8d197a2904, // compute_program_064 (without skips; 6 branches left out)
    0xeae3498e6553afa8, // compute_program_071 (without skips; 8 branches left out)
    0x058b0f6379a8e312, // compute_program_090 (without early-outs; 2 branches left out)
    0x5b2ce592c3a5dd09, // compute_program_059 (without skips; 3 branches left out)
    0xa1f6cdf8874960a9, // compute_program_091 (without early-outs; 3 branches left out)
    0xf8f50ab85e7b10bb, // compute_program_073 (without skips; 18 branches left out)
    0xdf3cf10a274e26ca, // compute_program_069 (without skips; 10 branches left out)
    0x92c12c7a7d607a9a, // compute_program_092 (without skips; 4 branches left out)
    0x7c4002c5baa28f33, // compute_program_065 (without skips; 4 branches left out)
    0x647443e8b7b68415, // compute_program_062 (without skips; 4 branches left out)
    0x9d1d228b02e56a96, // compute_program_093 (without skips; 13 branches left out)
    0x2809db6c31de483d, // compute_program_093 (without skips; 13 branches left out)
    0xdd411d22d78b3625, // compute_program_068 (without skips; 4 branches left out)
    0xbfad8c6743ac5977, // compute_program_094 (without early-outs; 3 branches left out)
    0xe07a678d3f79d4cd, // compute_program_095 (without skips; 6 branches left out)
    0xe798cc38df9dabc0, // compute_program_072 (without skips; 3 branches left out)
    0x119ee96f602f1668, // compute_program_060 (without early-outs; 2 branches left out)
    0x14264103296aa43a, // compute_program_096 (without skips; 6 branches left out)
    0x0e90505eff274aa4, // compute_program_097 (without skips; 3 branches left out)
    0x1f1fbd86759b3da2, // compute_program_098 (without skips, scalars followed; 24 branches left out)
    0xb96880482a17f632, // compute_program_087 (without early-outs; 2 branches left out)
    0x03e3e26783a5799b, // compute_program_028 (without early-outs; 3 branches left out)
    0xd2b169b82f67ec5b, // compute_program_067 (without skips, scalars followed; 20 branches left out)
    0x7168dd781ca7efb9, // compute_program_063 (without skips; 54 branches left out)
    // The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each
    // host thread ran two console lanes, and the wave-wide values these programs steer their
    // filtering by ("every lane's three weights are 1.0", "every lane holds the first lane's
    // value", the wave's least and greatest depth ratio, "some lane's sample is below 0") came
    // out tile by tile in dark blocks on foliage, fences and clothes, on an RTX 4080 under
    // Proton. The stripped form keeps the 64 console lanes of a wave together and leaves them
    // out of the skips; with it the blocks are gone (seen in game, 2026-12-05).
    0xf133e35efed2a48a, // compute_program_117 (without skips, scalars followed)
    0x20b78ee12ecdb57d, // compute_program_118 (without skips, scalars followed)
    0xce79e9eba7ae0348, // compute_program_119 (without skips, scalars followed)
    0xfa0bd10a35bfef3c, // compute_program_120 (without skips, scalars followed)
    0x922e1d0ee1e19a85, // compute_program_121 (without skips, scalars followed)
    0xbe6ce5d849d51127, // compute_program_122 (without skips, scalars followed)
    0xd7db57731ada919b, // compute_program_099 (without skips, scalars followed; 316 branches left out)
    0xab5455fc6abb804f, // compute_program_100 (without skips, scalars followed; 163 branches left out)
    0x191ecaed66eea3b1, // compute_program_101 (without skips, scalars followed; 161 branches left out)
    0x31d703207b51549a, // compute_program_102 (without skips, scalars followed; 155 branches left out)
    0x56f3bf2d9388e5a7, // compute_program_103 (without skips, scalars followed; 280 branches left out)
    0x804b342cb4b9d1e9, // compute_program_006 (without skips, scalars followed; 145 branches left out)
    0xabd7a22106898c66, // compute_program_104 (without skips, scalars followed; 300 branches left out)
    0x1d44a723bdebbf27, // compute_program_105 (without skips, scalars followed; 155 branches left out)
    0xb4b0427232707598, // compute_program_106 (without skips, scalars followed; 296 branches left out)
    0x240cb516c1af0bc3, // compute_program_107 (without skips, scalars followed; 153 branches left out)
    0x466ec41d3f9d24c0, // compute_program_108 (without skips, scalars followed; 280 branches left out)
    0x65de113e23fa4fdd, // compute_program_109 (without skips, scalars followed; 145 branches left out)
    0x0c028454b58543f0, // compute_program_110 (without skips; 5 branches left out)
    0xa1bf269d5b19f025, // compute_program_111 (without skips; 6 branches left out)
    0x5dc3b25986622949, // compute_program_015 (wave-wide branches (last resort), without skips, scalars followed; 36 branches left out)
    0x2b17036bf3a1d615, // compute_program_112 (without skips; 5 branches left out)
    0xf8a6133bfedc5759, // compute_program_113 (without early-outs; 2 branches left out)
    0xb22a16a178976e1b, // compute_program_114 (without early-outs; 6 branches left out)
    0x89d08e561897d4e5, // compute_program_066 (local waves (idiom), without early-outs; 2 branches left out)
    0x55679a0547649d0b, // compute_program_061 (local waves (idiom), without early-outs; 2 branches left out)
    0x369cbe906ea72764, // compute_program_115 (wave-wide branches (last resort); 5 branches left out)
    0xb8f3f7979d6bbc50, // compute_program_116 (without skips; 8 branches left out)
    0xc9da71da40af2e28, // (without skips; 16 branches left out)
]
