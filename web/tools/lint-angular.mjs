import ts from 'typescript';
import { checkSource, recommended } from './angular-ts/check.mjs';
import { checkTemplate } from './bun-angular/templates.mjs';

const rules = {
  ...recommended,
  'directive-selector': ['error', { type: 'attribute', prefix: 'app', style: 'camelCase' }],
  'component-selector': ['error', { type: 'element', prefix: 'app', style: 'kebab-case' }],
};

function checkTypeScript(text, filename) {
  const source = ts.createSourceFile(filename, text, ts.ScriptTarget.Latest, true);
  return checkSource(source, {
    rules,
    checkTemplate(html, file, offset) {
      const { line, character } = source.getLineAndCharacterOfPosition(offset);
      return checkTemplate(html, file).map((message) =>
        message.replace(
          /^(.*?):(\d+):(\d+) /,
          (_, path, row, column) =>
            [path, line + Number(row), Number(column) + (row === '1' ? character : 0)].join(':') +
            ' ',
        ),
      );
    },
  });
}

const files = new Bun.Glob('src/**/*.{ts,html}').scanSync('.');
const errors = [];
let count = 0;
for (const file of files) {
  count++;
  const text = await Bun.file(file).text();
  const check = file.endsWith('.ts') ? checkTypeScript : checkTemplate;
  errors.push(...check(text, file));
}
if (!count) throw new Error('No Angular files found in src.');
for (const error of errors) console.error(error);
if (errors.length) process.exitCode = 1;
