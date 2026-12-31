//! Benchmark: permission decisions (casbin, deny beats allow) and column grants.

use criterion::{criterion_group, criterion_main, Criterion};
use headla_access::{allowed_columns, Access};
use headla_core::*;
use std::hint::black_box;

fn grant(role: &str, coll: &str, privilege: &str, effect: &str) -> Grant {
    Grant::whole(role, coll, privilege, effect)
}

fn snapshot() -> Snapshot {
    let mut grants = vec![];
    for i in 0..20 {
        let coll = format!("c{i}");
        for p in PRIVILEGES {
            grants.push(grant("editor", &coll, p, "allow"));
        }
        grants.push(grant("no_deletes", &coll, "delete", "deny"));
    }
    let member = |role: &str| UserRole {
        user_id: "u".into(),
        role_id: role.into(),
    };
    Snapshot {
        grants,
        user_roles: vec![member("editor"), member("no_deletes")],
        ..Default::default()
    }
}

fn bench(c: &mut Criterion) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().build() else {
        return;
    };
    let Ok(access) = rt.block_on(Access::build(snapshot())) else {
        return;
    };
    let caller = access.caller_for("u");
    c.bench_function("can_update_allowed", |b| {
        b.iter(|| access.can(black_box(&caller), "c7", "update"))
    });
    c.bench_function("can_delete_denied", |b| {
        b.iter(|| access.can(black_box(&caller), "c7", "delete"))
    });
    c.bench_function("allowed_columns", |b| {
        b.iter(|| allowed_columns(&access.snap, black_box(&caller), "c7", "select"))
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
