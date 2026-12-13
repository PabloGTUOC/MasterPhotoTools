/**
 * QL-3a shape gate: enforces the rounded token scale, shadow discipline, and
 * no-raw-hex rule across every front end.
 *
 * Scans `frontend/{shared,web,desktop,rollchrome}/src/**\/*.{css,vue}` and fails on:
 * - any `border-radius` (or `border-*-radius`) value other than `var(--radius-*)`, `0`, or `50%`;
 * - any `box-shadow` value other than `none`, `var(--glow-*)`, `var(--glass-highlight)`,
 *   a focus-ring form (`0 0 0 Npx var(--...)`), an inset 0-blur row marker
 *   (`inset Npx 0 0 var(--...)|transparent`, asserted by check:ingest on ShotGrid),
 *   or `var(--lift)` inside a `.panel--floating` rule;
 * - any raw hex colour in a `.vue` `<style>` block (design system §9.1).
 */

import { readdirSync, readFileSync, existsSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = fileURLToPath(new URL('.', import.meta.url));
const FRONTEND_ROOT = resolve(SCRIPT_DIR, '../..');
const REPO_ROOT = resolve(FRONTEND_ROOT, '..');

const ROOTS = ['shared', 'web', 'desktop', 'rollchrome'].map((pkg) =>
  join(FRONTEND_ROOT, pkg, 'src'),
);

function walk(dir, out = []) {
  if (!existsSync(dir)) return out;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      walk(full, out);
    } else if (entry.isFile() && (entry.name.endsWith('.css') || entry.name.endsWith('.vue'))) {
      out.push(full);
    }
  }
  return out;
}

/** Replace CSS comments with spaces/newlines so line numbers stay exact. */
function stripCommentsPreserveLines(css) {
  return css.replace(/\/\*[\s\S]*?\*\//g, (match) => match.replace(/[^\n]/g, ' '));
}

/** Extract `<style>...</style>` blocks from a `.vue` SFC with their 1-based start line. */
function extractStyleBlocks(vueSource) {
  const blocks = [];
  const re = /<style\b[^>]*>([\s\S]*?)<\/style>/gi;
  let match;
  while ((match = re.exec(vueSource)) !== null) {
    const prefix = vueSource.slice(0, match.index);
    const openTagEnd = vueSource.indexOf('>', match.index) + 1;
    const openTag = vueSource.slice(match.index, openTagEnd);
    const startLine = (prefix + openTag).split('\n').length;
    blocks.push({ css: match[1], startLine });
  }
  return blocks;
}

/** Split comma-separated CSS values without splitting inside parentheses. */
function splitTopLevelCommas(str) {
  const parts = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < str.length; i++) {
    const ch = str[i];
    if (ch === '(') depth++;
    else if (ch === ')') depth = Math.max(0, depth - 1);
    else if (ch === ',' && depth === 0) {
      parts.push(str.slice(start, i).trim());
      start = i + 1;
    }
  }
  parts.push(str.slice(start).trim());
  return parts.filter(Boolean);
}

/**
 * Walk a CSS string and yield every declaration `{ prop, value, line, selectorStack }`.
 * Tracks brace-delimited selector headers so rules like `.panel--floating` are known.
 */
function parseDeclarations(css, startLine) {
  const cleaned = stripCommentsPreserveLines(css);
  const declarations = [];
  const selectorStack = [];

  let line = startLine;
  let buf = '';
  let bufStartLine = startLine;

  function flushDeclaration(raw, declLine) {
    const trimmed = raw.trim();
    if (!trimmed) return;
    const colon = trimmed.indexOf(':');
    if (colon <= 0) return;
    const prop = trimmed.slice(0, colon).trim().toLowerCase();
    const value = trimmed
      .slice(colon + 1)
      .replace(/!important\s*$/i, '')
      .replace(/\s+/g, ' ')
      .trim();
    if (!prop || !value) return;
    declarations.push({
      prop,
      value,
      line: declLine,
      selectorStack: [...selectorStack],
    });
  }

  for (let i = 0; i < cleaned.length; i++) {
    const ch = cleaned[i];
    if (ch === '\n') {
      line++;
      buf += ch;
      continue;
    }
    if (ch === '{') {
      selectorStack.push(buf.replace(/\s+/g, ' ').trim());
      buf = '';
      bufStartLine = line;
    } else if (ch === '}') {
      flushDeclaration(buf, bufStartLine);
      selectorStack.pop();
      buf = '';
      bufStartLine = line;
    } else if (ch === ';') {
      flushDeclaration(buf, bufStartLine);
      buf = '';
      bufStartLine = line;
    } else {
      if (buf.trim() === '' && ch.trim() !== '') {
        bufStartLine = line;
      }
      buf += ch;
    }
  }

  return declarations;
}

const VALID_RADIUS_TOKEN = /^(?:var\(--radius-[a-z0-9-]+\)|0|50%)$/;
const VALID_GLOW_TOKEN = /^var\(--glow-[a-z0-9-]+\)$/;
const VALID_GLASS_HIGHLIGHT = /^var\(--glass-highlight\)$/;
const VALID_LIFT = /^var\(--lift\)$/;
const VALID_FOCUS_RING = /^0(?:px)?\s+0(?:px)?\s+0(?:px)?\s+\d+(?:\.\d+)?px\s+var\(--[a-z0-9-]+\)$/;
const VALID_INSET_EDGE =
  /^inset\s+\d+(?:\.\d+)?px\s+0(?:px)?\s+0(?:px)?\s+(?:var\(--[a-z0-9-]+\)|transparent)$/;
const RAW_HEX = /#[0-9a-fA-F]{3,8}\b/;

function isFloatingPanelRule(selectorStack) {
  for (let i = selectorStack.length - 1; i >= 0; i--) {
    const header = selectorStack[i];
    if (!header || header.startsWith('@')) continue;
    const selectors = header.split(',').map((s) => s.trim()).filter(Boolean);
    return selectors.length > 0 && selectors.every((s) => /(^|[\s>+~])\.panel--floating(?=$|[\s.:[#>+~])/.test(s));
  }
  return false;
}

function validateRadius(value) {
  const tokens = value.split(/\s+/).filter((t) => t && t !== '/');
  if (tokens.length === 0) return false;
  return tokens.every((t) => VALID_RADIUS_TOKEN.test(t));
}

function validateBoxShadow(value, inFloatingPanel) {
  if (value === 'none') return { ok: true };
  const layers = splitTopLevelCommas(value);
  if (layers.length === 0) return { ok: false, reason: 'empty box-shadow' };

  for (const layer of layers) {
    if (
      VALID_GLOW_TOKEN.test(layer) ||
      VALID_GLASS_HIGHLIGHT.test(layer) ||
      VALID_FOCUS_RING.test(layer) ||
      VALID_INSET_EDGE.test(layer)
    ) {
      continue;
    }
    if (VALID_LIFT.test(layer)) {
      if (!inFloatingPanel) {
        return { ok: false, reason: '`var(--lift)` is only allowed inside `.panel--floating`' };
      }
      continue;
    }
    return { ok: false, reason: `disallowed box-shadow "${value}"` };
  }
  return { ok: true };
}

const files = ROOTS.flatMap((dir) => walk(dir)).sort();
const failures = [];
let radiusCount = 0;
let shadowCount = 0;
let hexChecks = 0;

for (const file of files) {
  const rel = relative(REPO_ROOT, file);
  const isVue = file.endsWith('.vue');
  const isTokensCss = rel.endsWith('shared/src/ui/styles/tokens.css');
  const source = readFileSync(file, 'utf8');

  const blocks = isVue
    ? extractStyleBlocks(source)
    : [{ css: source, startLine: 1 }];

  for (const block of blocks) {
    const decls = parseDeclarations(block.css, block.startLine);
    for (const d of decls) {
      if (d.prop === 'border-radius' || /^border-(?:top|bottom)-(?:left|right)-radius$/.test(d.prop)) {
        radiusCount++;
        if (!validateRadius(d.value)) {
          failures.push({
            file: rel,
            line: d.line,
            message: `${d.prop}: ${d.value} (must be var(--radius-*), 0, or 50%)`,
          });
        }
      } else if (d.prop === 'box-shadow') {
        shadowCount++;
        const check = validateBoxShadow(d.value, isFloatingPanelRule(d.selectorStack));
        if (!check.ok) {
          failures.push({
            file: rel,
            line: d.line,
            message: `box-shadow: ${d.value} (${check.reason})`,
          });
        }
      }

      if (isVue && !isTokensCss && !d.prop.startsWith('--')) {
        hexChecks++;
        const hexMatch = d.value.match(RAW_HEX);
        if (hexMatch) {
          failures.push({
            file: rel,
            line: d.line,
            message: `raw hex colour "${hexMatch[0]}" in ${d.prop}: ${d.value} (use a token from tokens.css)`,
          });
        }
      }
    }
  }
}

console.log(
  `check:shape scanned ${files.length} files (${radiusCount} border-radius, ${shadowCount} box-shadow, ${hexChecks} .vue style declarations).`,
);

if (failures.length > 0) {
  console.error(`\ncheck:shape FAILED with ${failures.length} violation(s):`);
  for (const f of failures) {
    console.error(`  ${f.file}:${f.line} — ${f.message}`);
  }
  process.exit(1);
}

console.log('check:shape PASSED: 0 violations.');
