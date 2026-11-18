//! ferimenty-testkit: fakes deterministas de todos los puertos salientes, repositorios en memoria,
//! `FixedClock`, constructores de datos y suites de conformidad reutilizables (docs/14 §4.2, §5.1).

pub mod assemble;
pub mod audio;
pub mod builders;
pub mod capture;
pub mod clock;
pub mod conformance;
pub mod llm;
pub mod memory;

pub use assemble::FakeAssembler;
pub use audio::{FakeAligner, FakeTts, wav_duration, write_silence_wav, write_wav};
pub use capture::FakeCapturer;
pub use clock::FixedClock;
pub use llm::{FakeLlm, Reply};
pub use memory::{MemoryArtifactStore, MemoryRepository};

use sha2::{Digest, Sha256};

/// sha256 en hex minúscula.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
