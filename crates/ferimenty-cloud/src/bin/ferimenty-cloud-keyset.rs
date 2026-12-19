//! Genera claves Ed25519 y firma el FKS1 en la máquina que custodia la raíz.
use ed25519_dalek::{SigningKey, VerifyingKey};
use ferimenty_cloud::dev::SystemClock;
use ferimenty_cloud_core::ports::Clock;
use ferimenty_licensing::keys::{KeyDesc, KeySetDoc, KeySetStatus, seal_keyset};
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [action, private_file] if action == "generate" => generate(private_file),
        [action, root_file, service_public, kid, serial] if action == "sign" => {
            sign(root_file, service_public, kid, serial.parse()?)
        }
        _ => Err("uso: ferimenty-cloud-keyset generate PRIVADA | sign RAIZ_PRIVADA SERVICIO_PUBLICA KID SERIAL".into()),
    }
}

fn generate(private_file: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut seed = [0; 32];
    getrandom::fill(&mut seed)?;
    let key = SigningKey::from_bytes(&seed);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    writeln!(options.open(private_file)?, "{}", hex::encode(seed))?;
    println!("{}", hex::encode(key.verifying_key().as_bytes()));
    Ok(())
}

fn sign(
    root_file: &str,
    service_public: &str,
    kid: &str,
    serial: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut root_seed = [0; 32];
    hex::decode_to_slice(std::fs::read_to_string(root_file)?.trim(), &mut root_seed)?;
    let root = SigningKey::from_bytes(&root_seed);
    let mut pk = [0; 32];
    hex::decode_to_slice(service_public, &mut pk)?;
    if VerifyingKey::from_bytes(&pk)? == root.verifying_key() {
        return Err("la raíz no puede firmar como servicio".into());
    }
    let doc = KeySetDoc::new(
        serial,
        SystemClock.now(),
        vec![KeyDesc {
            kid: kid.into(),
            pk: hex::encode(pk),
            status: KeySetStatus::Active,
            verify_until: None,
        }],
    );
    println!("{}", seal_keyset(&doc, &root)?);
    Ok(())
}
