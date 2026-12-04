#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
#
# PostToolUse hook for Edit|Write (#404): when the file just written breaks the size rule in
# size-limits.toml, add a one-line reminder to the session at once instead of at the end.
# The rule is the one tools/sizecheck checks in `build.sh check`, which stays the authority:
# a file over its limit must be in [baseline] with exactly its size as cap (it may shrink,
# never grow, and its cap follows it down). Uses only bash, grep, sed and awk (no jq).

input=$(cat)
root=${CLAUDE_PROJECT_DIR:-$(git rev-parse --show-toplevel 2>/dev/null)}
config="$root/size-limits.toml"
[ -f "$config" ] || exit 0

file=$(printf '%s' "$input" | command grep -o '"file_path" *: *"[^"]*"' | head -n 1 |
  sed -e 's/^"file_path" *: *"//' -e 's/"$//')
[ -n "$file" ] && [ -f "$file" ] || exit 0
rel=${file#"$root"/}
[ "$rel" != "$file" ] || exit 0 # outside the project

# The file's limit and its baseline cap from size-limits.toml (empty: the file doesn't count).
read -r limit cap < <(awk -v path="$rel" '
  function trim(s) { gsub(/^[ \t]+|[ \t]+$/, "", s); return s }
  function items(v, out,   n, i, a) {
    v = trim(v); sub(/^\[/, "", v); sub(/\]$/, "", v); gsub(/"/, "", v)
    n = split(v, a, ","); for (i = 1; i <= n; i++) out[i] = trim(a[i])
    return n
  }
  { sub(/#.*/, ""); line = trim($0) }
  line == "" { next }
  line ~ /^\[/ { section = line; next }
  {
    eq = index(line, "="); key = trim(substr(line, 1, eq - 1)); val = trim(substr(line, eq + 1))
    gsub(/"/, "", key)
    if (section == "[limits]") limits[key] = val
    else if (section == "[kinds]") kinds[key] = val
    else if (section == "[exempt]" && key == "paths") exempt = val
    else if (section == "[baseline]" && key == path) cap = val
  }
  END {
    n = items(exempt, ex)
    for (i = 1; i <= n; i++)
      if (path == ex[i] || (ex[i] ~ /\/$/ && index(path, ex[i]) == 1)) exit
    ext = path; if (ext !~ /\./) exit; sub(/.*\./, "", ext)
    kind = ""
    for (k in kinds) {                       # a path prefix beats an extension
      m = items(kinds[k], pat)
      for (i = 1; i <= m; i++) if (pat[i] ~ /\/$/ && index(path, pat[i]) == 1) kind = k
    }
    if (kind == "") for (k in kinds) {
      m = items(kinds[k], pat)
      for (i = 1; i <= m; i++) if (pat[i] !~ /\/$/ && pat[i] == ext) kind = k
    }
    if (kind != "") print limits[kind], (cap == "" ? 0 : cap)
  }' "$config")
[ -n "${limit:-}" ] || exit 0

size=$(sed 's/\r$//' "$file" | wc -c)
size=$((size + 0))
cap=${cap:-0}
tokens=$(((size + 3) / 4))
fix='cargo run -q -p sizecheck -- --update-baseline'
split="Split the file along a topic into smaller files; don't raise the limit or the cap."
msg=""
if [ "$size" -gt "$limit" ]; then
  if [ "$cap" -eq 0 ]; then
    msg="$rel is $size bytes (about $tokens tokens), over its limit of $limit bytes. $split"
  elif [ "$size" -gt "$cap" ]; then
    msg="$rel is $size bytes (about $tokens tokens), past its baseline cap of $cap bytes (limit $limit). $split"
  elif [ "$size" -lt "$cap" ]; then
    msg="$rel shrank to $size bytes, below its baseline cap of $cap bytes: lower the cap with '$fix'."
  fi
elif [ "$cap" -ne 0 ]; then
  msg="$rel is $size bytes, within its limit of $limit bytes: remove its baseline entry with '$fix'."
fi
[ -n "$msg" ] || exit 0

msg="File size limit (size-limits.toml, #404): $msg"
msg=${msg//\\/\\\\}
msg=${msg//\"/\\\"}
printf '{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"%s"}}\n' "$msg"
