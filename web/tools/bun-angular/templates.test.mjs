import { expect, test } from 'bun:test';
import { checkTemplate } from './templates.mjs';

const fixtures = {
  'banana-in-box': '<input ([value])="v">',
  eqeqeq: '{{ a == b }}',
  'no-negated-async': '{{ !(items | async) }}',
  'prefer-control-flow': '<p *ngIf="show">Hi</p>',
  'alt-text': '<img>',
  'click-events-have-key-events': '<div (click)="save()">Save</div>',
  'elements-content': '<button type="button"></button>',
  'interactive-supports-focus': '<div (click)="save()">Save</div>',
  'label-has-associated-control': '<label>Name</label>',
  'mouse-events-have-key-events': '<div (mouseover)="show()"></div>',
  'no-autofocus': '<input autofocus>',
  'no-distracting-elements': '<marquee>Breaking</marquee>',
  'role-has-required-aria': '<div role="checkbox">Save</div>',
  'table-scope': '<div scope="row"></div>',
  'valid-aria': '<div aria-unknown="foo"></div>',
};

function check(html) {
  return checkTemplate(html, 'fixture.html');
}

for (const [rule, html] of Object.entries(fixtures)) {
  test(rule, () => {
    expect(check(html).some((message) => message.includes(' ' + rule + ' '))).toBe(true);
  });
}

test('accepts an accessible action', () => {
  expect(check('<button type="button" (click)="save()">Save</button>')).toEqual([]);
});

test('rejects broken templates', () => {
  expect(check('<div></span>')).not.toEqual([]);
});

test('keeps named exceptions on the next line', () => {
  const html =
    '<!-- template-disable-next-line no-autofocus -- focus trap -->\n<input autofocus>\n<input autofocus>';
  expect(check(html)).toHaveLength(1);
  expect(check(html)[0]).toContain('fixture.html:3:');
});

test('reports unused template exceptions', () => {
  const issues = check('<!-- template-disable-next-line no-autofocus -- focus trap -->\n<input>');
  expect(issues.join(' ')).toContain('Unused template exception');
});

test('checks child selectors and nested expressions independently of their parent type', () => {
  const html = '@if (open) { <div role="checkbox" aria-unknown="x">{{ !(items | async) }}</div> }';
  const messages = check(html).join(' ');
  expect(messages).toContain('role-has-required-aria');
  expect(messages).toContain('valid-aria');
  expect(messages).toContain('no-negated-async');
});
