#!/usr/bin/env node
"use strict";

const fs = require("fs");
const path = require("path");
const { walk, loadConfig, ignoredPath, stackForFile, blankComments, blankTemplateComments, commentStack } = require("./detect.js");

const KINDS = [
  ["link", "links"],
  ["field", "fields"],
  ["handler", "handlers"],
  ["testid", "test ids"],
  ["id", "ids"],
  ["route", "routes"],
  ["file", "files"],
];

const usage = `Usage:
  node record.js [paths...]           record the wiring before a treatment
  node record.js --check [paths...]   check that nothing recorded went missing
Options:
  --file <path>   where the record lives (default .unslop-anything/wiring.json)
  --json          print the result as JSON`;

function callee(expression) {
  const body = expression
    .trim()
    .replace(/^async\s+/, "")
    .replace(/^(?:\([^()]*\)|[A-Za-z_$][\w$]*)\s*=>\s*\{?\s*/, "")
    .replace(/^function\s*\w*\s*\([^()]*\)\s*\{\s*/, "")
    .replace(/^\{\s*/, "")
    .replace(/^(?:await|return|void)\s+/, "");
  // #1412: a Kotlin method reference keeps its method, vm::save and ::logOut
  const ref = /^((?:[A-Za-z_$][\w$.]*)?::[A-Za-z_$][\w$]*)/.exec(body);
  if(ref) {
    return ref[1];
  }

  const m = /^[!]?\s*([A-Za-z_$][\w$]*(?:\??\.[A-Za-z_$][\w$]*)*)/.exec(body);
  return m ? m[1].replace(/\?\./g, ".") : null;
}

function valueAfter(code, at) {
  const rest = code.slice(at);
  const quoted = /^\s*(["'`])([\s\S]*?)\1/.exec(rest);
  if (quoted) return quoted[2];
  if (/^\s*\{/.test(rest)) {
    const open = at + rest.indexOf("{");
    let depth = 0;
    for (let i = open; i < code.length && i < open + 4000; i++) {
      if (code[i] === "{") depth++;
      else if (code[i] === "}" && --depth === 0) return code.slice(open + 1, i);
    }
    return null;
  }
  const bare = /^\s*((?:[A-Za-z_$][\w$.]*)?::[A-Za-z_$][\w$]*|[A-Za-z_$][\w$.]*)/.exec(rest);
  return bare ? bare[1] : null;
}

// valueAfter stops at a Dart closure's parameter list, so read past it here (issue #1355)
function closureBody(code, at) {
  const head = /^\([^()]*\)\s*(?:async\s*)?(?:=>|\{)\s*/.exec(code.slice(at, at + 200));
  if (!head) {
    return null;
  }

  return code.slice(at + head[0].length, at + 200);
}

function routeTagProps(code, from) {
  let top = "";
  let depth = 0;
  let q = "";
  let keepQ = false;
  let keepBrace = false;

  for(let i = from; i < code.length; i++) {
    const ch = code[i];
    if(q) {
      if(keepQ) top += ch;
      if(ch === "\\") {
        if(keepQ && i + 1 < code.length) top += code[i + 1];
        i++;
        continue;
      }

      if(ch === q) {
        q = "";
        keepQ = false;
      }

      continue;
    }

    if(ch === '"' || ch === "'" || ch === "`") {
      keepQ = (depth === 0 && /\bpath\s*=\s*$/.test(top)) || keepBrace;
      if(keepQ) top += ch;
      q = ch;
      continue;
    }

    if(ch === "{") {
      if(depth === 0) {
        keepBrace = /\bpath\s*=\s*$/.test(top);
      }

      if(keepBrace) top += ch;
      depth++;
      continue;
    }

    if(ch === "}") {
      if(depth > 0) {
        depth--;
        if(keepBrace) {
          top += ch;
          if(depth === 0) keepBrace = false;
        }
      }

      continue;
    }

    if(depth === 0) {
      if(ch === ">") {
        return { top, end: i };
      }

      top += ch;
    } else if(keepBrace) {
      top += ch;
    }
  }

  return null;
}

function extract(text, file) {
  const stack = stackForFile(file);
  if (!stack) return [];
  const code = blankComments(blankTemplateComments(text, file), commentStack(file, stack), file);
  const items = [];
  const starts = [0];
  for (let i = 0; i < code.length; i++) if (code[i] === "\n") starts.push(i + 1);
  const lineOf = (index) => {
    let lo = 0;
    let hi = starts.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (starts[mid] <= index) lo = mid;
      else hi = mid - 1;
    }
    return lo + 1;
  };
  const add = (kind, value, index) => {
    const v = String(value || "").trim();
    if (v && v.length <= 200 && !/\$\{|\{\{/.test(v)) items.push({ kind, value: v, line: lineOf(index) });
  };
  const each = (re, fn) => {
    const g = new RegExp(re.source, re.flags.includes("g") ? re.flags : `${re.flags}g`);
    for (let m; (m = g.exec(code)); ) {
      fn(m);
      if (m[0] === "") g.lastIndex++;
    }
  };

  each(/(?<![\w:-])(?:href|to|routerLink|:href|:to|\[routerLink\])\s*=\s*\{?\s*["'`]([^"'`\s{}]+)["'`]/, (m) => add("link", m[1], m.index));
  each(/(?:\b(?:navigate|navigateByUrl|navigateTo)|(?<![\w$])(?:\$?\w*[Rr]outer|navigation|history)\s*\??\.\s*(?:push|replace))\s*\(\s*\[?\s*["'`]([^"'`\s]+)["'`]/, (m) => add("link", m[1], m.index));

  // SvelteKit's goto, only where it comes from $app/navigation
  if(/["']\$app\/navigation["']/.test(code)) {
    each(/(?<![\w$.])goto\s*\(\s*["'`]([^"'`\s]+)["'`]/, (m) => add("link", m[1], m.index));
  }

  // Flutter's Navigator and go_router (issue #1354)
  if (stack === "dart") {
    each(/(?:\bNavigator\s*\.\s*(?:of\s*\([^()]*\)\s*\.\s*)?(?:pushNamed|pushReplacementNamed|pushNamedAndRemoveUntil|popAndPushNamed|restorablePushNamed)\s*\(\s*(?:\w+\s*,\s*)?|(?<![\w$.])(?:context|GoRouter\s*\.\s*of\s*\(\s*\w+\s*\))\s*\.\s*(?:go|push|pushReplacement|replace)\s*\(\s*)["']([^"'\s]+)["']/, (m) => add("link", m[1], m.index));
  }

  // react-hook-form's Controller, shadcn's FormField, Formik's Field and Ant Design's Form.Item name the field too
  each(/<(?:(?:input|select|textarea|Input|Select|Textarea|TextField|TextInput|Checkbox|Radio|Switch)\b|(?:FormField|Controller|Field|FastField|Form\.Item|a-form-item)\b(?![.-]))[^<>]*?\bname\s*=\s*\{?\s*["'`]([^"'`]+)["'`]/, (m) => add("field", m[1], m.index));
  each(/(?<![\w-])(?:formControlName|v-model(?:\.[\w]+)?|\[\(ngModel\)\]|bind:value|bind:checked)\s*=\s*\{?\s*["'`]?([\w$.[\]]+)/, (m) => add("field", m[1], m.index));
  each(/\bregister\(\s*["'`]([^"'`]+)["'`]/, (m) => add("field", m[1], m.index));

  const handlerAttr = stack === "web" ? /(?<![\w.:-])(on[A-Z]\w*|on[a-z]{4,}|@[a-z][\w.:-]*|v-on:[a-z][\w.-]*|on:[a-z][\w|]*|\([a-z][\w.]*\))\s*=\s*/ : /(?<![\w.:-])(on[A-Z]\w*|@[a-z][\w.:-]*|v-on:[a-z][\w.-]*|on:[a-z][\w|]*|\([a-z][\w.]*\))\s*=\s*/;
  if (stack === "js" || stack === "web") each(handlerAttr, (m) => {
    const value = valueAfter(code, m.index + m[0].length);
    const name = value == null ? null : callee(value);
    if (name) add("handler", `${m[1]} ${name}`, m.index);
  });
  if (stack === "swift" || stack === "kotlin" || stack === "dart") {
    // #1433: Compose fields, switches and dialogs take onValueChange, onCheckedChange and onDismissRequest
    each(/\b(onTapGesture|onLongPressGesture|onPressed|onTap|onLongPress|onChanged|onSubmitted|onClick|onValueChange|onCheckedChange|onDismissRequest|action)\b\s*[:=]?\s*(?=[{A-Za-z_(]|::)/, (m) => {
      const at = m.index + m[0].length;
      const value = closureBody(code, at) ?? valueAfter(code, at);
      const name = value == null ? null : callee(value.replace(/^\(\)\s*(?:=>|\{)?\s*/, ""));
      if (name && !/^(?:true|false|null|nil)$/.test(name)) add("handler", `${m[1]} ${name}`, m.index);
    });
  }

  // #1411: SwiftUI's Button("Save") { ... } and Button { ... } label: pass the action as a trailing closure
  if(stack === "swift") {
    each(/\bButton\s*(\((?:[^()]|\([^()]*\))*\))?\s*(?=\{)/, (m) => {
      if(m[1] && /\baction\s*:/.test(m[1])) {
        return;
      }

      const value = valueAfter(code, m.index + m[0].length);
      const name = value == null ? null : callee(value);
      if(name) {
        add("handler", `action ${name}`, m.index);
      }
    });
  }

  each(/(?<![\w-])(?:data-testid|data-test-id|data-test|data-cy|testID|testId)\s*=\s*\{?\s*["'`]([^"'`]+)["'`]/, (m) => add("testid", m[1], m.index));
  each(/\b(?:accessibilityIdentifier|testTag)\s*(?:\(\s*"([^"]+)"|=\s*"([^"]+)")/, (m) => add("testid", m[1] ?? m[2], m.index));
  each(/\b(?:Key|ValueKey)\(\s*["']([^"']+)["']\s*\)/, (m) => add("testid", m[1], m.index));

  // where a form posts is wiring too: <form action="/login">, <button formAction="/save">
  if(stack === "js" || stack === "web") {
    each(/(?<![\w:.-])(?:action|formAction|formaction)\s*=\s*\{?\s*["'`]([^"'`\s{}#][^"'`\s{}]*)["'`]/, (m) => add("link", m[1], m.index));
  }

  if (stack === "web" || stack === "js") each(/(?<![\w:.-])id\s*=\s*\{?\s*["'`]([^"'`\s{}$]+)["'`]/, (m) => add("id", m[1], m.index));

  let routeUnclosed = false;
  let routeEnd = -1;
  each(/<Route\b(?=[\s/>])/, (m) => {
    if(routeUnclosed || m.index < routeEnd) return;
    const tag = routeTagProps(code, m.index + m[0].length);
    if(!tag) {
      routeUnclosed = true;
      return;
    }

    routeEnd = tag.end;
    const p = /(?:^|\s)path\s*=\s*\{?\s*["'`]([^"'`]*)["'`]/.exec(tag.top);
    if(p) add("route", p[1], m.index);
  });
  each(/\bpath\s*:\s*["'`]([^"'`]*)["'`]/, (m) => add("route", m[1], m.index));
  each(/\bcomposable\(\s*(?:route\s*=\s*)?["']([^"']+)["']/, (m) => add("route", m[1], m.index));

  return items;
}

function collect(targets) {
  const cwd = process.cwd();
  const items = [];
  const files = new Set();
  for (const target of targets) {
    const root = path.resolve(target);
    let stat;
    try {
      stat = fs.statSync(root);
    } catch {
      throw new Error(`Cannot read ${target}`);
    }
    const config = loadConfig(stat.isDirectory() ? root : path.dirname(root));
    for (const file of walk(root, {})) {
      if (ignoredPath(file, config, file)) continue;
      const rel = path.relative(cwd, file).split(path.sep).join("/") || file;
      if (files.has(rel)) continue;
      let text;
      try {
        text = fs.readFileSync(file, "utf8");
      } catch {
        continue;
      }
      files.add(rel);
      items.push({ kind: "file", value: rel, file: rel, line: 1 });
      for (const item of extract(text, file)) items.push({ ...item, file: rel });
    }
  }
  return items;
}

function tally(items) {
  const counts = new Map();
  for (const item of items) {
    const key = `${item.kind}\t${item.value}`;
    if (!counts.has(key)) counts.set(key, { kind: item.kind, value: item.value, at: [] });
    counts.get(key).at.push(`${item.file}:${item.line}`);
  }
  return counts;
}

function summary(items) {
  return KINDS.map(([kind, plural]) => `${items.filter((i) => i.kind === kind).length} ${plural}`).join(", ");
}

function main(argv) {
  const args = [...argv];
  if (args.includes("--help") || args.includes("-h")) {
    console.log(usage);
    return 0;
  }
  const check = args.includes("--check");
  const json = args.includes("--json");
  let recordFile = path.join(".unslop-anything", "wiring.json");
  const fileAt = args.indexOf("--file");
  if (fileAt !== -1) {
    if (!args[fileAt + 1] || args[fileAt + 1].startsWith("--")) {
      console.error(`Missing value for --file. Pass the path of the wiring record.\n\n${usage}`);
      return 1;
    }
    recordFile = args[fileAt + 1];
    args.splice(fileAt, 2);
  }
  const unknown = args.find((a) => a.startsWith("-") && !["--check", "--json"].includes(a));
  if (unknown) {
    console.error(`Unknown option ${unknown}\n\n${usage}`);
    return 1;
  }
  const targets = args.filter((a) => !a.startsWith("-"));

  if (!check) {
    let items;
    try {
      items = collect(targets.length ? targets : ["."]);
    } catch (e) {
      console.error(e.message);
      return 1;
    }
    if (!items.some((i) => i.kind === "file")) {
      console.error(`No supported source files under ${(targets.length ? targets : ["."]).join(", ")}. Nothing was recorded.`);
      return 1;
    }
    const record = { version: 1, targets: targets.length ? targets : ["."], items };
    fs.mkdirSync(path.dirname(path.resolve(recordFile)), { recursive: true });
    fs.writeFileSync(recordFile, `${JSON.stringify(record, null, 2)}\n`);
    if (json) console.log(JSON.stringify({ recorded: items.length, file: recordFile }));
    else console.log(`Wiring recorded: ${summary(items)}.\nSaved to ${recordFile}. After the treatment, run it again with --check.`);
    return 0;
  }

  let record;
  try {
    record = JSON.parse(fs.readFileSync(recordFile, "utf8"));
  } catch (error) {
    if (error.code === "ENOENT") {
      console.error(`No wiring record at ${recordFile}. Run it without --check before the first edit.`);
    } else if (error instanceof SyntaxError) {
      console.error(`${recordFile} is not valid JSON. Fix it or restore it before checking the wiring.`);
    } else {
      console.error(`Could not read the wiring record at ${recordFile}. ${error.message}`);
    }
    return 1;
  }
  const validTargets = record?.targets === undefined || (Array.isArray(record.targets) && record.targets.every((t) => typeof t === "string"));
  if (!record || typeof record !== "object" || Array.isArray(record) || record.version !== 1 || !Array.isArray(record.items) || !validTargets) {
    console.error(`${recordFile} is not a wiring record, so nothing was checked. Restore it from git or record again before the first edit.`);
    return 1;
  }
  let items;
  try {
    items = collect(targets.length ? targets : record.targets || ["."]);
  } catch (e) {
    console.error(e.message);
    return 1;
  }
  const before = tally(record.items || []);
  const after = tally(items);
  const missing = [];
  for (const [key, entry] of before) {
    const now = after.get(key)?.at.length || 0;
    if (now < entry.at.length) missing.push({ kind: entry.kind, value: entry.value, before: entry.at.length, after: now, was: entry.at });
  }
  if (json) {
    console.log(JSON.stringify({ missing }, null, 2));
    return missing.length ? 2 : 0;
  }
  const kept = KINDS.map(([kind, plural]) => {
    const total = (record.items || []).filter((i) => i.kind === kind).length;
    const lost = missing.filter((m) => m.kind === kind).reduce((n, m) => n + m.before - m.after, 0);
    return `${total - lost}/${total} ${plural}`;
  }).join(", ");
  console.log(`Wiring kept: ${kept}.`);
  if (!missing.length) return 0;
  console.log("\nMissing:");
  for (const m of missing) {
    const count = m.before > 1 ? ` (${m.before - m.after} of ${m.before})` : "";
    console.log(`  ${m.kind.padEnd(8)} ${m.value}${count}   was at ${m.was.slice(0, 3).join(", ")}${m.was.length > 3 ? ", ..." : ""}`);
  }
  console.log("\nRestore each one, or list it in the report under Ask first with the reason it went.");
  return 2;
}

module.exports = { extract, main };

if (require.main === module) process.exitCode = main(process.argv.slice(2));
