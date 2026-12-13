use super::*;
fn fixture() -> (Design, Vec<Loop>) {
    (
        serde_json::from_str(include_str!("../examples/measured.json")).unwrap(),
        serde_json::from_str(include_str!("../examples/loops.json")).unwrap(),
    )
}
#[test]
fn tail_group_and_pipeline_fill() {
    let (mut d, l) = fixture();
    let s = d.kernels.get_mut("add_u32:3").unwrap();
    s.ii = 3;
    s.depth = 2;
    let s = &d.kernels["add_u32:3"];
    let q = estimate(&d, s, &l[0], 17, 1.);
    assert_eq!(q.compute, 5. / 250.);
    assert_eq!(q.transfer, 204. / 8000.);
    assert_eq!(q.total, 8. + q.transfer + q.compute);
}
#[test]
fn traffic_counts_only_one_reduction_output() {
    let (d, l) = fixture();
    let q = estimate(&d, &d.kernels["dot_u16:18"], &l[2], 100, 1.);
    assert_eq!(q.transfer, 404. / 8000.);
}
#[test]
fn memory_floor_remains_when_resident() {
    let (mut d, l) = fixture();
    d.memory_gbs = 1.;
    let q = estimate(&d, &d.kernels["mix_u32:8"], &l[1], 1000, 0.);
    assert_eq!(q.transfer, 0.);
    assert_eq!(q.device, 12.);
    assert_eq!(q.total, 20.);
}
#[test]
fn malformed_and_stale_profiles_fail() {
    let (mut d, l) = fixture();
    d.link_gbs = 0.;
    assert!(d.check().is_err());
    d.link_gbs = 8.;
    d.kernels.get_mut("mix_u32:8").unwrap().ii = 0;
    assert!(d.check().is_err());
    d.kernels.get_mut("mix_u32:8").unwrap().ii = 1;
    assert!(analyze(l.into_iter().skip(1).collect(), &d).is_err());
}
#[test]
fn stronger_link_never_hurts_and_speedup_is_derived() {
    let (d, l) = fixture();
    for k in 0..24 {
        let n = 1 << k;
        let s = &d.kernels["mix_u32:8"];
        let a = estimate(&d, s, &l[1], n, 1.);
        let b = estimate(&d, s, &l[1], n, 4.);
        let c = estimate(&d, s, &l[1], n, 0.);
        assert!(a.total > b.total && b.total > c.total);
        assert_eq!(a.speedup, a.cpu.map(|x| x / a.total));
    }
}

#[test]
fn parity_bandwidth_reconstructs_cpu_time_or_reports_impossible() {
    let (mut d, l) = fixture();
    let s = &d.kernels["mix_u32:8"];
    let rate = estimate(&d, s, &l[1], d.n, 1.).break_even_gbs.unwrap();
    d.link_gbs = rate;
    let parity = estimate(&d, s, &l[1], d.n, 1.);
    assert!((parity.speedup.unwrap() - 1.).abs() < 1e-12);
    assert!(estimate(&d, s, &l[1], 2, 1.).break_even_gbs.is_none());
}
