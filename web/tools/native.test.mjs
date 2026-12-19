import { expect, test } from 'bun:test';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import fixtures from './native-fixtures.json' with { type: 'json' };

test('keeps the TypeScript gates and the separate size limit for specs', () => {
  const directory = mkdtempSync('lint-fixtures-');
  const examples = {
    'unused-underscore': 'const _unused = 1;',
    'unused-sibling': 'const { extra, ...rest } = inputs; log(rest);',
    ...fixtures,
    'max-lines': '// line\n'.repeat(301),
    'max-lines-per-function': 'function f(){\n' + 'fn();\n'.repeat(60) + '}',
  };
  try {
    for (const [name, text] of Object.entries(examples)) {
      writeFileSync(join(directory, name + '.ts'), text);
    }
    writeFileSync(join(directory, 'accepted.spec.ts'), '// line\n'.repeat(600));
    writeFileSync(join(directory, 'rejected.spec.ts'), '// line\n'.repeat(601));
    const result = Bun.spawnSync([
      process.execPath,
      'lint',
      '--no-script',
      '--type-aware',
      '--config=bun-lint.json',
      '--format=json',
      directory,
    ]);
    expect(result.exitCode).toBe(1);
    const { diagnostics } = JSON.parse(result.stdout.toString());
    const failures = diagnostics.filter((issue) => issue.severity === 'error');
    function rejects(name, rule) {
      return failures.some(
        (issue) =>
          issue.filename.endsWith('/' + name + '.ts') && issue.code.endsWith('(' + rule + ')'),
      );
    }
    for (const rule of Object.keys(examples)) {
      const expected = rule.startsWith('unused-') ? 'no-unused-vars' : rule;
      expect(rejects(rule, expected), rule).toBe(true);
    }
    expect(rejects('accepted.spec', 'max-lines')).toBe(false);
    expect(rejects('rejected.spec', 'max-lines')).toBe(true);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});
