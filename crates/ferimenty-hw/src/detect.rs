use super::{Backend, Gpu, Hardware, MIB, Probe};
use serde_json::Value;

fn number(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str()?.trim().parse().ok())
}

fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|l| l.split_once(':'))
        .find_map(|(k, v)| (k.trim() == key).then(|| v.trim()))
}

fn mac(hw: &mut Hardware, p: &dyn Probe) {
    let sys = |key| p.command("sysctl", &["-n", key]);
    hw.cpu = sys("machdep.cpu.brand_string");
    hw.physical_cores = sys("hw.physicalcpu").and_then(|s| s.trim().parse().ok());
    hw.logical_cpus = sys("hw.logicalcpu").and_then(|s| s.trim().parse().ok());
    hw.ram_bytes = sys("hw.memsize").and_then(|s| s.trim().parse().ok());
    let silicon = sys("hw.optional.arm64").as_deref().map(str::trim) == Some("1");
    let displays = p
        .command("system_profiler", &["SPDisplaysDataType", "-json"])
        .and_then(|s| serde_json::from_str::<Value>(&s).ok());
    for card in displays
        .iter()
        .flat_map(|v| v["SPDisplaysDataType"].as_array())
        .flatten()
    {
        let Some(name) = card["sppci_model"].as_str().or(card["_name"].as_str()) else {
            continue;
        };
        let metal = silicon && name.starts_with("Apple");
        hw.gpus.push(Gpu {
            name: name.into(),
            backend: if metal {
                Backend::Metal
            } else {
                Backend::Display
            },
            total_bytes: None,
            usable_bytes: if metal {
                hw.ram_bytes.map(|b| b / 4 * 3)
            } else {
                None
            },
            driver: None,
        });
    }
}

fn linux(hw: &mut Hardware, p: &dyn Probe) {
    if let Some(cpu) = p.read("/proc/cpuinfo") {
        hw.cpu = field(&cpu, "model name")
            .or_else(|| field(&cpu, "Hardware"))
            .or_else(|| field(&cpu, "Processor"))
            .map(str::to_owned);
        let topology: std::collections::BTreeSet<_> = cpu
            .split("\n\n")
            .filter_map(|record| Some((field(record, "physical id")?, field(record, "core id")?)))
            .collect();
        hw.physical_cores = u32::try_from(topology.len()).ok().filter(|n| *n > 0);
        hw.logical_cpus = u32::try_from(
            cpu.lines()
                .filter(|l| {
                    l.split_once(':')
                        .is_some_and(|(k, _)| k.trim() == "processor")
                })
                .count(),
        )
        .ok()
        .filter(|n| *n > 0);
    }
    if let Some(mem) = p.read("/proc/meminfo") {
        let kib = |key| {
            field(&mem, key)?
                .split_whitespace()
                .next()?
                .parse::<u64>()
                .ok()?
                .checked_mul(1024)
        };
        hw.ram_bytes = kib("MemTotal");
        hw.available_ram_bytes = kib("MemAvailable");
    }
}

const WMI: &str = r#"
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$cpu=@(Get-CimInstance Win32_Processor)
@{
    cpu=$cpu[0].Name
    physical=[long](($cpu | Measure-Object NumberOfCores -Sum).Sum)
    logical=[long](($cpu | Measure-Object NumberOfLogicalProcessors -Sum).Sum)
    ram=(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
    free=(Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory
    gpu=@(Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion)
} | ConvertTo-Json -Compress -Depth 4
"#;

fn windows(hw: &mut Hardware, p: &dyn Probe) {
    let Some(data) = p
        .command(
            "powershell.exe",
            &["-NoProfile", "-NonInteractive", "-Command", WMI],
        )
        .and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok())
    else {
        return;
    };
    hw.cpu = data["cpu"].as_str().map(str::to_owned);
    hw.physical_cores = number(&data["physical"]).and_then(|n| n.try_into().ok());
    hw.logical_cpus = number(&data["logical"]).and_then(|n| n.try_into().ok());
    hw.ram_bytes = number(&data["ram"]);
    hw.available_ram_bytes = number(&data["free"]).and_then(|n| n.checked_mul(1024));
    for card in data["gpu"].as_array().into_iter().flatten() {
        if let Some(name) = card["Name"].as_str() {
            hw.gpus.push(Gpu {
                name: name.into(),
                backend: Backend::Display,
                driver: card["DriverVersion"].as_str().map(str::to_owned),
                total_bytes: None,
                usable_bytes: None,
            });
        }
    }
}

fn nvidia(p: &dyn Probe) -> Vec<Gpu> {
    let Some(text) = p.command(
        "nvidia-smi",
        &[
            "--query-gpu=name,memory.total,memory.free,driver_version",
            "--format=csv,noheader,nounits",
        ],
    ) else {
        return vec![];
    };
    text.lines()
        .filter_map(|l| {
            let cols: Vec<_> = l.split(',').map(str::trim).collect();
            let [name, total, free, driver] = cols.as_slice() else {
                return None;
            };
            let total_bytes = total.parse::<u64>().ok()?.checked_mul(MIB)?;
            Some(Gpu {
                name: (*name).into(),
                backend: Backend::Nvidia,
                total_bytes: Some(total_bytes),
                usable_bytes: free
                    .parse::<u64>()
                    .ok()
                    .and_then(|n| n.checked_mul(MIB))
                    .map(|n| n.min(total_bytes)),
                driver: Some((*driver).into()),
            })
        })
        .collect()
}

fn amd(p: &dyn Probe) -> Vec<Gpu> {
    let Some(Value::Object(cards)) = p
        .command(
            "rocm-smi",
            &["--showproductname", "--showmeminfo", "vram", "--json"],
        )
        .and_then(|s| serde_json::from_str(&s).ok())
    else {
        return vec![];
    };
    cards
        .into_iter()
        .filter_map(|(id, c)| {
            if !id.starts_with("card") {
                return None;
            }
            let total = number(&c["VRAM Total Memory (B)"])?;
            let used = number(&c["VRAM Total Used Memory (B)"]);
            Some(Gpu {
                name: c["Card series"]
                    .as_str()
                    .or(c["Card model"].as_str())
                    .unwrap_or(&id)
                    .into(),
                backend: Backend::Amd,
                driver: None,
                total_bytes: Some(total),
                usable_bytes: used.and_then(|n| total.checked_sub(n)),
            })
        })
        .collect()
}

pub fn detect(os: &str, p: &dyn Probe) -> Hardware {
    let mut hw = Hardware {
        os: os.into(),
        ..Hardware::default()
    };
    match os {
        "macos" => {
            mac(&mut hw, p);
            return hw;
        }
        "linux" => linux(&mut hw, p),
        "windows" => windows(&mut hw, p),
        _ => return hw,
    }
    let mut dedicated = nvidia(p);
    dedicated.extend(amd(p));
    if os == "linux" {
        for line in p.command("lspci", &[]).as_deref().unwrap_or("").lines() {
            if let Some((kind, name)) = line.split_once(": ")
                && [
                    "VGA compatible controller",
                    "3D controller",
                    "Display controller",
                ]
                .iter()
                .any(|k| kind.contains(k))
            {
                hw.gpus.push(Gpu {
                    name: name.into(),
                    backend: Backend::Display,
                    driver: None,
                    total_bytes: None,
                    usable_bytes: None,
                });
            }
        }
    }
    // Los proveedores de cálculo tienen la memoria precisa. Conserva la integrada
    // cuando también existe una tarjeta dedicada de otro fabricante.
    hw.gpus.retain(|g| {
        !dedicated.iter().any(|d| {
            let name = g.name.to_ascii_lowercase();
            g.name.eq_ignore_ascii_case(&d.name)
                || match d.backend {
                    Backend::Nvidia => name.contains("nvidia"),
                    Backend::Amd => {
                        name.contains("radeon") && name.contains(&d.name.to_ascii_lowercase())
                    }
                    _ => false,
                }
        })
    });
    hw.gpus.extend(dedicated);
    hw
}
