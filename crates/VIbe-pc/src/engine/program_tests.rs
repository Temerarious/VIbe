//! Against the game's program itself, which is only read: `VIbe_TEST_PROGRAM=<its exe>`. It is laid out in memory as Windows would, and every
//! change of [`super::install`] goes in, in its order: so the bytes at each place are those the change expects, and no two of them want the same.
//! None of its code runs.
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};

/// A program laid out in memory, for good (what is put into it stays reachable).
pub(crate) struct Laid {
    pub base: usize,
}

pub(crate) fn lay_out() -> Laid {
    let file = std::fs::read(std::env::var_os("VIbe_TEST_PROGRAM").expect("VIbe_TEST_PROGRAM")).unwrap();
    assert_eq!(blake3::hash(&file).to_hex().as_str(), crate::title::BUILD, "another build of the game");
    laid_out(&file)
}

pub(super) fn laid_out(file: &[u8]) -> Laid {
    let info = VIbe_pe::ImageInfo::parse(file).unwrap();
    let bytes = info.size_of_image as usize;
    // SAFETY: memory of the test's own, as large as the program says.
    let base = unsafe { VirtualAlloc(std::ptr::null(), bytes, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE) } as usize;
    assert_ne!(base, 0);
    // SAFETY: the headers lie in front of the first section.
    unsafe { std::ptr::copy_nonoverlapping(file.as_ptr(), base as *mut u8, 0x400.min(file.len())) };
    for section in &info.sections {
        let n = section.file_size.min(section.virtual_size) as usize;
        let from = &file[section.file_offset as usize..][..n];
        // SAFETY: the section lies in the program.
        unsafe { std::ptr::copy_nonoverlapping(from.as_ptr(), (base + section.rva as usize) as *mut u8, n) };
    }
    relocate(file, &info, base);
    Laid { base }
}

/// The program's own addresses, for where it lies now.
fn relocate(file: &[u8], info: &VIbe_pe::ImageInfo, base: usize) {
    const PREFERRED: u64 = 0x1_4000_0000;
    let table = info.sections.iter().find(|s| s.name.starts_with(".reloc")).expect("it can be moved");
    let blocks = &file[table.file_offset as usize..][..table.file_size.min(table.virtual_size) as usize];
    let u32_at = |at: usize| u32::from_le_bytes(blocks[at..at + 4].try_into().unwrap());
    let mut at = 0;
    while at + 8 <= blocks.len() && u32_at(at + 4) >= 8 {
        let (page, bytes) = (u32_at(at) as usize, u32_at(at + 4) as usize);
        for entry in blocks[at + 8..at + bytes].chunks_exact(2).map(|e| u16::from_le_bytes([e[0], e[1]])) {
            if entry >> 12 == 10 {
                let place = (base + page + usize::from(entry & 0xFFF)) as *mut u64;
                // SAFETY: the table names places in the program.
                unsafe { place.write_unaligned(place.read_unaligned() - PREFERRED + base as u64) };
            }
        }
        at += bytes;
    }
}

/// What the changes say of themselves (`VIbe_TEST_LOG=1`, `--nocapture`).
struct Print;

impl tracing::Subscriber for Print {
    fn enabled(&self, of: &tracing::Metadata<'_>) -> bool {
        *of.level() <= tracing::Level::INFO
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        struct Line(String);
        impl tracing::field::Visit for Line {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                use std::fmt::Write;
                let _ = if field.name() == "message" { write!(self.0, " {value:?}") } else { write!(self.0, " {field}={value:?}") };
            }
        }
        let mut line = Line(event.metadata().level().to_string());
        event.record(&mut line);
        println!("{}", line.0);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// Places whose changes only warn if they do not fit: each must be another than the program's own.
const CHANGED: &[(usize, &str)] = &[
    (0x4FC_AB50, "textures at speed"),
    (0x2A_451D, "when graphics lists are handed over"),
    (0x5CC_ABB0, "the audio commands"),
    (0x3A_80B0, "the audio commands, the second place"),
    (0x3E_1500, "the audio commands, the third place"),
    (0x4DC_BC10, "the audio commands, the fourth place"),
    (0x43A_6B40, "the audio commands, the fifth place"),
    (0x43A_F57B, "the audio commands, the sixth place"),
];

#[test]
#[ignore = "needs the game's program (VIbe_TEST_PROGRAM)"]
fn every_change_of_the_engine_fits_the_program_and_the_others() {
    // (Only if it is asked for: without a log the changes must go in as well.)
    if std::env::var_os("VIbe_TEST_LOG").is_some() {
        let _ = tracing::subscriber::set_global_default(Print);
    }
    let laid = lay_out();
    // SAFETY: the program of this build, of which nothing ever runs.
    unsafe {
        VIbe_loader::taken_for_own_program();
        super::threads::recording_threads(laid.base);
        // Match startup order. The audio queue must coexist with the decoder hooks.
        VIbe_sound::install(laid.base, VIbe_sound::Host::from_env()).unwrap();
        super::install(laid.base).unwrap();
        // Compared with a second one, which nothing has touched.
        let own = lay_out();
        let at = |base: usize, rva: usize| std::slice::from_raw_parts((base + rva) as *const u8, 10);
        let same: Vec<_> = CHANGED.iter().filter(|(rva, _)| at(laid.base, *rva) == at(own.base, *rva)).collect();
        assert!(same.is_empty(), "not changed: {same:x?}");
    }
}
