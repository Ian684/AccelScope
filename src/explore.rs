use super::*;
use std::io::Write;
use std::process::Stdio;

#[derive(Deserialize, Serialize)]
struct Feedback {
    yosys: String,
    nextpnr: String,
    results: Vec<Core>,
}
#[derive(Deserialize, Serialize)]
struct Core {
    name: String,
    lanes: u32,
    depth: u32,
    verified: bool,
    protocol_steps: u32,
    fmax: f64,
    lut: u32,
    ff: u32,
    carry: u32,
    logic_cells: u32,
    sha256: String,
    source: String,
}

#[derive(Serialize)]
struct Candidate {
    core: usize,
    banks: u32,
    ii: u32,
    mhz: f64,
    host: Point,
    resident: Point,
    ideal: Point,
    pareto: bool,
}

fn dominates(a: &Candidate, b: &Candidate, cores: &[Core]) -> bool {
    let (x, y) = (&cores[a.core], &cores[b.core]);
    let no_worse =
        a.host.total <= b.host.total && x.lut <= y.lut && x.ff <= y.ff && a.banks <= b.banks;
    no_worse && (a.host.total < b.host.total || x.lut < y.lut || x.ff < y.ff || a.banks < b.banks)
}

fn rank(d: &mut Design, l: &Loop, cores: &[Core]) -> Result<Vec<Candidate>> {
    let target = d.mhz;
    let baseline = d
        .kernels
        .get(&l.key)
        .ok_or("profile needs a matching loop key")?;
    let mut rows = Vec::new();
    for (index, c) in cores.iter().enumerate() {
        if !c.verified
            || !matches!(c.lanes, 1 | 2 | 4 | 8)
            || c.depth == 0
            || c.depth > 64
            || c.protocol_steps != c.depth + 4
            || c.fmax <= 0.
            || !c.fmax.is_finite()
        {
            return Err("invalid or unverified implementation".into());
        }
        for banks in [1, 2, 4, 8].into_iter().filter(|&b| b <= c.lanes) {
            let sched = Schedule {
                lanes: c.lanes,
                ii: c.lanes.div_ceil(banks),
                depth: c.depth,
                cpu_ns: baseline.cpu_ns,
                samples_ns: vec![],
            };
            // Each buffer is independently banked. Feed groups with bubbles
            // when there are fewer words per cycle than datapath lanes.
            d.mhz = target;
            let ideal = estimate(d, &sched, l, d.n, 1.);
            d.mhz = target.min(0.9 * c.fmax);
            rows.push(Candidate {
                core: index,
                banks,
                ii: sched.ii,
                mhz: d.mhz,
                host: estimate(d, &sched, l, d.n, 1.),
                resident: estimate(d, &sched, l, d.n, 0.),
                ideal,
                pareto: false,
            });
        }
    }
    d.mhz = target;
    if rows.is_empty() {
        return Err("no synthesis results".into());
    }
    rows.sort_by(|a, b| a.host.total.total_cmp(&b.host.total));
    for i in 0..rows.len() {
        rows[i].pareto = !rows.iter().any(|other| dominates(other, &rows[i], cores));
    }
    Ok(rows)
}

pub(super) fn run(a: &[String]) -> Result<()> {
    let mut d = load(&a[2])?;
    d.check()?;
    let mut selected = scan(&a[1], &a[5..])?.into_iter().filter(|l| l.key == a[3]);
    let l = selected.next().ok_or("no matching loop; run scan first")?;
    if selected.next().is_some() {
        return Err("ambiguous loop key".into());
    }
    let ir = l.rtl.as_ref().ok_or(concat!(
        "RTL requires one direct assignment over two unsigned 32-bit input arrays ",
        "and one distinct output. See README."
    ))?;
    if !d.kernels.contains_key(&l.key) {
        return Err("loop key missing in profile".into());
    }
    if !(1.0..=1000.0).contains(&d.mhz) {
        return Err("explore target must be 1–1000 MHz".into());
    }
    let root = env::current_dir()?;
    if !root.join("node_modules/@yowasp/nextpnr-ice40").is_dir()
        || !root.join("node_modules/@yowasp/yosys").is_dir()
    {
        return Err(
            "run npm ci --ignore-scripts from the AccelScope folder before exploration".into(),
        );
    }
    let out = root.join(&a[4]);
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(&out)?;
    let req = json!({"rtl":ir,"mhz":d.mhz});
    fs::write(out.join("request.json"), serde_json::to_vec_pretty(&req)?)?;
    let mut child = Command::new("node")
        .args(["--input-type=module", "-"])
        .arg(&out)
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("missing Node stdin")?
        .write_all(include_bytes!("../tools/flow.mjs"))?;
    if !child.wait()?.success() {
        return Err(
            "hardware flow failed; intermediate files retained, no ranking published".into(),
        );
    }
    let fb: Feedback = serde_json::from_slice(&fs::read(out.join("feedback.json"))?)?;
    let rows = rank(&mut d, &l, &fb.results)?;
    let best = &rows[0];
    println!(
        "{} schedules, {} Pareto points. Fastest host estimate: {} / {} banks per buffer / {:.2} us",
        rows.len(),
        rows.iter().filter(|r| r.pareto).count(),
        fb.results[best.core].name,
        best.banks,
        best.host.total
    );
    let passed = fb.results.iter().filter(|c| c.fmax >= d.mhz).count();
    println!(
        "{passed}/{} cores meet the {:.2} MHz target in the routed test harness.",
        fb.results.len(),
        d.mhz
    );
    if let Some(speedup) = best.host.speedup {
        println!("Modeled host speedup: {speedup:.4}x. No physical board measurement.");
    }
    let mut csv = fs::File::create(out.join("schedules.csv"))?;
    writeln!(
        csv,
        "core,lanes,banks_per_buffer,ii,depth,lut4,ff,carry,harness_lc,routed_mhz,target_met,model_mhz,nominal_host_us,host_us,resident_us,cpu_us,host_speedup,resident_speedup,pareto"
    )?;
    let optional = |x: Option<f64>| x.map(|v| v.to_string()).unwrap_or_default();
    for r in &rows {
        let c = &fb.results[r.core];
        writeln!(
            csv,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            c.name,
            c.lanes,
            r.banks,
            r.ii,
            c.depth,
            c.lut,
            c.ff,
            c.carry,
            c.logic_cells,
            c.fmax,
            c.fmax >= d.mhz,
            r.mhz,
            r.ideal.total,
            r.host.total,
            r.resident.total,
            optional(r.host.cpu),
            optional(r.host.speedup),
            optional(r.resident.speedup),
            r.pareto
        )?;
    }
    let data = json!({"schema":1,"design":d,"loop":l,"feedback":fb,"rows":rows});
    let raw = serde_json::to_string_pretty(&data)?;
    let html = include_str!("../web/explore.html").replacen(
        "__EXPLORE_JSON__",
        &raw.replace('<', "\\u003c"),
        1,
    );
    fs::write(out.join("results.json"), raw)?;
    fs::write(out.join("index.html"), html)?;
    println!("Report: {}", out.join("index.html").display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn core(lanes: u32, mhz: f64, lut: u32) -> Core {
        Core {
            name: "sample".into(),
            lanes,
            depth: 1,
            verified: true,
            protocol_steps: 5,
            fmax: mhz,
            lut,
            ff: lanes * 32,
            carry: 0,
            logic_cells: lut,
            sha256: String::new(),
            source: String::new(),
        }
    }
    fn fixture() -> (Design, Loop) {
        let d = serde_json::from_str(include_str!("../examples/measured.json")).unwrap();
        let mut l: Vec<Loop> =
            serde_json::from_str(include_str!("../examples/loops.json")).unwrap();
        (d, l.remove(0))
    }
    #[test]
    fn routed_clock_caps_throughput() {
        let (mut d, l) = fixture();
        let rows = rank(&mut d, &l, &[core(2, 100., 50)]).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].mhz, 90.);
        assert_eq!(rows[0].ii, 1);
        assert_eq!(rows[1].ii, 2);
        assert!(rows[0].host.total > rows[0].ideal.total);
        assert_eq!(d.mhz, 250.);
    }
    #[test]
    fn rejects_unverified_results() {
        let (mut d, l) = fixture();
        let mut c = core(1, 100., 32);
        c.verified = false;
        assert!(rank(&mut d, &l, &[c]).is_err());
        assert!(rank(&mut d, &l, &[]).is_err());
        let mut unchecked = core(1, 100., 32);
        unchecked.protocol_steps = 0;
        assert!(rank(&mut d, &l, &[unchecked]).is_err());
    }
    #[test]
    fn excludes_dominated_and_preserves_tradeoffs() {
        let (mut d, l) = fixture();
        let rows = rank(
            &mut d,
            &l,
            &[core(1, 200., 32), core(1, 100., 64), core(2, 190., 80)],
        )
        .unwrap();
        assert!(rows.iter().find(|r| r.core == 0).unwrap().pareto);
        assert!(!rows.iter().find(|r| r.core == 1).unwrap().pareto);
        assert_eq!(rows[0].core, 2);
        assert!(rows[0].pareto);
    }
}
