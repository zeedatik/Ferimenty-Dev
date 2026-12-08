use ferimenty_hw::{NativeProbe, detect, recommend};

fn main() {
    let hardware = detect(std::env::consts::OS, &NativeProbe);
    println!("{hardware:#?}");
    match recommend(&hardware) {
        Some(rec) => {
            println!("Modelo {} con num_ctx={}", rec.model, rec.num_ctx);
            if rec.gpu.is_none() {
                println!("Inferencia en CPU. La generación puede ser lenta.");
            }
        }
        None => println!("Memoria insuficiente o desconocida para recomendar un modelo."),
    }
}
