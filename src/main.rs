






use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

use cprime_compiler::ast::Program;
use cprime_compiler::lexer::Lexer;
use cprime_compiler::parser::Parser as CpParser;
use cprime_compiler::token::{SourceSpan, Token};


#[derive(Debug, Parser)]
#[command(
    name = "cprime",
    version,
    about = "Compiler for the C-Prime (.cp) systems programming language",
    long_about = "Compiler for the C-Prime (.cp) systems programming language.\n\n\
        cprime FILE.cp          build an executable\n\
        cprime --run FILE.cp    build and run it\n\
        cprime --check FILE.cp  type check only"
)]
struct Cli {
    /// Source file to compile
    #[arg(value_name = "FILE")]
    input: PathBuf,

    /// Print the tokens and stop
    #[arg(long)]
    lex: bool,

    /// Parse, print a summary and stop
    #[arg(long)]
    parse: bool,

    /// Type check and stop
    #[arg(long)]
    check: bool,

    /// Build the program and run it immediately
    #[arg(short, long)]
    run: bool,

    /// Optimise the generated code
    #[arg(short = 'O', long)]
    release: bool,

    /// Output path (an object file unless --link is given)
    #[arg(short = 'o', long, value_name = "PATH")]
    output: Option<PathBuf>,

    /// Also write LLVM IR to this path
    #[arg(long, value_name = "PATH")]
    emit_llvm: Option<PathBuf>,

    /// Link an executable at the output path
    #[arg(long, requires = "output")]
    link: bool,

    /// Extra library to link (repeatable)
    #[arg(long, value_name = "NAME")]
    link_lib: Vec<String>,

    /// Extra library search directory (repeatable)
    #[arg(long, value_name = "DIR")]
    lib_path: Vec<PathBuf>,

    /// Arguments passed to the program with --run (after `--`)
    #[arg(last = true, requires = "run")]
    args: Vec<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    run(cli)
}

/// Where each line of the include-expanded source came from.
type LineMap = Vec<(PathBuf, u32)>;

/// Print an error against the file and line the user actually wrote.
fn report(message: &str, source: &str, span: &SourceSpan, file: &str, map: &LineMap) {
    let loc = &span.start;
    let mut message = message.to_string();
    if let Some((path, line)) = map.get((loc.line as usize).saturating_sub(1)) {
        let from = format!("{file}:{}:", loc.line);
        let to = format!("{}:{line}:", path.display());
        message = message.replacen(&from, &to, 1);
    }
    eprintln!("error: {message}");
    print_diag(source, span, map);
}

fn print_diag(source: &str, span: &SourceSpan, map: &LineMap) {
    let loc = &span.start;
    let Some(line) = source.lines().nth(loc.line.saturating_sub(1) as usize) else {
        return;
    };
    let line = line.trim_end();
    let width = if span.start.line == span.end.line {
        span.end.column.saturating_sub(span.start.column).max(1) as usize
    } else {
        1
    };
    let col = loc.column.saturating_sub(1) as usize;
    let shown = map
        .get((loc.line as usize).saturating_sub(1))
        .map_or(loc.line as u32, |(_, l)| *l);
    let nwidth = format!("{shown}").len();
    let pad = " ".repeat(nwidth);
    eprintln!("{pad} |");
    eprintln!("{shown:>nwidth$} | {line}");
    eprintln!("{pad} | {}{}", " ".repeat(col), "^".repeat(width));
}

fn run(cli: Cli) -> ExitCode {
    let source = match std::fs::read_to_string(&cli.input) {
        Ok(src) => src,
        Err(err) => {
            eprintln!("error: failed to read `{}`: {err}", cli.input.display());
            return ExitCode::FAILURE;
        }
    };

    
    
    let dir = cli
        .input
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let mut stack = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut map = LineMap::new();
    let source = match expand_includes(&source, &cli.input, &dir, &mut stack, &mut seen, &mut map) {
        Ok(src) => src,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };

    let file_name = cli.input.display().to_string();
    let tokens = match Lexer::new(&source, file_name.clone()).tokenize() {
        Ok(tokens) => tokens,
        Err(err) => {
            let start = err.location().clone();
            let span = SourceSpan::new(start.clone(), start);
            report(&err.to_string(), &source, &span, &file_name, &map);
            return ExitCode::FAILURE;
        }
    };

    if cli.lex {
        dump_tokens(&tokens);
        return ExitCode::SUCCESS;
    }

    let mut parser = CpParser::new(tokens);
    let program = match parser.parse_program() {
        Ok(program) => program,
        Err(err) => {
            report(&err.to_string(), &source, err.span(), &file_name, &map);
            return ExitCode::FAILURE;
        }
    };

    if cli.parse {
        summarize_program(&program);
        return ExitCode::SUCCESS;
    }

    let errors = cprime_compiler::typechecker::check_program(&program);
    if !errors.is_empty() {
        for err in &errors {
            report(&err.to_string(), &source, err.span(), &file_name, &map);
        }
        eprintln!("error: type checking failed with {} error(s)", errors.len());
        return ExitCode::FAILURE;
    }

    if cli.check {
        println!("check succeeded: {} item(s), no semantic errors", program.items.len());
        return ExitCode::SUCCESS;
    }

    #[cfg(feature = "codegen")]
    {
        emit(&program, &cli)
    }

    #[cfg(not(feature = "codegen"))]
    {
        eprintln!("error: this build of cprime has no code generator; rebuild with `cargo build --release --features codegen`");
        ExitCode::from(2)
    }
}

#[cfg(feature = "codegen")]
fn emit(program: &Program, cli: &Cli) -> ExitCode {
    use cprime_compiler::codegen::{emit_llvm_ir_to_file, emit_object_with};

    if let Some(path) = &cli.emit_llvm {
        if let Err(err) = emit_llvm_ir_to_file(program, path) {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
        println!("wrote LLVM IR to `{}`", path.display());
        if cli.output.is_none() && !cli.run {
            return ExitCode::SUCCESS;
        }
    }

    if cli.run {
        return build_and_run(program, cli);
    }

    let ok = match &cli.output {
        Some(output) if !cli.link => match emit_object_with(program, output, cli.release) {
            Ok(()) => {
                println!("wrote object file to `{}`", output.display());
                true
            }
            Err(err) => {
                eprintln!("error: {err}");
                false
            }
        },
        Some(output) => link_object(program, output, cli, false),
        None => {
            let stem = cli.input.file_stem().unwrap_or_default();
            let mut output = PathBuf::from(stem);
            output.set_extension(std::env::consts::EXE_EXTENSION);
            if output == cli.input {
                eprintln!("error: refusing to overwrite the source file; pass -o");
                false
            } else {
                link_object(program, &output, cli, false)
            }
        }
    };
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(feature = "codegen")]
fn build_and_run(program: &Program, cli: &Cli) -> ExitCode {
    let dir = std::env::temp_dir().join(format!("cprime-run-{}", std::process::id()));
    if let Err(err) = std::fs::create_dir_all(&dir) {
        eprintln!("error: cannot create `{}`: {err}", dir.display());
        return ExitCode::FAILURE;
    }
    let exe = dir.join("program").with_extension(std::env::consts::EXE_EXTENSION);
    let code = if link_object(program, &exe, cli, true) {
        match std::process::Command::new(&exe).args(&cli.args).status() {
            Ok(status) => match status.code() {
                Some(c) => ExitCode::from(c as u8),
                None => {
                    eprintln!("error: program crashed ({status})");
                    ExitCode::FAILURE
                }
            },
            Err(err) => {
                eprintln!("error: failed to start the program: {err}");
                ExitCode::FAILURE
            }
        }
    } else {
        ExitCode::FAILURE
    };
    let _ = std::fs::remove_dir_all(&dir);
    code
}

#[cfg(feature = "codegen")]
fn link_object(program: &Program, output: &std::path::Path, cli: &Cli, quiet: bool) -> bool {
    use cprime_compiler::codegen::emit_object_with;

    let obj = output.with_extension("cprime.o");
    if let Err(err) = emit_object_with(program, &obj, cli.release) {
        eprintln!("error: {err}");
        return false;
    }
    let runtime = output.with_extension("cprime-runtime.c");
    if let Err(err) = std::fs::write(&runtime, include_str!("../runtime/runtime.c")) {
        eprintln!("error: cannot write `{}`: {err}", runtime.display());
        let _ = std::fs::remove_file(&obj);
        return false;
    }

    
    let clang = find_clang();
    let mut cmd = std::process::Command::new(&clang);
    cmd.arg(&obj).arg(&runtime).arg("-o").arg(output);
    for dir in &cli.lib_path {
        cmd.arg(format!("-L{}", dir.display()));
    }
    for lib in &cli.link_lib {
        cmd.arg(format!("-l{lib}"));
    }
    if !cfg!(windows) {
        cmd.arg("-lm");
    }
    let result = cmd.output();
    let _ = std::fs::remove_file(&obj);
    let _ = std::fs::remove_file(&runtime);
    match result {
        Ok(out) if out.status.success() => {
            if !quiet {
                println!("wrote executable to `{}`", output.display());
            }
            true
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            eprintln!(
                "error: linking with `{}` failed:\n{}",
                clang.display(),
                stderr.trim_end()
            );
            false
        }
        Err(err) => {
            eprintln!("error: failed to run `{}`: {err}", clang.display());
            false
        }
    }
}



#[cfg(feature = "codegen")]
fn find_clang() -> std::path::PathBuf {
    if let Some(path) = std::env::var_os("LLVM_SYS_221_PREFIX") {
        let candidate = std::path::PathBuf::from(path).join("bin").join("clang.exe");
        if candidate.is_file() {
            return candidate;
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in ["clang.exe", "clang-22.exe", "clang"] {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return candidate;
                }
            }
        }
    }
    ["C:\\Program Files\\LLVM\\bin\\clang.exe", "C:\\LLVM\\bin\\clang.exe"]
        .iter()
        .map(std::path::PathBuf::from)
        .find(|p| p.is_file())
        .unwrap_or_else(|| "clang".into())
}




fn expand_includes(
    source: &str,
    file: &std::path::Path,
    base_dir: &std::path::Path,
    stack: &mut Vec<std::path::PathBuf>,
    seen: &mut std::collections::HashSet<std::path::PathBuf>,
    map: &mut LineMap,
) -> Result<String, String> {
    let mut out = String::new();
    for (i, line) in source.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("include") {
            let rest = rest.trim_start();
            if let Some(inner) = rest.strip_prefix('"') {
                if let Some((path, tail)) = inner.split_once('"') {
                    if tail.trim() == ";" {
                        let path = base_dir.join(path);
                        let canon = std::fs::canonicalize(&path)
                            .map_err(|_| format!("include: cannot open `{}`", path.display()))?;
                        if stack.contains(&canon) {
                            return Err(format!(
                                "include: recursive include of `{}`",
                                path.display()
                            ));
                        }
                        if !seen.insert(canon.clone()) {
                            continue;
                        }
                        let text = std::fs::read_to_string(&path)
                            .map_err(|_| format!("include: cannot read `{}`", path.display()))?;
                        stack.push(canon);
                        let sub_dir = path
                            .parent()
                            .map(|p| p.to_path_buf())
                            .unwrap_or_else(|| std::path::PathBuf::from("."));
                        out.push_str(&expand_includes(&text, &path, &sub_dir, stack, seen, map)?);
                        stack.pop();
                        continue;
                    }
                }
            }
        }
        out.push_str(line);
        out.push('\n');
        map.push((file.to_path_buf(), i as u32 + 1));
    }
    Ok(out)
}


fn dump_tokens(tokens: &[Token]) {
    for token in tokens {
        let loc = &token.span.start;
        println!("{}:{}:{}", loc.line, loc.column, token.kind.describe());
    }
}


fn summarize_program(program: &Program) {
    println!("parsed {} item(s) successfully:", program.items.len());
    for (i, item) in program.items.iter().enumerate() {
        let loc = item.span().start.clone();
        println!("  [{}] {} (at {}:{})", i, item.summary(), loc.line, loc.column);
    }
}
