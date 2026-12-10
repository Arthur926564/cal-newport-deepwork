#!/usr/bin/env bash
# Print the CHANGELOG.md section for one version as GitHub release notes.
# GitHub shows every line break in release notes, and CHANGELOG.md is wrapped at 100
# characters, so wrapped lines are joined back: one line per paragraph or list item.
# Headings, table rows and fenced code blocks are kept as they are.
#
#   scripts/release-notes.sh 0.1.0 [CHANGELOG.md]
set -euo pipefail

version=${1:?usage: $0 VERSION [CHANGELOG]}
file=${2:-CHANGELOG.md}

awk -v head="## $version" '
  function flush() { if (buf != "") print buf; buf = "" }
  !on { if ($0 == head || index($0, head " ") == 1) { on = 1; found = 1 } next }
  !fence && /^## / { exit }
  fence && !/^[[:space:]]*```/ { print; next }
  /^[[:space:]]*$/ { flush(); if (started) blank = 1; next }
  {
    if (blank) { print ""; blank = 0 }
    started = 1
  }
  /^[[:space:]]*```/ { flush(); print; fence = !fence; next }
  /^#/ || /^[[:space:]]*\|/ { flush(); print; next }
  /^[[:space:]]*([-*+]|[0-9]+\.)[[:space:]]/ || /^>/ { flush(); buf = $0; next }
  {
    line = $0
    sub(/^[[:space:]]+/, "", line)
    buf = (buf == "" ? line : buf " " line)
  }
  END {
    flush()
    if (!found) { print "no \"" head "\" section in " FILENAME > "/dev/stderr"; exit 1 }
  }
' "$file"
