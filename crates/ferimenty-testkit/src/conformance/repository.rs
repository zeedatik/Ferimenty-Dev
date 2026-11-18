use crate::FixedClock;
use crate::builders::{sample_event, sample_job, sample_project};
use chrono::Duration;
use ferimenty_domain::{FerimentyError, JobId, JobStatus, ProjectId};
use ferimenty_ports::{EventStore, JobRepository, ProjectRepository};

fn t0() -> chrono::DateTime<chrono::Utc> {
    FixedClock::default_instant()
}

pub async fn create_get_roundtrip(r: &dyn ProjectRepository) {
    let p = sample_project("p1", "Uno", t0());
    r.create(&p).await.unwrap();
    assert_eq!(r.get(&p.id).await.unwrap(), p);
}

pub async fn get_missing_is_not_found(r: &dyn ProjectRepository) {
    let e = r.get(&ProjectId::new("no-existe")).await.unwrap_err();
    assert!(matches!(e, FerimentyError::NotFound(_)), "{e:?}");
}

pub async fn list_orders_by_updated_desc(r: &dyn ProjectRepository) {
    for (id, mins) in [("a", 0), ("b", 20), ("c", 10)] {
        let p = sample_project(id, id, t0() + Duration::minutes(mins));
        r.create(&p).await.unwrap();
    }
    let ids: Vec<String> = r
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|s| s.id.0)
        .collect();
    assert_eq!(ids, ["b", "c", "a"]);
}

pub async fn save_bumps_version_and_persists(r: &dyn ProjectRepository) {
    let mut p = sample_project("p1", "Uno", t0());
    r.create(&p).await.unwrap();
    p.nombre = "Renombrado".into();
    let v = r.save(&p, p.version).await.unwrap();
    assert_eq!(v, p.version + 1);
    let got = r.get(&p.id).await.unwrap();
    assert_eq!(got.nombre, "Renombrado");
    assert_eq!(got.version, v);
}

pub async fn save_with_stale_version_conflicts(r: &dyn ProjectRepository) {
    let p = sample_project("p1", "Uno", t0());
    r.create(&p).await.unwrap();
    let v2 = r.save(&p, p.version).await.unwrap();
    // `p.version` quedó vieja.
    let e = r.save(&p, p.version).await.unwrap_err();
    assert_eq!(
        e,
        FerimentyError::Conflict {
            expected: p.version,
            actual: v2
        }
    );
    assert_eq!(r.get(&p.id).await.unwrap().version, v2);
}

pub async fn delete_removes_project(r: &dyn ProjectRepository) {
    let p = sample_project("p1", "Uno", t0());
    r.create(&p).await.unwrap();
    r.delete(&p.id).await.unwrap();
    assert!(matches!(
        r.get(&p.id).await.unwrap_err(),
        FerimentyError::NotFound(_)
    ));
    assert!(r.list().await.unwrap().is_empty());
}

pub async fn job_upsert_get_and_missing<R: JobRepository + ProjectRepository>(r: &R) {
    r.create(&sample_project("p1", "Uno", t0())).await.unwrap();
    let mut j = sample_job("j1", "p1", JobStatus::Queued, t0());
    r.upsert(&j).await.unwrap();
    assert_eq!(JobRepository::get(r, &j.id).await.unwrap(), j);
    j.status = JobStatus::Running;
    j.percent = 42.0;
    r.upsert(&j).await.unwrap();
    assert_eq!(JobRepository::get(r, &j.id).await.unwrap(), j);
    let e = JobRepository::get(r, &JobId::new("zz")).await.unwrap_err();
    assert!(matches!(e, FerimentyError::NotFound(_)), "{e:?}");
}

pub async fn job_list_by_project_filters_and_limits<R: JobRepository + ProjectRepository>(r: &R) {
    for p in ["p1", "p2"] {
        r.create(&sample_project(p, p, t0())).await.unwrap();
    }
    for (id, p, mins) in [
        ("j1", "p1", 0),
        ("j2", "p1", 1),
        ("j3", "p1", 2),
        ("j4", "p2", 3),
    ] {
        let j = sample_job(id, p, JobStatus::Succeeded, t0() + Duration::minutes(mins));
        r.upsert(&j).await.unwrap();
    }
    let all = r.list_by_project(&ProjectId::new("p1"), 10).await.unwrap();
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|j| j.project_id.as_str() == "p1"));
    let two = r.list_by_project(&ProjectId::new("p1"), 2).await.unwrap();
    assert_eq!(two.len(), 2);
}

pub async fn job_mark_interrupted_on_boot<R: JobRepository + ProjectRepository>(r: &R) {
    r.create(&sample_project("p1", "Uno", t0())).await.unwrap();
    r.upsert(&sample_job("run", "p1", JobStatus::Running, t0()))
        .await
        .unwrap();
    r.upsert(&sample_job("ok", "p1", JobStatus::Succeeded, t0()))
        .await
        .unwrap();
    let n = r.mark_interrupted_on_boot().await.unwrap();
    assert!(n >= 1, "debe marcar al menos el job Running");
    let run = JobRepository::get(r, &JobId::new("run")).await.unwrap();
    assert_eq!(run.status, JobStatus::Interrupted);
    let ok = JobRepository::get(r, &JobId::new("ok")).await.unwrap();
    assert_eq!(ok.status, JobStatus::Succeeded);
    assert_eq!(
        r.mark_interrupted_on_boot().await.unwrap(),
        0,
        "idempotente"
    );
}

pub async fn event_seq_monotonic_per_project(r: &dyn EventStore) {
    let (a, b) = (ProjectId::new("pa"), ProjectId::new("pb"));
    assert_eq!(r.last_seq(&a).await, 0);
    let s1 = r.append(sample_event("pa", 1)).await.unwrap();
    let s2 = r.append(sample_event("pa", 2)).await.unwrap();
    let sb = r.append(sample_event("pb", 1)).await.unwrap();
    assert!(s1 >= 1 && s2 > s1, "monótono: {s1} {s2}");
    assert_eq!(sb, s1, "el contador es por proyecto");
    assert_eq!(r.last_seq(&a).await, s2);
    assert_eq!(r.last_seq(&b).await, sb);
}

pub async fn event_since_ordered_and_limited(r: &dyn EventStore) {
    let p = ProjectId::new("pa");
    let mut seqs = Vec::new();
    for n in 1..=5 {
        seqs.push(r.append(sample_event("pa", n)).await.unwrap());
    }
    let all = r.since(&p, 0, 100).await.unwrap();
    assert_eq!(all.iter().map(|e| e.seq).collect::<Vec<_>>(), seqs);
    assert!(all.iter().all(|e| e.project_id == p));
    let tail = r.since(&p, seqs[1], 100).await.unwrap();
    assert_eq!(tail.iter().map(|e| e.seq).collect::<Vec<_>>(), seqs[2..]);
    let limited = r.since(&p, 0, 2).await.unwrap();
    assert_eq!(limited.iter().map(|e| e.seq).collect::<Vec<_>>(), seqs[..2]);
    assert!(r.since(&p, seqs[4], 10).await.unwrap().is_empty());
    assert!(
        r.since(&ProjectId::new("otro"), 0, 10)
            .await
            .unwrap()
            .is_empty()
    );
}
