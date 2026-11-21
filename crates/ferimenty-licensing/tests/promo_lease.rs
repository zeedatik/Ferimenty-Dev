//! PD-6 (CLOUD-C1 §4.4): pases y dias de referido solo en linea y con licencia de <= 48 h.

mod common;

use common::*;
use ferimenty_licensing::license::{LeaseSource, License, seal_license, verify_license};

fn promo(source: LeaseSource, exp_delta: i64) -> License {
    let mut l = premium_license("svc-2026-11", T0, T0 + 10 * DAY);
    let lease = l.lease.as_mut().unwrap();
    lease.fuente = source;
    lease.gracia_dias = 0;
    lease.generacion_offline = false;
    l.exp = T0 + exp_delta;
    l
}

#[test]
fn promo_license_up_to_48h_is_valid_and_longer_is_rejected() {
    let sk = test_sk("svc-2026-11");
    for src in [LeaseSource::Pase, LeaseSource::Referido] {
        let ok = seal_license(&promo(src, 48 * 3600), &sk).unwrap();
        verify_license(&ok, &trust(), T0).unwrap();
        assert!(seal_license(&promo(src, 48 * 3600 + 1), &sk).is_err());
    }
}

#[test]
fn subscription_lease_keeps_its_longer_window() {
    let l = premium_license("svc-2026-11", T0, T0 + 10 * DAY);
    assert!(l.exp > T0 + 48 * 3600);
    l.validate().unwrap();
}
