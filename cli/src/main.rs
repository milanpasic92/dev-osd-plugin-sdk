// SPDX-License-Identifier: MIT

use cargo_devosd::build::build_plugin;
use cargo_devosd::scaffold::{scaffold, ScaffoldOptions};
use cargo_devosd::validate::validate_manifest_str;
use std::path::PathBuf;

const USAGE: &str = "\
cargo devosd — build, validate and scaffold DevOsd plugins (plugin model v2, host ABI 2.0.0)

USAGE:
    cargo devosd <COMMAND> [OPTIONS]

COMMANDS:
    build [--path <DIR>]          Compile the WASM plugin in DIR (default: current directory) to
                                  wasm32-unknown-unknown (release), extract the Manifest v2 embedded
                                  by #[devosd::plugin], validate it against schema/plugin.schema.json
                                  and write dist/plugin.wasm + dist/devosd-plugin.json.
    validate <MANIFEST.json>      Validate an existing devosd-plugin.json manifest (WASM or web
                                  runtime) against the bundled Manifest v2 schema and host ABI 2.0.0
                                  rules.
    new <NAME> [--sdk-path <DIR>] Create a new WASM plugin project in ./NAME from templates/minimal.
                                  --sdk-path uses a local SDK checkout instead of the GitHub
                                  git dependency (useful for SDK development/offline builds).
                                  For a static web plugin, copy templates/web instead.
    init [DIR] [--sdk-path <DIR>] Scaffold a WASM plugin into an existing empty directory (default:
                                  current).
    help, --help, -h              Show this help.
    --version, -V                 Show the CLI version.

EXAMPLES:
    cargo install --path cli
    cargo devosd new my-plugin
    cd my-plugin
    cargo devosd build
    cargo devosd validate dist/devosd-plugin.json

ENVIRONMENT:
    CARGO_TARGET_DIR is respected by `build` (forwarded to cargo).
";

fn main() {
    let code = run();
    std::process::exit(code);
}

fn run() -> i32 {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<String> = if raw.first().map(String::as_str) == Some("devosd") {
        raw[1..].to_vec()
    } else {
        raw
    };

    let Some(command) = args.first() else {
        print!("{USAGE}");
        return 2;
    };

    match command.as_str() {
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            0
        }
        "--version" | "-V" => {
            println!("cargo-devosd {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "build" => cmd_build(&args[1..]),
        "validate" => cmd_validate(&args[1..]),
        "new" => cmd_new(&args[1..], true),
        "init" => cmd_new(&args[1..], false),
        other => {
            eprintln!("error: unknown subcommand '{other}'");
            eprintln!();
            eprint!("{USAGE}");
            2
        }
    }
}

fn cmd_build(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => {
                print!("{USAGE}");
                return 0;
            }
            "--path" | "-p" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    eprintln!("error: --path requires a directory");
                    return 2;
                };
                path = Some(PathBuf::from(value));
            }
            other if other.starts_with("--path=") => {
                path = Some(PathBuf::from(&other["--path=".len()..]));
            }
            other => {
                eprintln!("error: unknown build option '{other}'");
                return 2;
            }
        }
        index += 1;
    }
    let dir = path.unwrap_or_else(|| PathBuf::from("."));
    match build_plugin(&dir) {
        Ok(output) => {
            let id = output
                .manifest
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("?");
            let version = output
                .manifest
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("?");
            println!("built plugin '{id}' v{version}");
            println!(
                "  manifest: {}",
                output.manifest_path.display()
            );
            println!(
                "  wasm:     {} ({} bytes)",
                output.wasm_path.display(),
                output.wasm_size
            );
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

fn cmd_validate(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    for arg in args {
        match arg.as_str() {
            "--help" | "-h" => {
                print!("{USAGE}");
                return 0;
            }
            other if other.starts_with('-') => {
                eprintln!("error: unknown validate option '{other}'");
                return 2;
            }
            value => {
                if path.is_some() {
                    eprintln!("error: validate takes exactly one manifest path");
                    return 2;
                }
                path = Some(PathBuf::from(value));
            }
        }
    }
    let Some(path) = path else {
        eprintln!("error: validate requires a manifest path (e.g. dist/devosd-plugin.json)");
        return 2;
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("error: failed to read '{}': {err}", path.display());
            return 1;
        }
    };
    match validate_manifest_str(&text) {
        Ok(manifest) => {
            let id = manifest.get("id").and_then(|v| v.as_str()).unwrap_or("?");
            let version = manifest
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("?");
            println!("manifest is valid: '{id}' v{version} ({})", path.display());
            0
        }
        Err(errors) => {
            eprintln!("error: invalid manifest '{}':", path.display());
            for error in errors {
                eprintln!("  - {error}");
            }
            1
        }
    }
}

fn cmd_new(args: &[String], create_dir: bool) -> i32 {
    let mut positional: Vec<String> = Vec::new();
    let mut sdk_path: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => {
                print!("{USAGE}");
                return 0;
            }
            "--sdk-path" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    eprintln!("error: --sdk-path requires a directory");
                    return 2;
                };
                sdk_path = Some(PathBuf::from(value));
            }
            other if other.starts_with("--sdk-path=") => {
                sdk_path = Some(PathBuf::from(&other["--sdk-path=".len()..]));
            }
            other if other.starts_with('-') => {
                eprintln!("error: unknown option '{other}'");
                return 2;
            }
            value => positional.push(value.to_string()),
        }
        index += 1;
    }
    if positional.len() > 1 || (create_dir && positional.is_empty()) {
        if create_dir {
            eprintln!("error: usage: cargo devosd new <NAME> [--sdk-path <DIR>]");
        } else {
            eprintln!("error: usage: cargo devosd init [DIR] [--sdk-path <DIR>]");
        }
        return 2;
    }
    let (dir, name) = if create_dir {
        let name = positional[0].clone();
        let normalized = match cargo_devosd::scaffold::normalize_plugin_id(&name) {
            Ok(id) => id,
            Err(err) => {
                eprintln!("error: {err}");
                return 2;
            }
        };
        (PathBuf::from(&normalized), normalized)
    } else {
        match positional.first() {
            Some(arg) => {
                let path = PathBuf::from(arg);
                let fallback = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("plugin")
                    .to_string();
                (path, fallback)
            }
            None => {
                let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                let fallback = cwd
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("plugin")
                    .to_string();
                (cwd, fallback)
            }
        }
    };
    let options = ScaffoldOptions {
        dir: dir.clone(),
        name,
        sdk_path,
        create_dir,
    };
    match scaffold(&options) {
        Ok(files) => {
            println!("created DevOsd plugin project in {}", dir.display());
            for file in files {
                println!("  {}", file.display());
            }
            println!();
            println!("next steps:");
            println!("  cd {}", dir.display());
            println!("  cargo devosd build");
            println!("  # outputs: dist/plugin.wasm + dist/devosd-plugin.json");
            0
        }
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}
