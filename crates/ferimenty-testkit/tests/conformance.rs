//! Las suites de conformidad ejecutadas contra los fakes y repositorios en memoria.

use ferimenty_testkit::{
    FakeAligner, FakeAssembler, FakeCapturer, FakeLlm, FakeTts, MemoryArtifactStore,
    MemoryRepository,
};

ferimenty_testkit::repository_suite!(memory_repository, MemoryRepository::new());
ferimenty_testkit::artifact_store_suite!(memory_artifacts, MemoryArtifactStore::new());
ferimenty_testkit::llm_backend_suite!(fake_llm, FakeLlm::new());
ferimenty_testkit::tts_suite!(fake_tts, FakeTts::new());
ferimenty_testkit::aligner_suite!(fake_aligner, FakeAligner);
ferimenty_testkit::capturer_suite!(fake_capturer, FakeCapturer::new());
ferimenty_testkit::motion_suite!(fake_motion_capturer, FakeCapturer::new());
ferimenty_testkit::assembler_suite!(fake_assembler, FakeAssembler::new());
