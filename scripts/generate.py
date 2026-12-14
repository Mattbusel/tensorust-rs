#!/usr/bin/env python3
"""Generate the Rust types and operations for each Tensorust API from specs/*.openapi.json.

Usage: python scripts/generate.py   (rewrites src/<api>/types.rs and src/<api>/ops.rs, then runs rustfmt)

Rules:
- Component schemas with properties become structs. Every struct derives Default, has
  #[serde(default)] and keeps unknown fields in `extra`, so new server fields never break clients.
- Non-required or nullable fields are Option<T>. Enums and consts are plain String (or i64), so new
  values never break clients. anyOf/oneOf unions and free-form objects are serde_json::Value.
- One async method per operation. Path parameters are positional &str arguments; query and header
  parameters go in a `<Operation>Params` struct; JSON bodies are typed. Alternative CSV or binary
  bodies get `_csv` / `_bytes` methods; operations that can answer CSV, HTML, SVG, KML or bytes also
  get a `_raw` method returning RawResponse.
"""
import json
import os
import re
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APIS = ["feed", "prices", "uas", "pro", "router"]

RUST_KEYWORDS = {
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if",
    "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self",
    "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async",
    "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof",
    "unsized", "virtual", "yield", "try", "gen",
}
NON_RAW = {"self", "Self", "super", "crate"}
# Names that would shadow std prelude or crate items when glob-imported.
RESERVED_TYPES = {"Option", "Result", "Box", "Vec", "String", "Some", "None", "Ok", "Err", "Client",
                  "ClientBuilder", "Error", "Request", "Body", "Method", "RawResponse", "Product"}
RENAMES = {"Option": "CostOption"}
METHODS = ["get", "post", "put", "patch", "delete"]


def snake(name):
    s = re.sub(r"[^0-9A-Za-z]+", "_", name)
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", s)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s)
    s = s.strip("_").lower() or "field"
    s = re.sub(r"_+", "_", s)
    if s[0].isdigit():
        s = "n" + s
    return s


def field_ident(name):
    s = snake(name)
    if s in NON_RAW:
        return s + "_"
    if s in RUST_KEYWORDS:
        return "r#" + s
    return s


def pascal(name):
    parts = re.split(r"[^0-9A-Za-z]+", name)
    out = "".join(p[:1].upper() + p[1:] for p in parts if p)
    if not out:
        out = "Anon"
    if out[0].isdigit():
        out = "N" + out
    return out


def doc_text(text):
    """Escape spec prose for rustdoc."""
    if not text:
        return []
    text = text.replace("channel=openapi", "channel=sdk")
    text = text.replace("<", "&lt;").replace(">", "&gt;").replace("[", "\\[").replace("]", "\\]")
    text = re.sub(r"(https?://[^\s)`'\",]+[^\s)`'\",.;:])", r"<\1>", text)
    return [para.rstrip() for para in text.split("\n")]


def doc_lines(text, indent=""):
    return [f"{indent}///{(' ' + l) if l else ''}" for l in doc_text(text)]


class Gen:
    def __init__(self, api, spec):
        self.api = api
        self.spec = spec
        self.schemas = spec.get("components", {}).get("schemas", {})
        self.structs = {}  # name -> code lines
        self.order = []
        self.aliases = {}  # schema name -> (rust type, nullable)
        self.names_taken = set()
        self.component_rust = {}
        for name in self.schemas:
            rname = pascal(name)
            if rname in RESERVED_TYPES:
                rname = RENAMES.get(rname, rname + "Schema")
            self.component_rust[name] = rname
            self.names_taken.add(rname)

    def resolve_ref(self, ref):
        assert ref.startswith("#/components/schemas/"), ref
        return ref.split("/")[-1]

    def deref(self, schema):
        seen = 0
        while isinstance(schema, dict) and "$ref" in schema:
            schema = self.schemas[self.resolve_ref(schema["$ref"])]
            seen += 1
            if seen > 20:
                break
        return schema

    def unique(self, name):
        if name in RESERVED_TYPES:
            name = name + "Schema"
        base = name
        i = 2
        while name in self.names_taken:
            name = f"{base}{i}"
            i += 1
        self.names_taken.add(name)
        return name

    def is_struct_schema(self, s):
        if not isinstance(s, dict):
            return False
        t = s.get("type")
        types = t if isinstance(t, list) else [t]
        return ("object" in types or t is None) and bool(s.get("properties")) and not (
            s.get("anyOf") or s.get("oneOf"))

    def merge_all_of(self, s):
        merged = {"type": "object", "properties": {}, "required": []}
        for sub in s["allOf"]:
            d = self.deref(sub)
            merged["properties"].update(d.get("properties", {}))
            merged["required"] += d.get("required", [])
        merged["description"] = s.get("description")
        return merged

    # Returns (rust_type, nullable)
    def rust_type(self, s, ctx_name):
        if s is True or s is None or s == {} or s is False:
            return "serde_json::Value", False
        if "$ref" in s:
            return self.component_type(self.resolve_ref(s["$ref"]))
        if "allOf" in s:
            subs = s["allOf"]
            if len(subs) == 1:
                return self.rust_type(subs[0], ctx_name)
            if all(self.is_struct_schema(self.deref(x)) for x in subs):
                return self.inline_struct(self.merge_all_of(s), ctx_name), False
            return "serde_json::Value", False
        for key in ("anyOf", "oneOf"):
            if key in s:
                subs = s[key]
                non_null = [x for x in subs if not (isinstance(x, dict) and x.get("type") == "null")]
                if len(non_null) == 1 and len(non_null) < len(subs):
                    ty, _ = self.rust_type(non_null[0], ctx_name)
                    return ty, True
                return "serde_json::Value", len(non_null) < len(subs)
        t = s.get("type")
        nullable = False
        if isinstance(t, list):
            nn = [x for x in t if x != "null"]
            nullable = len(nn) < len(t)
            if len(nn) != 1:
                return "serde_json::Value", nullable
            t = nn[0]
        if "const" in s and t is None:
            c = s["const"]
            if isinstance(c, bool):
                return "bool", nullable
            if isinstance(c, int):
                return "i64", nullable
            if isinstance(c, float):
                return "f64", nullable
            if isinstance(c, str):
                return "String", nullable
            return "serde_json::Value", nullable
        if "enum" in s and t is None:
            vals = [v for v in s["enum"] if v is not None]
            if vals and all(isinstance(v, str) for v in vals):
                return "String", nullable or None in s["enum"]
            return "serde_json::Value", nullable
        if t == "string":
            return "String", nullable
        if t == "integer":
            return "i64", nullable
        if t == "number":
            return "f64", nullable
        if t == "boolean":
            return "bool", nullable
        if t == "null":
            return "serde_json::Value", True
        if t == "array":
            items = s.get("items")
            if items is None:
                return "Vec<serde_json::Value>", nullable
            ity, inull = self.rust_type(items, ctx_name + "Item")
            if inull and ity != "serde_json::Value":
                ity = f"Option<{ity}>"
            return f"Vec<{ity}>", nullable
        if t == "object" or (t is None and "properties" in s):
            if s.get("properties"):
                return self.inline_struct(s, ctx_name), nullable
            ap = s.get("additionalProperties")
            if isinstance(ap, dict) and ap:
                vty, vnull = self.rust_type(ap, ctx_name + "Value")
                if vnull and vty != "serde_json::Value":
                    vty = f"Option<{vty}>"
                return f"std::collections::BTreeMap<String, {vty}>", nullable
            return "serde_json::Value", nullable
        return "serde_json::Value", nullable

    def component_type(self, name):
        if name in self.aliases:
            return self.aliases[name]
        s = self.schemas[name]
        rname = self.component_rust[name]
        t = s.get("type")
        nullable = isinstance(t, list) and "null" in t
        if self.is_struct_schema(s) or (
                "allOf" in s and all(self.is_struct_schema(self.deref(x)) for x in s["allOf"])):
            self.aliases[name] = (rname, nullable)
            self.emit_struct(rname, self.merge_all_of(s) if "allOf" in s else s)
            return self.aliases[name]
        # non-struct: emit a type alias
        self.aliases[name] = ("serde_json::Value", False)  # recursion guard
        ty, nullable = self.rust_type(s, rname)
        self.aliases[name] = (rname, nullable)
        lines = doc_lines(s.get("description") or s.get("title") or f"`{rname}` value.")
        lines.append(f"pub type {rname} = {ty};")
        self.structs[rname] = lines
        self.order.append(rname)
        return self.aliases[name]

    def inline_struct(self, s, ctx_name):
        name = self.unique(pascal(ctx_name))
        self.emit_struct(name, s)
        return name

    def emit_struct(self, name, s):
        self.names_taken.add(name)
        self.structs[name] = None  # placeholder for recursion
        self.order.append(name)
        required = set(s.get("required", []))
        fields = []
        used = set()
        for pname, pschema in s.get("properties", {}).items():
            ident = field_ident(pname)
            while ident in used:
                ident = ident + "_"
            used.add(ident)
            ty, nullable = self.rust_type(pschema, name + pascal(pname))
            if ty == name:
                ty = f"Box<{ty}>"
            optional = nullable or pname not in required
            if optional and ty != "serde_json::Value":
                ty = f"Option<{ty}>"
            desc = pschema.get("description") if isinstance(pschema, dict) else None
            fields.append((pname, ident, ty, desc))
        extra = "extra"
        while extra in used:
            extra += "_"
        lines = doc_lines(s.get("description") or s.get("title") or f"`{name}` object.")
        lines.append("#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]")
        lines.append("#[serde(default)]")
        lines.append(f"pub struct {name} {{")
        for pname, ident, ty, desc in fields:
            lines += doc_lines(desc or f"`{pname}`", "    ")
            plain = ident[2:] if ident.startswith("r#") else ident
            if plain != pname:
                lines.append(f"    #[serde(rename = {json.dumps(pname)})]")
            if ty.startswith("Option<"):
                lines.append('    #[serde(skip_serializing_if = "Option::is_none")]')
            elif ty == "serde_json::Value":
                lines.append('    #[serde(skip_serializing_if = "serde_json::Value::is_null")]')
            lines.append(f"    pub {ident}: {ty},")
        lines.append("    /// Fields the server sent that this version of the crate does not know about.")
        lines.append("    #[serde(flatten)]")
        lines.append(f"    pub {extra}: serde_json::Map<String, serde_json::Value>,")
        lines.append("}")
        self.structs[name] = lines

    # ---------------- operations ----------------

    def param_rust(self, schema):
        ty, _ = self.rust_type(schema or {"type": "string"}, "Param")
        return ty

    def operations(self):
        ops = []
        for path, item in self.spec["paths"].items():
            common = item.get("parameters", [])
            for m in METHODS:
                if m not in item:
                    continue
                op = item[m]
                if not [c for c in op.get("responses", {}) if str(c).startswith("2")]:
                    continue  # redirect-only routes
                ops.append((path, m, op, common))
        return ops

    def gen_ops(self):
        out = []
        params_structs = []
        for path, method, op, common in self.operations():
            opid = op["operationId"]
            fname = snake(opid)
            pas = pascal(opid)
            params = common + op.get("parameters", [])
            path_params = [p for p in params if p["in"] == "path"]
            other = [p for p in params if p["in"] in ("query", "header")]
            pstruct = None
            if other:
                pstruct = self.unique(pas + "Params")
                lines = [f"/// Query and header parameters for [`Client::{fname}`]."]
                lines.append("#[derive(Debug, Clone, Default, PartialEq)]")
                lines.append(f"pub struct {pstruct} {{")
                req_fields = []
                for p in other:
                    ty = self.param_rust(p.get("schema"))
                    ident = field_ident(p["name"])
                    p["_ident"] = ident
                    desc = p.get("description") or (f"`{p['name']}` header." if p["in"] == "header" else f"`{p['name']}` query parameter.")
                    lines += doc_lines(desc, "    ")
                    if p.get("required"):
                        lines.append(f"    pub {ident}: {ty},")
                        req_fields.append((ident, ty))
                    else:
                        lines.append(f"    pub {ident}: Option<{ty}>,")
                lines.append("}")
                if req_fields:
                    def arg(i):
                        return i[2:] + "_" if i.startswith("r#") else i

                    def init(i, t):
                        if t == "String":
                            return f"{i}: {arg(i)}.into()"
                        return i if arg(i) == i else f"{i}: {arg(i)}"
                    args = ", ".join(
                        f"{arg(i)}: {'impl Into<String>' if t == 'String' else t}" for i, t in req_fields)
                    lines.append(f"impl {pstruct} {{")
                    lines.append("    /// Parameters with the required values set and every optional one unset.")
                    lines.append(f"    pub fn new({args}) -> Self {{")
                    inits = ", ".join(init(i, t) for i, t in req_fields)
                    rest = ", ..Default::default()" if len(req_fields) < len(other) else ""
                    lines.append(f"        Self {{ {inits}{rest} }}")
                    lines.append("    }")
                    lines.append("}")
                params_structs.append(lines)
            # request body variants: (method suffix, argument, body expression)
            rb = op.get("requestBody")
            body_variants = []
            if rb:
                content = rb.get("content", {})
                if "application/json" in content:
                    sch = content["application/json"].get("schema") or {}
                    d = self.deref(sch)
                    if d.get("type") == "object" and not d.get("properties"):
                        bty = "serde_json::Value"
                    else:
                        bty, _ = self.rust_type(sch, pas + "Request")
                    body_variants.append(("", f"body: &{bty}", "Body::json(body)?"))
                for ct in content:
                    if ct == "application/json":
                        continue
                    if ct == "text/csv":
                        sfx = "csv" if body_variants else ""
                        body_variants.append((sfx, "csv: impl Into<String>",
                                              'Body::Raw(csv.into().into_bytes(), "text/csv")'))
                    else:
                        sfx = ("bytes" if ct == "application/octet-stream" else snake(ct.split("/")[-1])) \
                            if body_variants else ""
                        body_variants.append((sfx, "body: impl Into<Vec<u8>>",
                                              f"Body::Raw(body.into(), {json.dumps(ct)})"))
            if not body_variants:
                body_variants.append(("", None, "Body::None"))
            # response
            resp_json = None
            other_types = []
            for code, r in op["responses"].items():
                if not str(code).startswith("2"):
                    continue
                for ct, c in (r.get("content") or {}).items():
                    if ct == "application/json":
                        if resp_json is None:
                            resp_json, _ = self.rust_type(c.get("schema") or {}, pas + "Response")
                    elif ct not in other_types:
                        other_types.append(ct)
            textual = all(t.startswith("text/") or t.endswith("+xml") or t.endswith("/xml")
                          or t == "application/x-ndjson" for t in other_types)
            doc = []
            if op.get("summary"):
                doc += doc_lines(op["summary"], "    ")
            if op.get("description"):
                doc.append("    ///")
                doc += doc_lines(op["description"], "    ")
            doc.append("    ///")
            doc.append(f"    /// `{method.upper()} {path}`")
            sec = op.get("security", self.spec.get("security"))
            if sec is not None and (sec == [] or all(x == {} for x in sec)):
                doc.append("    ///")
                doc.append("    /// Public: works without an API key.")
            fmt = path
            pargs = []
            for p in path_params:
                ident = field_ident(p["name"])
                fmt = fmt.replace("{" + p["name"] + "}", "{}")
                pargs.append(ident)
            if pargs:
                path_expr = f"format!({json.dumps(fmt)}, " + ", ".join(f"encode_path({a})" for a in pargs) + ")"
            else:
                path_expr = f"{json.dumps(path)}.to_string()"
            pushes = []
            for p in other:
                ident = p["_ident"]
                target = "query" if p["in"] == "query" else "headers"
                if p.get("required"):
                    pushes.append(f"        req.{target}.push(({json.dumps(p['name'])}, params.{ident}.to_string()));")
                else:
                    pushes.append(f"        if let Some(v) = &params.{ident} {{")
                    pushes.append(f"            req.{target}.push(({json.dumps(p['name'])}, v.to_string()));")
                    pushes.append("        }")

            variants = []
            for sfx, bdecl, bexpr in body_variants:
                raw_sfx = (sfx + "_raw") if sfx else "raw"
                if resp_json is not None:
                    variants.append((sfx, bdecl, bexpr, "json", resp_json))
                    if other_types:
                        variants.append((raw_sfx, bdecl, bexpr, "raw", "RawResponse"))
                elif other_types:
                    variants.append((sfx, bdecl, bexpr, "text" if textual else "bytes",
                                     "String" if textual else "bytes::Bytes"))
                    variants.append((raw_sfx, bdecl, bexpr, "raw", "RawResponse"))
                else:
                    variants.append((sfx, bdecl, bexpr, "json", "serde_json::Value"))
            for sfx, bdecl, bexpr, kind, rty in variants:
                name = fname + ("_" + sfx if sfx else "")
                args = ["&self"] + [f"{a}: &str" for a in pargs]
                if pstruct:
                    args.append(f"params: &{pstruct}")
                if bdecl:
                    args.append(bdecl)
                out += doc
                if kind == "raw":
                    out.append("    ///")
                    types = ", ".join(f"`{t}`" for t in other_types)
                    out.append(f"    /// Returns the undecoded response ({types} or JSON) with its content type.")
                out.append(f"    pub async fn {name}({', '.join(args)}) -> Result<{rty}> {{")
                mut = "mut " if pushes else ""
                out.append(f"        let {mut}req = Request::new(Method::{method.upper()}, {path_expr}, {bexpr});")
                out += pushes
                out.append(f"        self.core.{kind}(req).await")
                out.append("    }")
                out.append("")
        return out, params_structs

    def render(self):
        ops_body, params_structs = self.gen_ops()
        for name in self.schemas:  # emit unused component schemas too
            self.component_type(name)
        header = [
            f"// @generated by scripts/generate.py from specs/{self.api}.openapi.json. Do not edit by hand.",
            "#![allow(unused_imports, clippy::doc_lazy_continuation, clippy::doc_overindented_list_items)]",
            "",
        ]
        types = header + ["use serde::{Deserialize, Serialize};", ""]
        for name in self.order:
            types += self.structs[name]
            types.append("")
        ops = header + [
            "use super::types::*;",
            "use super::Client;",
            "use crate::http::{encode_path, Body, Method, Request};",
            "use crate::{RawResponse, Result};",
            "",
        ]
        for ps in params_structs:
            ops += ps
            ops.append("")
        ops.append("impl Client {")
        ops += ops_body
        while ops[-1] == "":
            ops.pop()
        ops.append("}")
        ops.append("")
        return "\n".join(types).rstrip() + "\n", "\n".join(ops)


def main():
    for api in APIS:
        with open(os.path.join(ROOT, "specs", f"{api}.openapi.json"), encoding="utf-8") as f:
            spec = json.load(f)
        g = Gen(api, spec)
        types, ops = g.render()
        d = os.path.join(ROOT, "src", api)
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, "types.rs"), "w", encoding="utf-8", newline="\n") as f:
            f.write(types)
        with open(os.path.join(d, "ops.rs"), "w", encoding="utf-8", newline="\n") as f:
            f.write(ops)
        structs = sum(1 for n in g.order if g.structs[n] and any("pub struct" in l for l in g.structs[n]))
        if shutil.which("rustfmt"):
            subprocess.run(["rustfmt", "--edition", "2021", os.path.join(d, "types.rs"), os.path.join(d, "ops.rs")],
                           check=True)
        else:
            print("warning: rustfmt not found; output is unformatted", file=sys.stderr)
        print(f"{api}: {len(g.operations())} operations, {ops.count('pub async fn ')} methods, {structs} structs")
    return 0


if __name__ == "__main__":
    sys.exit(main())
