use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};
fn call(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_accelscope"))
        .args(args)
        .output()
        .unwrap()
}
fn ok(args: &[&str]) -> String {
    let o = call(args);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}
struct Temp(PathBuf);
impl Temp {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("accelscope-{tag}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_string()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn demo_and_live_frontend_agree() {
    let t = Temp::new("live");
    let src = "examples/kernels.c";
    ok(&["demo", &t.path("cached")]);
    ok(&["analyze", src, "examples/measured.json", &t.path("live")]);
    let get = |s: &str| -> Value { serde_json::from_slice(&fs::read(t.path(s)).unwrap()).unwrap() };
    let live = get("live/report.json");
    assert_eq!(get("cached/report.json")["rows"], live["rows"]);
    assert_eq!(live["rows"][2]["loop"]["scalar_bytes"], 4);
    assert_eq!(live["rows"][3]["modes"], serde_json::json!([]));
    assert_eq!(live["rows"][4]["loop"]["kind"], "review");
    assert!(live["rtl"].is_null());
    assert!(!call(&["demo", &t.path("live")]).status.success());
}
#[test]
fn cpp_profile_roundtrip_unknown_cpu_and_escaped_output() {
    let t = Temp::new("cpp");
    let src = t.path("op.cpp");
    let cfg = t.path("profile.json");
    fs::write(
        &src,
        "namespace m { void f(unsigned *x,int n){for(int i=0;i<n;i++) x[i]+=7;} }",
    )
    .unwrap();
    ok(&["init", &src, &cfg]);
    assert!(!call(&["init", &src, &cfg]).status.success());
    let mut design: Value = serde_json::from_slice(&fs::read(&cfg).unwrap()).unwrap();
    design["cpu_source"] = Value::String("</script><b>oops</b>".to_owned());
    fs::write(&cfg, design.to_string()).unwrap();
    let text = ok(&["analyze", &src, &cfg, &t.path("out")]);
    assert!(text.contains("N/A"));
    let html = fs::read_to_string(t.path("out/index.html")).unwrap();
    assert!(!html.contains("</script><b>"));
    let report: Value =
        serde_json::from_slice(&fs::read(t.path("out/report.json")).unwrap()).unwrap();
    let row = &report["rows"][0];
    assert_eq!(row["loop"]["reads"]["x"], 4);
    assert_eq!(row["loop"]["writes"]["x"], 4);
    assert!(row["modes"][0]["curve"][0]["speedup"].is_null());
}
#[test]
fn invalid_input_and_empty_translation_unit_fail() {
    let t = Temp::new("invalid");
    for src in ["void bad( {", "int f(void){return 1;}"] {
        fs::write(t.path("bad.c"), src).unwrap();
        assert!(!call(&["scan", &t.path("bad.c")]).status.success());
    }
}
#[test]
fn conservative_review_for_control_flow_and_side_effects() {
    let t = Temp::new("effects");
    fs::write(
        t.path("r.c"),
        r#"
 int other(int);
 void test(int *x, int n) {
  for(int i=0;i<n;++i) if(x[i]) x[i]+=1;
  for(int i=0;i<n;++i) x[i]=other(x[i]);
  for(int i=0;i<n;++i){static int y=0; y+=1; x[i]+=y;}
  for(int i=0;i<n;++i) for(int j=0;j<n;++j) x[j]+=x[i];
 }"#,
    )
    .unwrap();
    let r: Vec<Value> = serde_json::from_str(&ok(&["scan", &t.path("r.c")])).unwrap();
    assert_eq!(r.len(), 5);
    assert!(r.iter().all(|l| l["kind"] == "review"));
}

#[test]
fn ir_preserves_argument_order_and_wraparound_constant() {
    let t = Temp::new("operand-order");
    fs::write(t.path("stream.c"),"void f(unsigned *z,unsigned *a,unsigned *dst,int n){ for(int i=0;i<n;i++) {dst[i]=(z[i]-a[i])^0xffffffffu;} }").unwrap();
    let scan: Vec<Value> = serde_json::from_str(&ok(&["scan", &t.path("stream.c")])).unwrap();
    let ir = &scan[0]["rtl"];
    assert_eq!(ir["inputs"], serde_json::json!(["a", "z"]));
    assert_eq!(ir["output"], "dst");
    assert_eq!(
        ir["tree"],
        serde_json::json!({"op":"^","a":{"op":"-","a":{"port":1},"b":{"port":0}},"b":{"constant":4294967295u32}})
    );
}

#[test]
fn unsupported_expressions_do_not_reach_hardware_tools() {
    let t = Temp::new("refuse");
    for (ty, expr) in [
        ("int", "a[i]+b[i]"),
        ("unsigned", "a[i]*b[i]"),
        ("unsigned", "a[i-1]^b[i]"),
        ("unsigned", "a[i]+b[i]+out[i]"),
        ("unsigned", "a[i]+b[i]+(unsigned)i"),
    ] {
        let source = format!(
            "void f({ty} *a,{ty} *b,{ty} *out,int n){{for(int i=0;i<n;++i)out[i]={expr};}}"
        );
        fs::write(t.path("bad.c"), source).unwrap();
        let output = call(&[
            "explore",
            &t.path("bad.c"),
            "examples/stream.json",
            "f:1",
            &t.path("result"),
        ]);
        assert!(!output.status.success());
        assert!(!t.0.join("result").exists());
        assert!(String::from_utf8_lossy(&output.stderr).contains("RTL requires"));
    }
}
