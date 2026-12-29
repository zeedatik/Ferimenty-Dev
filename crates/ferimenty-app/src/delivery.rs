//! Copia de los videos terminados a la carpeta del usuario (`[delivery]`), para que no tenga que buscarlos
//! en la carpeta interna de datos ni pulsar «Descargar». Un fallo aquí nunca rompe el ensamblado.

use ferimenty_domain::{FerimentyError, logic::delivery};
use std::path::{Path, PathBuf};

const MARK: &str = ".ferimenty-proyecto";

fn io(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(format!("entrega: {e}"))
}

/// Carpeta del proyecto dentro de la de entrega. Dos proyectos con el mismo nombre no comparten carpeta:
/// el segundo añade el comienzo de su identificador.
pub(crate) async fn project_folder(
    root: &Path,
    id: &str,
    name: &str,
) -> Result<PathBuf, FerimentyError> {
    let base = delivery::safe_name(name, "Video");
    let mut folder = root.join(&base);
    if let Ok(owner) = tokio::fs::read_to_string(folder.join(MARK)).await
        && owner.trim() != id
    {
        let short: String = id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(6)
            .collect();
        folder = root.join(format!("{base} ({short})"));
    }
    tokio::fs::create_dir_all(&folder).await.map_err(io)?;
    tokio::fs::write(folder.join(MARK), id).await.map_err(io)?;
    Ok(folder)
}

/// Copia `files` (origen, nombre del render) a `<root>/<proyecto>/<Proyecto vN.mp4>`. Cada archivo se escribe
/// con un nombre temporal y se renombra, así nunca queda un video a medias. Devuelve la carpeta.
pub(crate) async fn deliver(
    root: &Path,
    id: &str,
    name: &str,
    files: &[(PathBuf, String)],
) -> Result<PathBuf, FerimentyError> {
    let named: Vec<(PathBuf, String)> = files
        .iter()
        .map(|(source, render)| (source.clone(), delivery::friendly_file(name, render)))
        .collect();
    deliver_as(root, id, name, &named).await
}

/// Como `deliver`, pero con el nombre final ya decidido (p. ej. «Proyecto portada.png»).
pub(crate) async fn deliver_as(
    root: &Path,
    id: &str,
    name: &str,
    files: &[(PathBuf, String)],
) -> Result<PathBuf, FerimentyError> {
    let folder = project_folder(root, id, name).await?;
    for (source, final_name) in files {
        let final_name = delivery::safe_name(final_name, "archivo");
        let tmp = folder.join(format!(".{final_name}.part"));
        tokio::fs::copy(source, &tmp).await.map_err(io)?;
        tokio::fs::rename(&tmp, folder.join(&final_name))
            .await
            .map_err(io)?;
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn delivers_readable_copies_and_keeps_projects_apart() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("origen");
        tokio::fs::create_dir_all(&src).await.unwrap();
        let video = src.join("video_v1.mp4");
        tokio::fs::write(&video, b"mp4-uno").await.unwrap();
        let root = d.path().join("Documents/Ferimenty");

        let a = deliver(
            &root,
            "id-aaaaaaaa",
            "Dani y el alien",
            &[(video.clone(), "video_v1.mp4".into())],
        )
        .await
        .unwrap();
        assert_eq!(a, root.join("Dani y el alien"));
        assert_eq!(
            tokio::fs::read(a.join("Dani y el alien v1.mp4"))
                .await
                .unwrap(),
            b"mp4-uno"
        );
        assert!(
            !a.join(".video_v1.mp4.part").exists(),
            "sin restos temporales"
        );

        // Reentregar sobrescribe la misma copia; otro proyecto con el mismo nombre va a otra carpeta.
        tokio::fs::write(&video, b"mp4-dos").await.unwrap();
        deliver(
            &root,
            "id-aaaaaaaa",
            "Dani y el alien",
            &[(video.clone(), "video_v1.mp4".into())],
        )
        .await
        .unwrap();
        assert_eq!(
            tokio::fs::read(a.join("Dani y el alien v1.mp4"))
                .await
                .unwrap(),
            b"mp4-dos"
        );
        let b = deliver(
            &root,
            "id-bbbbbbbb",
            "Dani y el alien",
            &[(video, "video_v1.mp4".into())],
        )
        .await
        .unwrap();
        assert_ne!(a, b);
        assert!(
            b.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("Dani y el alien (")
        );
    }

    #[tokio::test]
    async fn a_hostile_name_cannot_leave_the_folder() {
        let d = tempfile::tempdir().unwrap();
        let video = d.path().join("v.mp4");
        tokio::fs::write(&video, b"x").await.unwrap();
        let root = d.path().join("Entrega");
        let out = deliver(
            &root,
            "id-1",
            "../../fuera",
            &[(video, "video_v1.mp4".into())],
        )
        .await
        .unwrap();
        assert!(out.starts_with(&root));
        assert!(!d.path().join("fuera").exists());
    }
}
