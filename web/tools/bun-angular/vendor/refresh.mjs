// Run with --refresh only when updating the pinned upstream sources.
// Normal checks never fetch packages or evaluate the rule file.
import { posix } from 'node:path';

const local = name => new URL(name, import.meta.url);
const manifest = await Bun.file(local('sources.json')).json();
const hash = (algorithm, data, encoding) => new Bun.CryptoHasher(algorithm).update(data).digest(encoding);

async function sources(name) {
  const url = `https://registry.npmjs.org/@angular-eslint/${name}/-/${name}-${manifest.version}.tgz`;
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Cannot fetch ${url} (${response.status})`);
  const bytes = await response.arrayBuffer();
  if ('sha512-' + hash('sha512', bytes, 'base64') !== manifest[name]) {
    throw new Error('Upstream integrity mismatch for ' + name);
  }
  const files = await new Bun.Archive(bytes).files();
  const result = new Map();
  for (const [path, file] of files) {
    if (path.endsWith('.js') || path.endsWith('/LICENSE')) {
      result.set(path.replace(/^package\//, ''), await file.text());
    }
  }
  return result;
}

function bundle(plugin, parser) {
  const keys = parser.get('dist/index.js').split('const KEYS = ')[1].split(';\n')[0];
  const parts = [
    `// Adapted from angular-eslint ${manifest.version}, MIT. See LICENSE.\n`,
    'export const keys = ' + keys + ';',
    'import * as compiler from "@angular/compiler";',
  ];
  const modules = new Map();
  function emit(path, files = plugin) {
    if (modules.has(path)) return modules.get(path);
    const id = 'module' + modules.size;
    modules.set(path, id);
    function resolve(match, target) {
      if (target.startsWith('.')) {
        const base = posix.join(posix.dirname(path), target);
        return emit(files.has(base + '.js') ? base + '.js' : base + '/index.js', files);
      }
      if (target === '@angular-eslint/bundled-angular-compiler') return 'compiler';
      if (target === '@typescript-eslint/types') return '{ AST_NODE_TYPES: { Program: "Program" } }';
      if (['aria-query', 'axobject-query'].includes(target)) return match;
      throw new Error('Unexpected dependency ' + target);
    }
    const source = files.get(path)
      .replace(/^exports\.RULE_DOCS_EXTENSION = \{.*?^\};/gms, '')
      .replace(/^(?:"use strict";|Object.defineProperty\(exports.*|exports\..*= void 0;|const (?:create_eslint_rule_1|utils_1) = require.*|.*ensureTemplateParser.*|.*eslint-disable.*|\/\/# sourceMappingURL.*)$/gm, '')
      .replaceAll('(0, create_eslint_rule_1.createESLintRule)({', '({')
      .replaceAll('(0, utils_1.getTemplateParserServices)(context)', 'context.services')
      .replace(/    meta: \{.*?        messages: \{/gs, '    meta: {\n        messages: {')
      .replace(/require\("([^"]+)"\)/g, resolve)
      .trim();
    parts.push(`\n// ${posix.basename(path, '.js')}\nconst ${id} = (() => {\nconst exports = {};\n${source}\nreturn exports;\n})();`);
    return id;
  }
  const location = emit('dist/convert-source-span-to-loc.js', parser);
  parts.push('export const services = ' + location + ';');
  const rules = manifest.rules.map(name => emit('dist/rules/' + name + '.js') + '.default');
  parts.push('export const rules = [' + rules.join(', ') + '];');
  return parts.join('\n').replace(/ +$/gm, '') + '\n';
}

if (Bun.argv[2] === '--refresh') {
  const plugin = await sources('eslint-plugin-template');
  const parser = await sources('template-parser');
  const output = bundle(plugin, parser);
  await Bun.write(local('rules.mjs'), output);
  await Bun.write(local('LICENSE'), plugin.get('LICENSE'));
  await Bun.write(local('SHA256SUMS'), hash('sha256', output, 'hex') + '  rules.mjs\n');
} else {
  const actual = hash('sha256', await Bun.file(local('rules.mjs')).arrayBuffer(), 'hex');
  if (actual + '  rules.mjs\n' !== await Bun.file(local('SHA256SUMS')).text()) {
    throw new Error('Angular template rules changed. Review sources.json and regenerate with --refresh.');
  }
}
