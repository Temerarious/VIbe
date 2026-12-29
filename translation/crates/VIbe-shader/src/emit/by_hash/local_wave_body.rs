// The entries of by_hash::LOCAL_WAVE_BODY. Only matching program keys include this data.
// motixo PR #1850 via recompdev/tequila 49973e7 (GPL-3.0).
// Only the shadow sampling body is wave-local. Mirror the uniform spills
// into lanes 0 and 1 of each half. The reductions and atomics after the
// join still need both halves of the console wave.
&[
    (0x0a5ecfee6b79e13b, &[(0x1138, 0x7040)]), // compute_program_054
    (0xbc76_c37f_9fa3_672b, &[(0x1108, 0x7010)]), // compute_program_010
    (0x12b0_005a_30bc_18a9, &[(0x12a0, 0x6fb0)]), // compute_program_058
    // Both shadow-sampling bodies (around the wave-wide reduction/atomic/LDS epilogue in 0x4b88..0x5150 / 0x4b58..0x5120).
    (0x888a_f37a_584a_cf98, &[(0x1268, 0x4b88), (0x5150, 0x725c)]), // compute_program_226
    (0x2889_c213_28c6_9e58, &[(0x1238, 0x4b58), (0x5120, 0x722c)]), // compute_program_227
]
