import { parseTemplate } from '@angular/compiler';
import esquery from 'esquery';
import { keys, rules, services } from './vendor/rules.mjs';

const selectors = new Map();
const traversal = { visitorKeys: keys, fallback: () => [] };

// Only skip a visitor when the selector explicitly requires a different node type.
function compileSelector(selector) {
  if (selector === '*') {
    return () => true;
  }
  if (/^[A-Za-z]+$/.test(selector)) {
    return (node) => node.type === selector;
  }
  const parsed = esquery.parse(selector);
  const target = parsed.type === 'child' ? parsed.right : parsed;
  const first = target.type === 'compound' ? target.selectors[0] : target;
  const type = first.type === 'identifier' ? first.value.toLowerCase() : undefined;
  return (node, ancestors) => {
    if (type && node.type.toLowerCase() !== type) {
      return false;
    }
    return esquery.matches(node, parsed, ancestors, traversal);
  };
}

function matcherFor(selector) {
  if (!selectors.has(selector)) {
    selectors.set(selector, compileSelector(selector));
  }
  return selectors.get(selector);
}

function source(text) {
  const lines = [0];
  for (const match of text.matchAll(/\n/g)) lines.push(match.index + 1);
  function getLocFromIndex(index) {
    const line = lines.findLastIndex((offset) => offset <= index);
    return { line: line + 1, column: index - lines[line] };
  }
  return {
    text,
    getLocFromIndex,
    getText: () => text,
    getIndexFromLoc: (loc) => lines[loc.line - 1] + loc.column,
  };
}

function children(node) {
  return (keys[node.type] ?? []).flatMap((key) => node[key] ?? []);
}

// Selectors can inspect descendants before their visitors run.
function prepare(node, parent, sourceCode) {
  if (typeof node.type === 'number') node.__originalType = node.type;
  if (typeof node.type !== 'string') node.type = node.constructor.name;
  node.parent = parent;
  const span = node.sourceSpan;
  if (span) {
    node.loc =
      typeof span.start === 'number'
        ? {
            start: sourceCode.getLocFromIndex(span.start),
            end: sourceCode.getLocFromIndex(span.end),
          }
        : services.convertNodeSourceSpanToLoc(span);
  }
  for (const child of children(node)) prepare(child, node, sourceCode);
}

function directives(comments) {
  const entries = [];
  for (const comment of comments) {
    const match = /^template-(disable-next-line|disable|enable)\s+(.+)$/s.exec(
      comment.value.trim(),
    );
    if (!match) {
      continue;
    }
    for (const name of match[2].split(/\s+--\s+/)[0].split(',')) {
      entries.push({
        name: name.trim(),
        action: match[1],
        line: comment.sourceSpan.end.line + 1,
        used: false,
      });
    }
  }
  return entries;
}

function ignored(entries, rule, line) {
  const match = entries.findLast((entry) => {
    if (entry.name !== rule) {
      return false;
    }
    if (entry.action === 'disable-next-line') {
      return entry.line + 1 === line;
    }
    return entry.line <= line;
  });
  if (!match || match.action === 'enable') {
    return false;
  }
  match.used = true;
  return true;
}

function listeners(context, report) {
  const enter = [],
    exit = [],
    finish = [];
  for (const rule of rules) {
    const args = rule.meta.defaultOptions;
    const handlers = rule.create({ ...context, report: (issue) => report(rule, issue) }, args);
    for (const [selector, handler] of Object.entries(handlers)) {
      if (selector === 'onCodePathEnd') finish.push(handler);
      else if (selector.endsWith(':exit'))
        exit.push([matcherFor(selector.slice(0, -':exit'.length)), handler]);
      else enter.push([matcherFor(selector), handler]);
    }
  }
  return { enter, exit, finish };
}

function walk(node, ancestors, visitors) {
  for (const [accepts, run] of visitors.enter) {
    if (accepts(node, ancestors)) run(node);
  }
  const parents = [node, ...ancestors];
  for (const child of children(node)) walk(child, parents, visitors);
  for (const [accepts, run] of visitors.exit) {
    if (accepts(node, ancestors)) run(node);
  }
}

export function checkTemplate(text, filename) {
  const parsed = parseTemplate(text, filename, {
    preserveWhitespaces: true,
    preserveLineEndings: true,
    collectCommentNodes: true,
  });
  if (parsed.errors?.length) return parsed.errors.map((error) => error.toString());
  const entries = directives(parsed.commentNodes ?? []);
  const sourceCode = source(text);
  const messages = [];
  const root = { type: 'Program', templateNodes: parsed.nodes };
  prepare(root, null, sourceCode);
  const context = { services, filename, physicalFilename: filename, sourceCode };
  const visitors = listeners(context, (rule, issue) => {
    const loc = issue.loc ?? issue.node.loc;
    const { line, column } = loc.start ?? loc;
    if (ignored(entries, rule.name, line)) return;
    const message = rule.meta.messages[issue.messageId].replace(
      /{{\s*(\w+)\s*}}/g,
      (_, key) => issue.data[key],
    );
    messages.push(`${filename}:${line}:${column + 1} ${rule.name} ${message}`);
  });
  walk(root, [], visitors);
  for (const finish of visitors.finish) finish();
  for (const entry of entries) {
    if (!entry.used && entry.action !== 'enable') {
      messages.push(filename + ':' + entry.line + ':1 Unused template exception for ' + entry.name);
    }
  }
  return messages;
}
