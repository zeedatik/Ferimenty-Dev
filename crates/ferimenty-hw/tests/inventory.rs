use ferimenty_hw::*;
use std::collections::HashMap;

#[derive(Default)]
struct Fake<'a>(HashMap<&'a str, &'a str>);
impl Probe for Fake<'_> {
    fn command(&self, cmd: &str, args: &[&str]) -> Option<String> {
        let key = if cmd == "sysctl" { *args.get(1)? } else { cmd };
        self.0.get(key).map(|s| s.to_string())
    }
    fn read(&self, path: &str) -> Option<String> {
        self.0.get(path).map(|s| s.to_string())
    }
}
#[test]
fn mac_unified_memory_has_a_single_budget() {
    let fake = Fake(HashMap::from([
        ("hw.memsize", "8589934592"),
        ("hw.optional.arm64", "1"),
        ("hw.logicalcpu", "8"),
        ("hw.physicalcpu", "8"),
        ("machdep.cpu.brand_string", "Apple M1"),
        (
            "system_profiler",
            r#"{"SPDisplaysDataType":[{"sppci_model":"Apple M1"}]}"#,
        ),
    ]));
    let hw = detect("macos", &fake);
    assert_eq!(hw.cpu.as_deref(), Some("Apple M1"));
    assert_eq!(hw.logical_cpus, Some(8));
    assert_eq!(hw.gpus[0].usable_bytes, Some(6 * GIB));
    assert_eq!(
        recommend(&hw).unwrap(),
        Recommendation {
            model: "qwen3:4b",
            num_ctx: 4096,
            gpu: Some(0)
        }
    );
}
#[test]
fn windows_cim_and_dedicated_cards() {
    let windows = r#"{"cpu":"Intel Core","physical":8,"logical":16,"ram":34359738368,"free":16777216,"gpu":[{"Name":"Intel UHD Graphics","DriverVersion":"31"},{"Name":"NVIDIA RTX","DriverVersion":"56"}]}"#;
    let fake = Fake(HashMap::from([
        ("powershell.exe", windows),
        ("nvidia-smi", "NVIDIA RTX, 24576, 16384, 560.1"),
    ]));
    let hw = detect("windows", &fake);
    assert_eq!(hw.os, "windows");
    assert_eq!(hw.cpu.as_deref(), Some("Intel Core"));
    assert_eq!(hw.logical_cpus, Some(16));
    assert_eq!(hw.physical_cores, Some(8));
    assert_eq!(hw.ram_bytes, Some(32 * GIB));
    assert_eq!(hw.available_ram_bytes, Some(16 * GIB));
    assert_eq!(hw.gpus.len(), 2);
    assert_eq!(hw.gpus[0].backend, Backend::Display);
    assert_eq!(hw.gpus[1].driver.as_deref(), Some("560.1"));
    assert_eq!(hw.gpus[1].total_bytes, Some(24 * GIB));
    assert_eq!(
        recommend(&hw).unwrap(),
        Recommendation {
            model: "qwen3:8b",
            num_ctx: 8192,
            gpu: Some(1)
        }
    );
}

#[test]
fn linux_rocm_uses_free_memory() {
    let amd = r#"{"card0":{"Card series":"Radeon","VRAM Total Memory (B)":"25769803776","VRAM Total Used Memory (B)":"8589934592"}}"#;
    let fake = Fake(HashMap::from([
        ("rocm-smi", amd),
        (
            "lspci",
            "00:02.0 VGA compatible controller: Intel graphics\n03:00.0 Display controller: AMD Radeon",
        ),
    ]));
    let hw = detect("linux", &fake);
    assert_eq!(hw.gpus.len(), 2);
    assert_eq!(hw.gpus[1].backend, Backend::Amd);
    assert_eq!(hw.gpus[1].usable_bytes, Some(16 * GIB));
    assert_eq!(recommend(&hw).unwrap().model, "qwen3:8b");
}

#[test]
fn linux_cpu_only_and_unverified_integrated_gpu() {
    let mut fake = Fake(HashMap::from([
        (
            "/proc/cpuinfo",
            "processor : 0\nmodel name : AMD Ryzen\nprocessor : 1\n",
        ),
        (
            "/proc/meminfo",
            "MemTotal: 16777216 kB\nMemAvailable: 8388608 kB\n",
        ),
    ]));
    let hw = detect("linux", &fake);
    assert_eq!(hw.cpu.as_deref(), Some("AMD Ryzen"));
    assert_eq!(hw.logical_cpus, Some(2));
    assert!(hw.gpus.is_empty());
    assert_eq!(
        recommend(&hw).unwrap(),
        Recommendation {
            model: "qwen3:4b",
            num_ctx: 2048,
            gpu: None
        }
    );
    fake.0.insert(
        "lspci",
        "12:01.0 VGA compatible controller: Intel HD Graphics",
    );
    let hw = detect("linux", &fake);
    assert_eq!(hw.gpus[0].backend, Backend::Display);
    assert_eq!(recommend(&hw).unwrap().gpu, None);
}

#[test]
fn missing_probes_and_tier_boundaries() {
    for os in ["linux", "windows", "macos"] {
        assert_eq!(recommend(&detect(os, &Fake::default())), None);
    }
    for (free, model) in [
        (4, "qwen2.5:1.5b"),
        (6, "qwen2.5:3b"),
        (8, "qwen3:4b"),
        (16, "qwen3:8b"),
        (24, "qwen3:14b"),
        (48, "qwen3:32b"),
    ] {
        let output = format!("NVIDIA A, 49152, {}, 570", free * 1024);
        let hw = detect(
            "linux",
            &Fake(HashMap::from([("nvidia-smi", output.as_str())])),
        );
        assert_eq!(recommend(&hw).unwrap().model, model);
    }
}
#[test]
fn placement_is_checked_for_the_requested_loaded_model() {
    let ps = "NAME ID SIZE PROCESSOR CONTEXT UNTIL\na:4b 123 4 GB 100% GPU 4096 now\nb:8b 456 6 GB 100% CPU 8192 now\nc:14b 999 9 GB 50%/50% CPU/GPU 2048 now";
    assert_eq!(loaded_on_gpu(ps, "a:4b"), Some(true));
    assert_eq!(loaded_on_gpu(ps, "b:8b"), Some(false));
    assert_eq!(loaded_on_gpu(ps, "c:14b"), Some(false));
    assert_eq!(loaded_on_gpu(ps, "d"), None);
}
