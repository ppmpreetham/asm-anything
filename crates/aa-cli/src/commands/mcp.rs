use std::io::{BufRead, Write};
use std::process::Command;

use miette::{IntoDiagnostic, Result};
use serde_json::{Value, json};

const TOOLS: &[(&str, &str, &[&str])] = &[
    ("analyze", "Rank functions by how much they would gain from SIMD assembly", &["path"]),
    ("extract", "Write the unit contract for one function", &["file", "function"]),
    ("scaffold", "Create asm/intrinsics stubs, compiler seeds and PROMPT.md for a unit", &["unit"]),
    ("record", "Record the original's behavior on generated inputs", &["unit"]),
    ("lint", "Expand, lint and assemble every variant for every ABI", &["unit"]),
    ("check", "Replay recorded cases against every variant with guard pages and clobber checks", &["unit"]),
    ("fuzz", "Compare variants with the live original on fresh inputs", &["unit"]),
    ("bench", "Time every variant against the original", &["unit"]),
    (
        "verify",
        "Prove each variant equivalent to the compiler's -O3 seed, memory-safe and ABI-correct (x86_64 and AArch64)",
        &["unit"],
    ),
    ("gate", "The definition of done", &["unit"]),
    ("enable", "Switch callers to the fastest passing variant, keeping the original as fallback", &["unit"]),
    ("disable", "Switch callers back to the original", &["unit"]),
    ("map", "List units and their status", &[]),
    ("doctor", "Check the toolchain", &[]),
];

fn tool_list() -> Value {
    let tools: Vec<Value> = TOOLS
        .iter()
        .map(|(name, about, args)| {
            let props: serde_json::Map<String, Value> = args.iter().map(|a| ((*a).to_owned(), json!({"type": "string"}))).collect();
            json!({"name": name, "description": about, "inputSchema": {"type": "object", "properties": props, "required": args}})
        })
        .collect();
    json!({ "tools": tools })
}

fn call(params: &Value) -> Result<Value> {
    let name = params["name"].as_str().unwrap_or_default();
    let spec = TOOLS.iter().find(|(n, ..)| *n == name);
    let Some((_, _, args)) = spec else {
        return Ok(json!({"content": [{"type": "text", "text": format!("unknown tool {name}")}], "isError": true}));
    };
    let values = args.iter().map(|a| params["arguments"][*a].as_str().unwrap_or_default().to_owned());
    let out =
        Command::new(std::env::current_exe().into_diagnostic()?).arg(name).args(values).output().into_diagnostic()?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    Ok(json!({"content": [{"type": "text", "text": text}], "isError": !out.status.success()}))
}

fn answer(msg: &Value) -> Result<Option<Value>> {
    let result = match msg["method"].as_str().unwrap_or_default() {
        "initialize" => {
            json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "asm-anything", "version": env!("CARGO_PKG_VERSION")}})
        }
        "tools/list" => tool_list(),
        "tools/call" => call(&msg["params"])?,
        "ping" => json!({}),
        _ if msg.get("id").is_none() => return Ok(None),
        other => {
            return Ok(Some(
                json!({"jsonrpc": "2.0", "id": msg["id"], "error": {"code": -32601, "message": format!("no method {other}")}}),
            ));
        }
    };
    Ok(msg.get("id").map(|id| json!({"jsonrpc": "2.0", "id": id, "result": result})))
}

pub fn run() -> Result<()> {
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let line = line.into_diagnostic()?;
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(reply) = answer(&msg)? {
            let mut out = stdout.lock();
            writeln!(out, "{reply}").into_diagnostic()?;
            out.flush().into_diagnostic()?;
        }
    }
    Ok(())
}
