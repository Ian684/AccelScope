mod explore;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::Path,
    process::{Command, ExitCode},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize, Serialize)]
struct Loop {
    key: String,
    name: String,
    line: u32,
    column: u32,
    kind: String,
    issues: Vec<String>,
    reads: BTreeMap<String, u32>,
    writes: BTreeMap<String, u32>,
    scalar_bytes: u32,
    ops: u32,
    rtl: Option<Value>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Design {
    n: u64,
    mhz: f64,
    link_gbs: f64,
    memory_gbs: f64,
    launch_us: f64,
    cpu_source: String,
    kernels: BTreeMap<String, Schedule>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Schedule {
    lanes: u32,
    ii: u32,
    depth: u32,
    cpu_ns: Option<f64>,
    #[serde(default)]
    samples_ns: Vec<f64>,
}
impl Design {
    fn check(&self) -> Result<()> {
        if !(1..=1 << 32).contains(&self.n)
            || ![self.mhz, self.link_gbs, self.memory_gbs]
                .iter()
                .all(|v| (0.000001..=1e6).contains(v))
            || !(0.0..=1e9).contains(&self.launch_us)
        {
            return Err("invalid n, clock, bandwidth or launch latency".into());
        }
        for (k, s) in &self.kernels {
            if [s.lanes, s.ii, s.depth].contains(&0)
                || s.cpu_ns
                    .iter()
                    .chain(&s.samples_ns)
                    .any(|v| !(1e-9..=1e12).contains(v))
            {
                return Err(format!("invalid lanes, II, depth or CPU timing for {k}").into());
            }
        }
        Ok(())
    }
}
#[derive(Serialize)]
struct Point {
    n: u64,
    cpu: Option<f64>,
    compute: f64,
    memory: f64,
    transfer: f64,
    device: f64,
    total: f64,
    speedup: Option<f64>,
    break_even_gbs: Option<f64>,
}
fn estimate(d: &Design, s: &Schedule, l: &Loop, n: u64, link: f64) -> Point {
    let bytes: u64 = l
        .reads
        .values()
        .chain(l.writes.values())
        .map(|&x| u64::from(x))
        .sum();
    let traffic = bytes as f64 * n as f64 + f64::from(l.scalar_bytes);
    let groups = n.div_ceil(u64::from(s.lanes));
    let cycles = f64::from(s.depth) + (groups - 1) as f64 * f64::from(s.ii);
    let compute = cycles / d.mhz;
    let memory = traffic / d.memory_gbs / 1000.;
    let transfer = if link == 0. {
        0.
    } else {
        traffic / (d.link_gbs * link) / 1000.
    };
    let device = compute.max(memory);
    let total = d.launch_us + transfer + device;
    let cpu = s.cpu_ns.map(|x| x * n as f64 / 1000.);
    Point {
        n,
        cpu,
        compute,
        memory,
        transfer,
        device,
        total,
        speedup: cpu.map(|c| c / total),
        // At parity the remaining time budget must cover the whole link transfer.
        break_even_gbs: cpu
            .map(|c| c - (d.launch_us + device))
            .filter(|&slack| slack > 0.)
            .map(|slack| traffic / (1000. * slack)),
    }
}
fn analyze(rows: Vec<Loop>, d: &Design) -> Result<Vec<Value>> {
    d.check()?;
    for key in d.kernels.keys() {
        if rows.iter().filter(|l| l.key == *key).count() != 1 {
            return Err(format!("profile key {key} missing or ambiguous; run scan again").into());
        }
    }
    let mut sizes: Vec<u64> = (0..=26).map(|i| 1 << i).collect();
    sizes.push(d.n);
    sizes.sort();
    sizes.dedup();
    let mut results = Vec::new();
    for l in rows {
        let mut modes = Vec::new();
        if let Some(s) = d.kernels.get(&l.key).filter(|_| l.issues.is_empty()) {
            for (title, factor) in [("Host transfer", 1.), ("4× link", 4.), ("Resident", 0.)] {
                let curve: Vec<_> = sizes
                    .iter()
                    .map(|&n| estimate(d, s, &l, n, factor))
                    .collect();
                let first = curve
                    .iter()
                    .find(|p| p.speedup.is_some_and(|x| x > 1.))
                    .map(|p| p.n);
                modes.push(json!({"title":title,"curve":curve,"first_win":first}));
            }
        }
        results.push(json!({"loop":l,"modes":modes}));
    }
    Ok(results)
}
fn scan(file: &str, flags: &[String]) -> Result<Vec<Loop>> {
    if flags.iter().any(|f| {
        !["-I", "-D", "-std="]
            .iter()
            .any(|p| f.starts_with(p) && f.len() > p.len())
    }) {
        return Err("supported flags: -Ipath -Dname=value -std=c++20".into());
    }
    let python = env::var_os("ACCELSCOPE_PYTHON").unwrap_or_else(|| {
        if cfg!(windows) {
            "python".into()
        } else {
            "python3".into()
        }
    });
    let mut cmd = Command::new(python);
    let vendor = env::current_exe()?
        .parent()
        .ok_or("missing binary directory")?
        .join("vendor");
    if vendor.is_dir() {
        cmd.env("PYTHONPATH", vendor);
    }
    let p = cmd
        .env("PYTHONSAFEPATH", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .args(["-c", include_str!("extract.py"), file])
        .args(flags)
        .output()?;
    if !p.status.success() {
        return Err(String::from_utf8_lossy(&p.stderr).to_string().into());
    }
    Ok(serde_json::from_slice(&p.stdout)?)
}
fn load(path: &str) -> Result<Design> {
    let text = fs::read_to_string(path)?;
    Ok(serde_json::from_str(text.trim_start_matches('\u{feff}'))?)
}
fn run() -> Result<()> {
    let a: Vec<_> = env::args().skip(1).collect();
    let help = "AccelScope 0.3 • FPGA offload screening\n  accelscope demo [OUTPUT_DIR]\n  accelscope scan FILE [-Ipath ...]\n  accelscope init FILE DESIGN.json [-Ipath ...]\n  accelscope analyze FILE DESIGN.json OUTPUT_DIR [-Ipath ...]\n  accelscope explore FILE DESIGN.json LOOP_KEY OUTPUT_DIR [-Ipath ...]\n  Use a new directory for reports. See README.md for the design schema.";
    let (rows, d, dir, source, rtl) = match a.first().map(String::as_str) {
        None | Some("-h" | "--help") => {
            println!("{help}");
            return Ok(());
        }
        Some("explore") if a.len() >= 5 => return explore::run(&a),
        Some("demo") if a.len() <= 2 => (
            serde_json::from_str(include_str!("../examples/loops.json"))?,
            serde_json::from_str(include_str!("../examples/measured.json"))?,
            a.get(1).map_or("demo-report", String::as_str),
            "kernels.c",
            serde_json::from_str::<Value>(include_str!("../examples/rtl.json"))?,
        ),
        Some("scan") if a.len() >= 2 => {
            println!("{}", serde_json::to_string_pretty(&scan(&a[1], &a[2..])?)?);
            return Ok(());
        }
        Some("init") if a.len() >= 3 => {
            use std::io::Write;
            let loops = scan(&a[1], &a[3..])?;
            let mut d: Design = serde_json::from_str(include_str!("../examples/design.json"))?;
            d.kernels.clear();
            for l in loops.into_iter().filter(|l| l.issues.is_empty()) {
                let schedule = Schedule {
                    lanes: 1,
                    ii: 1,
                    depth: 1,
                    cpu_ns: None,
                    samples_ns: vec![],
                };
                if d.kernels.insert(l.key, schedule).is_some() {
                    return Err("ambiguous loop key".into());
                }
            }
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&a[2])?;
            writeln!(f, "{}", serde_json::to_string_pretty(&d)?)?;
            println!(
                "{} candidate(s). Edit clock, bandwidth, schedule and cpu_ns before interpreting results.",
                d.kernels.len()
            );
            return Ok(());
        }
        Some("analyze") if a.len() >= 4 => (
            scan(&a[1], &a[4..])?,
            load(&a[2])?,
            a[3].as_str(),
            Path::new(&a[1])
                .file_name()
                .unwrap_or_default()
                .to_str()
                .unwrap_or("source"),
            Value::Null,
        ),
        _ => return Err(help.into()),
    };
    let results = analyze(rows, &d)?;
    let data = json!({"schema":1,"source":source,"design":d,"rows":results,"rtl":rtl});
    let raw = serde_json::to_string_pretty(&data)?;
    let html = include_str!("../web/report.html").replacen(
        "__REPORT_JSON__",
        &raw.replace('<', "\\u003c"),
        1,
    );
    let out = Path::new(dir);
    if out.exists() {
        return Err(format!("{dir} already exists; choose a new report directory").into());
    }
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(out)?;
    fs::write(out.join("report.json"), raw)?;
    fs::write(out.join("index.html"), html)?;
    println!(
        "AccelScope • {source}   N={}   FPGA model / CPU baseline",
        d.n
    );
    for r in &results {
        let speeds: Vec<_> = r["modes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                let win = m["curve"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| p["n"] == d.n)
                    .unwrap();
                let x = win["speedup"]
                    .as_f64()
                    .map_or("N/A".to_owned(), |x| format!("{x:.3}x"));
                format!("{} {x}", m["title"].as_str().unwrap())
            })
            .collect();
        let detail = if speeds.is_empty() {
            if r["loop"]["kind"] == "review" {
                r["loop"]["issues"].to_string()
            } else {
                "Schedule required".into()
            }
        } else {
            speeds.join("  ")
        };
        println!("  {:<24} {detail}", r["loop"]["key"].as_str().unwrap());
    }
    println!("Report: {}", out.join("index.html").display());
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("accelscope: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
