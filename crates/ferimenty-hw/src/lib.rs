//! Inventario local y recomendación orientativa. Las pruebas inyectan todas las entradas.
mod detect;
pub use detect::detect;

pub const GIB: u64 = 1 << 30;
pub const MIB: u64 = 1 << 20;

pub trait Probe {
    fn command(&self, program: &str, args: &[&str]) -> Option<String>;
    fn read(&self, path: &str) -> Option<String>;
}

#[cfg(feature = "native-probes")]
pub struct NativeProbe;

#[cfg(feature = "native-probes")]
impl Probe for NativeProbe {
    fn command(&self, program: &str, args: &[&str]) -> Option<String> {
        let result = std::process::Command::new(program)
            .args(args)
            .env("LC_ALL", "C")
            .output()
            .ok()?;
        result
            .status
            .success()
            .then(|| String::from_utf8_lossy(&result.stdout).trim().to_owned())
    }
    fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Backend {
    Metal,
    Nvidia,
    Amd,
    Display,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    pub backend: Backend,
    pub driver: Option<String>,
    pub total_bytes: Option<u64>,
    /// VRAM libre o presupuesto de memoria unificada.
    pub usable_bytes: Option<u64>,
}

#[derive(Debug, Default)]
pub struct Hardware {
    pub os: String,
    pub cpu: Option<String>,
    pub physical_cores: Option<u32>,
    pub logical_cpus: Option<u32>,
    pub ram_bytes: Option<u64>,
    pub available_ram_bytes: Option<u64>,
    pub gpus: Vec<Gpu>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Recommendation {
    pub model: &'static str,
    pub num_ctx: u32,
    /// Ausente cuando se recomienda la ruta de CPU.
    pub gpu: Option<usize>,
}

/// No suma las memorias de dos tarjetas. En Apple la fila se clasifica por RAM instalada,
/// y se comprueba además que pesos y contexto entren en el presupuesto unificado.
pub fn recommend(hw: &Hardware) -> Option<Recommendation> {
    let best = hw
        .gpus
        .iter()
        .enumerate()
        .filter_map(|(i, g)| Some((i, g, g.usable_bytes?)))
        .filter(|(_, g, b)| g.backend != Backend::Display && *b >= 2 * GIB)
        .max_by_key(|(_, _, bytes)| *bytes);
    if let Some((index, gpu, budget)) = best {
        let tier = if gpu.backend == Backend::Metal {
            hw.ram_bytes.unwrap_or(budget)
        } else {
            budget
        };
        for (min_tier, min_budget, model, num_ctx) in [
            (48, 32, "qwen3:32b", 8192),
            (24, 14, "qwen3:14b", 8192),
            (16, 8, "qwen3:8b", 8192),
            (8, 5, "qwen3:4b", 4096),
            (6, 3, "qwen2.5:3b", 2048),
            (0, 2, "qwen2.5:1.5b", 2048),
        ] {
            if tier >= min_tier * GIB && budget >= min_budget * GIB {
                return Some(Recommendation {
                    model,
                    num_ctx,
                    gpu: Some(index),
                });
            }
        }
    }
    let ram = hw.available_ram_bytes.or(hw.ram_bytes)?;
    let model = match ram / GIB {
        0..=1 => return None,
        2..=3 => "qwen2.5:1.5b",
        4..=7 => "qwen2.5:3b",
        _ => "qwen3:4b",
    };
    Some(Recommendation {
        model,
        num_ctx: 2048,
        gpu: None,
    })
}

/// Lee la columna PROCESSOR de una salida ya obtenida de ollama ps para el modelo indicado.
pub fn loaded_on_gpu(ps: &str, model: &str) -> Option<bool> {
    let line = ps
        .lines()
        .find(|l| l.split_whitespace().next() == Some(model))?;
    if line
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .any(|w| w == ["100%", "GPU"])
    {
        Some(true)
    } else if line
        .split_whitespace()
        .any(|s| matches!(s, "CPU" | "CPU/GPU"))
    {
        Some(false)
    } else {
        None
    }
}
