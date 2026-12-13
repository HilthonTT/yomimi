#!/usr/bin/env python3
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "src-tauri" / "src"
OUT = SRC / "remote" / "dispatch.rs"

BLOCKED = {
    "anilist_login", "open_downloads_folder", "stop_external", "choose_program",
    "set_fullscreen", "is_fullscreen", "presence_watching", "presence_reading", "presence_clear",
    "post_download_command", "set_post_download_command", "save_screenshot",
}
BLOCKED_PREFIXES = ("remote_",)
HOST_ONLY_BODY = ("pick_file", "pick_folder", "super::pick_", "super::save_", "save_file", ".dialog()", "dialog::", "opener", "open_path", "reveal_item")


def split_params(s):
    out, depth, cur = [], 0, ""
    for ch in s:
        if ch in "<([":
            depth += 1
        elif ch in ">)]":
            depth -= 1
        if ch == "," and depth == 0:
            out.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur)
    return [p.strip() for p in out if p.strip()]


def camel(name):
    head, *rest = name.split("_")
    return head + "".join(w.title() for w in rest)


def commands():
    lib = (SRC / "lib.rs").read_text()
    handler = lib[lib.index("generate_handler!["):]
    handler = handler[: handler.index("]")]
    return re.findall(r"commands::(\w+)::(\w+)", handler)


def signature(module, name):
    text = (SRC / "commands" / f"{module}.rs").read_text()
    m = re.search(r"(#\[tauri::command[^\]]*\])\s*pub async fn " + name + r"\s*\(", text)
    if not m:
        sys.exit(f"no async command {module}::{name}")
    snake = "snake_case" in m.group(1)
    start = m.end()
    depth, i = 1, start
    while depth:
        depth += {"(": 1, ")": -1}.get(text[i], 0)
        i += 1
    params = split_params(text[start : i - 1])
    body_start = text.index("{", i)
    depth, j = 1, body_start + 1
    while depth:
        depth += {"{": 1, "}": -1}.get(text[j], 0)
        j += 1
    return snake, params, text[body_start:j]


def entry(module, name):
    snake, params, body = signature(module, name)
    host_only = name in BLOCKED or name.startswith(BLOCKED_PREFIXES) or any(k in body for k in HOST_ONLY_BODY)
    if host_only or any("WebviewWindow" in p or "Window" in p.split(":", 1)[1] for p in params):
        return f'        "{name}" => Err(HOST_ONLY.into()),'
    fields, args = [], []
    for p in params:
        pname, ptype = [x.strip() for x in p.split(":", 1)]
        pname = pname.removeprefix("mut ").strip()
        if ptype.startswith("State<"):
            args.append("app.state()")
        elif ptype == "AppHandle":
            args.append("app.clone()")
        else:
            key = pname if snake else camel(pname)
            rename = f'#[serde(rename = "{key}")] ' if key != pname else ""
            fields.append((pname, ptype, rename))
            args.append(pname)
    call = f"crate::commands::{module}::{name}({', '.join(args)}).await"
    if not fields:
        return f'        "{name}" => to_json({call}),'
    decl = ", ".join(f"{r}{n}: {t}" for n, t, r in fields)
    names = ", ".join(n for n, _, _ in fields)
    return (
        f'        "{name}" => {{\n'
        f"            #[derive(Deserialize)]\n"
        f"            struct A {{ {decl} }}\n"
        f"            let A {{ {names} }} = serde_json::from_value(args).map_err(|e| e.to_string())?;\n"
        f"            to_json({call})\n"
        f"        }}"
    )


def main():
    entries = [entry(m, n) for m, n in commands()]
    code = f"""use serde::Deserialize;
use serde_json::Value;
use tauri::{{AppHandle, Manager}};
#[allow(unused_imports)]
use yomimi_core::*;

const HOST_ONLY: &str = "This only works in the desktop app.";

fn to_json<T: serde::Serialize>(r: crate::error::Result<T>) -> Result<Value, String> {{
    match r {{
        Ok(v) => serde_json::to_value(v).map_err(|e| e.to_string()),
        Err(e) => Err(e.0),
    }}
}}

pub async fn dispatch(app: &AppHandle, name: &str, args: Value) -> Result<Value, String> {{
    match name {{
{chr(10).join(entries)}
        other => Err(format!("Unknown command: {{other}}")),
    }}
}}
"""
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(code)
    print(f"wrote {OUT.relative_to(ROOT)} ({len(entries)} commands)")


if __name__ == "__main__":
    main()
