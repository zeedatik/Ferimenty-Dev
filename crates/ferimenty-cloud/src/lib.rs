//! Composición del servidor Cloud. **Solo desarrollo y pruebas**: sin la custodia de la raíz (P-8)
//! no hay llaves de producción, así que el servidor exige `FERIMENTY_CLOUD_DEV=1`, deriva sus llaves
//! de un secreto local, atiende únicamente en loopback y escribe el correo a un archivo.

pub mod dev;
pub mod settings;

pub use settings::{Settings, SettingsError};
