use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_cprime-compiler"))
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn collect_cp(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_cp(&path, out);
        } else if path.extension().and_then(|s| s.to_str()) == Some("cp") {
            out.push(path);
        }
    }
}

#[test]
fn every_example_passes_front_end_check() {
    let mut files = Vec::new();
    collect_cp(&repo().join("examples"), &mut files);
    assert!(!files.is_empty(), "no .cp examples found");
    for file in files {
        let out = Command::new(bin()).arg(&file).arg("--check").output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success(),
            "`--check` failed for {}:\n{stderr}",
            file.display()
        );
    }
}

#[cfg(feature = "codegen")]
#[test]
fn demo_examples_compile_and_run() {
    let runnable = [
        "advanced_demo",
        "all_features",
        "beginner_example",
        "cpp_style_class_demo",
        "cpp_style_generic_class",
        "everything_test",
        "unique_cpp_style",
        "calculator",
        "demo",
        "feature_demo",
        "hashmap_test",
        "hello_pipeline",
        "ini_test",
        "io_test",
        "json_test",
        "map_test",
        "stdlib_demo",
        "string_test",
        "sys_test",
        "vec_test",
    ];
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("example-runs");
    std::fs::create_dir_all(&runs).unwrap();
    for name in runnable {
        let src = repo().join("examples").join(format!("{name}.cp"));
        let exe = runs.join(format!("{name}.exe"));
        let out = Command::new(bin())
            .arg(&src)
            .arg("--link")
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "link failed for {name}:\n{stderr}");

        let run = Command::new(&exe).current_dir(&runs).output().unwrap();
        let stdout = String::from_utf8_lossy(&run.stdout);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(
            run.status.success(),
            "run failed for {name} (exit code {:?}):\n{stdout}\n{stderr}",
            run.status.code()
        );
    }
}
/// Build `source` with the compiler, run it, and return (exit code, stdout, stderr).
#[cfg(feature = "codegen")]
fn build_and_run(name: &str, source: &str) -> (Option<i32>, String, String) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("regressions");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{name}.cp"));
    let vec = repo().join("examples/std/vec.cp");
    let source = source.replace("VEC", &vec.display().to_string().replace('\\', "/"));
    std::fs::write(&file, source).unwrap();
    let out = Command::new(bin()).arg(&file).arg("--run").output().unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[cfg(feature = "codegen")]
#[test]
fn regression_programs_behave() {
    let cases: &[(&str, &str, i32, &str, &str)] = &[
        ("void_main", "fn main() { println(\"hi\"); }", 0, "hi\n", ""),
        (
            "empty_for",
            "include \"VEC\";\nfn main() { let mut v: Vec[i32] = Vec::new(); for x in v { println(x); } println(1); }",
            0,
            "1\n",
            "",
        ),
        (
            "array_literals",
            "struct S { a: [i32; 2] }\nfn sum(a: [i32; 3]) -> i32 { return a[0] + a[1] + a[2]; }\nfn main() { let s: S = S { a: [4, 5] }; println(sum([1, 2, 3])); println(s.a[1]); }",
            0,
            "6\n5\n",
            "",
        ),
        (
            "tail_match",
            "fn f(b: bool) -> i32 { match b { true => 7, false => 8, } }\nfn main() { println(f(true)); }",
            0,
            "7\n",
            "",
        ),
        (
            "array_bounds",
            "fn main() { let a: [i32; 2] = [1, 2]; let i: i32 = -1; println(a[i]); }",
            101,
            "",
            "out of bounds",
        ),
        (
            "vec_bounds",
            "include \"VEC\";\nfn main() { let v: Vec[i32] = Vec::new(); println(v.get(3)); }",
            101,
            "",
            "out of bounds",
        ),
        (
            "div_zero",
            "fn main() { let z: i32 = 0; println(5 / z); }",
            101,
            "",
            "division by zero",
        ),
    ];
    for (name, source, code, stdout, stderr) in cases {
        let got = build_and_run(name, source);
        assert_eq!(got.0, Some(*code), "{name}: {}", got.2);
        assert_eq!(&got.1, stdout, "{name}");
        assert!(got.2.contains(stderr), "{name}: {}", got.2);
    }
}

#[test]
fn missing_return_is_rejected_and_included_lines_are_reported() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("diagnostics");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("lib.cp"), "fn a() -> i32 { return 1; }\n\n\n").unwrap();
    std::fs::write(
        dir.join("main.cp"),
        "include \"lib.cp\";\nfn f(x: i32) -> i32 { if x > 0 { return 1; } }\nfn main() -> i32 { return 0; }\n",
    )
    .unwrap();
    let out = Command::new(bin()).arg(dir.join("main.cp")).arg("--check").output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(stderr.contains("main.cp:2:"), "{stderr}");
    assert!(stderr.contains("does not return a value"), "{stderr}");
}
