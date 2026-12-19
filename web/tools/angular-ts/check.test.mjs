import { expect, it } from 'bun:test';
import ts from 'typescript';

import { checkSource, recommended } from './check.mjs';

const rules = {
  ...recommended,
  'use-lifecycle-interface': 'error',
  'prefer-signals': 'error',
  'prefer-output-emitter-ref': 'error',
  'directive-selector': ['error', { type: 'attribute', prefix: 'app', style: 'camelCase' }],
  'component-selector': ['error', { type: 'element', prefix: 'app', style: 'kebab-case' }],
};

function inspect(code, options = {}) {
  const file = ts.createSourceFile('fixture.ts', code, ts.ScriptTarget.Latest, true);
  return checkSource(file, { rules, ...options });
}

const invalid = {
  'component-selector': "@Component({selector:'wrong-name'}) class A {}",
  'directive-selector': "@Directive({selector:'[wrongName]'}) class A {}",
  'contextual-lifecycle': '@Injectable() class A { ngOnInit() {} }',
  'no-empty-lifecycle-method': '@Component({}) class A { ngOnInit() {} }',
  'use-lifecycle-interface': '@Component({}) class A { ngOnDestroy() { this.close() } }',
  'use-pipe-transform-interface': '@Pipe({}) class A {}',
  'prefer-inject': '@Injectable() class A { constructor(private dep: Dep) {} }',
  'prefer-on-push-component-change-detection':
    '@Component({changeDetection:ChangeDetectionStrategy.Eager}) class A {}',
  'prefer-standalone': '@Directive({standalone:false}) class A {}',
  'no-inputs-metadata-property': '@Directive({inputs:["x"]}) class A {}',
  'no-outputs-metadata-property': '@Directive({outputs:["x"]}) class A {}',
  'no-output-native': '@Component({}) class A { readonly click = output() }',
  'no-output-on-prefix': '@Component({}) class A { readonly onClose = output() }',
  'no-output-rename': '@Component({}) class A { readonly saved = output({alias:"done"}) }',
  'no-input-rename': '@Component({}) class A { readonly text = input("",{alias:"body"}) }',
  'prefer-signals': '@Component({}) class A { text = signal(false) }',
  'prefer-output-emitter-ref': '@Directive({}) class A { @Output() done = new EventEmitter() }',
};

for (const [rule, code] of Object.entries(invalid)) {
  it('rejects violations of ' + rule, () => {
    expect(inspect(code).join('\n')).toContain(rule);
  });
}

it('checks the actual template and its location', () => {
  const code = '@Component({template:"<p>OK</p>"}) class A {}';
  const checkTemplate = (text, file, start) => [text, file, start];
  expect(inspect(code, { checkTemplate })).toEqual([
    '<p>OK</p>',
    'fixture.ts',
    code.indexOf('<p>'),
  ]);
});

it('accepts signal components and standalone defaults', () => {
  expect(
    inspect(`
    @Component({selector:'app-tab'}) class Tab implements OnInit {
      readonly open = input.required<boolean>();
      readonly done = output<void>();
      ngOnInit() { this.open(); }
    }
    @Directive({selector:'[appMenu]'}) class Menu {}
    @Pipe({name:'date'}) class DatePipe implements PipeTransform {}
  `),
  ).toEqual([]);
});
