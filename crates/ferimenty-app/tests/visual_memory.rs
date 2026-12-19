mod common;
use common::{Opts, create_req, harness};
use ferimenty_domain::Character;
use ferimenty_ports::{ProjectRepository, ProjectService};

#[tokio::test]
async fn copying_is_explicit_and_survives_edits_to_the_original() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(3)).await.unwrap().id;
    let mut next = create_req(3);
    next.ajustes.ia.cast_from_project = Some(id.clone());
    assert!(h.app.create(next.clone()).await.is_err());
    let mut source = h.app.get(&id).await.unwrap();
    source.personajes.push(Character {
        nombre: "Inés".into(),
        descripcion: "Mujer de pelo rizado y camisa roja".into(),
        symbol_id: "cuerpo".into(),
    });
    h.repo.save(&source, source.version).await.unwrap();
    let second = h.app.create(next).await.unwrap().id;
    let separate = h.app.create(create_req(3)).await.unwrap().id;
    assert!(
        h.app
            .get(&separate)
            .await
            .unwrap()
            .ajustes
            .ia
            .visual_cast
            .is_empty()
    );
    let mut source = h.app.get(&id).await.unwrap();
    source.personajes.clear();
    h.repo.save(&source, source.version).await.unwrap();
    let snapshot = h.app.get(&second).await.unwrap().ajustes.ia.visual_cast;
    assert_eq!(snapshot.len(), 1);
    assert_eq!(snapshot[0].name, "Inés");
    assert_eq!(snapshot[0].look.hair, ferimenty_domain::HairShape::Curly);
}
