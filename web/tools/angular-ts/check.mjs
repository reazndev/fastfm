import { CssSelector } from '@angular/compiler';
import ts from 'typescript';

import nativeEvents from './native-events.json' with { type: 'json' };
import { checkSignalReads, isSignalProperty } from './signals.mjs';

export const recommended = {
  'contextual-lifecycle': 'error',
  'no-empty-lifecycle-method': 'error',
  'no-input-rename': 'error',
  'no-inputs-metadata-property': 'error',
  'no-output-native': 'error',
  'no-output-on-prefix': 'error',
  'no-output-rename': 'error',
  'no-outputs-metadata-property': 'error',
  'prefer-inject': 'error',
  'prefer-on-push-component-change-detection': 'error',
  'prefer-standalone': 'error',
  'use-pipe-transform-interface': 'error',
  'use-lifecycle-interface': 'warn',
};

const componentHooks = [
  'ngAfterContentChecked',
  'ngAfterContentInit',
  'ngAfterViewChecked',
  'ngAfterViewInit',
  'ngOnChanges',
  'ngOnDestroy',
  'ngOnInit',
  'ngDoCheck',
];
const contexts = new Map([
  ['Component', componentHooks],
  ['Directive', componentHooks],
  ['NgModule', ['ngDoBootstrap']],
  ['Injectable', ['ngOnDestroy']],
  ['Service', ['ngOnDestroy']],
  ['Pipe', ['ngOnDestroy']],
]);
const hooks = new Set([...contexts.values()].flat());
const events = new Set(nativeEvents);
const queryDecorators = new Set([
  'Input',
  'ViewChild',
  'ViewChildren',
  'ContentChild',
  'ContentChildren',
]);
const simpleTypes = new Set(['string', 'number', 'boolean', 'bigint', 'symbol', 'any', 'unknown']);

function calls(node) {
  return (ts.getDecorators(node) ?? []).map((d) => d.expression).filter(ts.isCallExpression);
}

function property(object, key) {
  if (!object || !ts.isObjectLiteralExpression(object)) {
    return undefined;
  }
  return object.properties.find((p) => p.name?.text === key)?.initializer;
}

function validName(name, config) {
  const prefixes = [config.prefix ?? ''].flat();
  if (config.style === 'camelCase') {
    return (
      /^[a-zA-Z0-9]+$/.test(name) &&
      prefixes.some(
        (prefix) =>
          !prefix || (name.startsWith(prefix) && /^[A-Z0-9]/.test(name.slice(prefix.length))),
      )
    );
  }
  return (
    /^[a-z0-9]+(-[a-z0-9]+)*$/.test(name) &&
    prefixes.some((prefix) => !prefix || name.startsWith(prefix + '-'))
  );
}

function validSelector(selector, config) {
  const types = [config.type].flat();
  return CssSelector.parse(selector).some(
    ({ element, attrs }) =>
      (types.includes('element') && element && validName(element, config)) ||
      (types.includes('attribute') &&
        attrs.some((name, index) => index % 2 === 0 && validName(name, config))),
  );
}

function checkSelector(ctx, kind, selector, metadata) {
  const rule = kind.toLowerCase() + '-selector';
  const settings = ctx.rules[rule];
  if (!Array.isArray(settings)) {
    return;
  }
  const config = settings[1];
  if (config.exact && selector?.text !== config.exact) {
    ctx.report(selector ?? metadata, rule, 'Keep the public selector ' + config.exact + '.');
  } else if (selector?.text && !validSelector(selector.text, config)) {
    ctx.report(
      selector,
      rule,
      'Use the configured selector prefix and case for ' + config.prefix + '.',
    );
  }
}

function checkOutput(name, node, report) {
  if (events.has(name)) {
    report(node, 'no-output-native', 'Choose an output name distinct from a DOM event.');
  }
  if (/^on(?:[^a-z]|$)/.test(name)) {
    report(node, 'no-output-on-prefix', 'Remove the on prefix from this output.');
  }
}

function checkBindings(ctx, metadata) {
  for (const field of ['inputs', 'outputs']) {
    const value = property(metadata, field);
    if (!value) {
      continue;
    }
    ctx.report(value, 'no-' + field + '-metadata-property', 'Declare ' + field + ' on the class.');
    if (field === 'outputs' && ts.isArrayLiteralExpression(value)) {
      for (const element of value.elements) {
        for (const name of element.text?.split(':') ?? []) {
          checkOutput(name.trim(), element, ctx.report);
        }
      }
    }
  }
}

function checkComponent(ctx, metadata) {
  const strategy = property(metadata, 'changeDetection')?.getText(ctx.source);
  if (
    strategy?.startsWith('ChangeDetectionStrategy.') &&
    strategy !== 'ChangeDetectionStrategy.OnPush'
  ) {
    ctx.report(
      metadata,
      'prefer-on-push-component-change-detection',
      'Use OnPush change detection.',
    );
  }
  const template = property(metadata, 'template');
  if (template && ts.isStringLiteralLike(template) && ctx.checkTemplate) {
    ctx.errors.push(
      ...ctx.checkTemplate(template.text, ctx.source.fileName, template.getStart(ctx.source) + 1),
    );
  }
}

function checkMetadata(ctx, call, kind) {
  const metadata = call.arguments[0];
  const selector = property(metadata, 'selector');
  if (kind === 'Directive' || kind === 'Component') {
    checkSelector(ctx, kind, selector, metadata ?? call);
    checkBindings(ctx, metadata);
  }
  const standalone = property(metadata, 'standalone');
  if (standalone && standalone.kind !== ts.SyntaxKind.TrueKeyword) {
    ctx.report(standalone, 'prefer-standalone', 'Keep standalone enabled.');
  }
  if (kind === 'Component') {
    checkComponent(ctx, metadata);
  }
  return selector?.text ?? '';
}

function checkAlias(ctx, selector, alias, name, output) {
  if (output) {
    checkOutput(alias.text, alias, ctx.report);
  }
  const allowed = selector
    .replace(/[\[\]\s]/g, '')
    .split(',')
    .filter(Boolean);
  if (
    alias.text !== name &&
    allowed.some(
      (s) => alias.text === s || alias.text === s + name[0].toUpperCase() + name.slice(1),
    )
  ) {
    return;
  }
  if (
    !output &&
    (selector.includes('[' + alias.text + ']') ||
      (alias.text.startsWith('aria-') &&
        alias.text.replace(/-([a-z])/g, (_, c) => c.toUpperCase()) === name))
  ) {
    return;
  }
  ctx.report(
    alias,
    output ? 'no-output-rename' : 'no-input-rename',
    'Use the public binding name directly.',
  );
}

function checkBinding(ctx, member, call, selector) {
  const name = member.name?.text;
  if (!name) {
    return;
  }
  const fn = call.expression.getText(ctx.source);
  const output = ['Output', 'output', 'outputFromObservable'].includes(fn);
  if (output) {
    checkOutput(name, member, ctx.report);
  }
  if (!output && !['Input', 'input', 'input.required', 'model', 'model.required'].includes(fn)) {
    return;
  }
  const decorator = fn === 'Input' || fn === 'Output';
  const alias = call.arguments
    .map((a) => property(a, 'alias') ?? (decorator ? a : undefined))
    .find((a) => a?.text);
  if (!alias) {
    return;
  }
  checkAlias(ctx, selector, alias, name, output);
}

function checkFields(ctx, member, selector) {
  if (
    isSignalProperty(member, ctx.source) &&
    !member.modifiers?.some((m) => m.kind === ts.SyntaxKind.ReadonlyKeyword)
  ) {
    ctx.report(member.name, 'prefer-signals', 'Declare the signal readonly.');
  }
  for (const call of calls(member)) {
    const decorator = call.expression.getText(ctx.source);
    if (queryDecorators.has(decorator)) {
      ctx.report(call, 'prefer-signals', 'Use a signal binding.');
    }
    if (decorator === 'Output') {
      ctx.report(call, 'prefer-output-emitter-ref', 'Declare the event with output().');
    }
    checkBinding(ctx, member, call, selector);
  }
  if (member.initializer && ts.isCallExpression(member.initializer)) {
    checkBinding(ctx, member, member.initializer, selector);
  }
}

function checkInjection(ctx, member) {
  for (const param of member.parameters) {
    if (
      param.modifiers?.length ||
      (param.type && !simpleTypes.has(param.type.getText(ctx.source)))
    ) {
      ctx.report(param, 'prefer-inject', 'Use inject() to request this dependency.');
    }
  }
}

function checkHook(ctx, member, kind, interfaces) {
  const hook = member.name?.text;
  if (!ts.isMethodDeclaration(member) || !hooks.has(hook)) {
    return;
  }
  if (!contexts.get(kind).includes(hook)) {
    ctx.report(member, 'contextual-lifecycle', kind + ' does not support ' + hook + '.');
  }
  if (member.body?.statements.length === 0) {
    ctx.report(member, 'no-empty-lifecycle-method', 'Remove the empty ' + hook + ' method.');
  }
  if (
    !interfaces.includes(hook.slice(2)) &&
    !member.modifiers?.some((m) => m.kind === ts.SyntaxKind.OverrideKeyword)
  ) {
    ctx.report(member, 'use-lifecycle-interface', 'Implement ' + hook.slice(2) + '.');
  }
}

function checkClass(ctx, node, call) {
  const kind = call?.expression.getText(ctx.source);
  const selector = kind ? checkMetadata(ctx, call, kind) : '';
  const interfaces =
    node.heritageClauses
      ?.filter((c) => c.token === ts.SyntaxKind.ImplementsKeyword)
      .flatMap((c) => c.types.map((t) => t.expression.getText(ctx.source).split('.').at(-1))) ?? [];
  if (kind === 'Pipe' && !interfaces.includes('PipeTransform')) {
    ctx.report(node, 'use-pipe-transform-interface', 'Implement PipeTransform.');
  }
  for (const member of node.members) {
    checkFields(ctx, member, selector);
    if (!kind) {
      continue;
    }
    if (ts.isConstructorDeclaration(member) && kind !== 'NgModule') {
      checkInjection(ctx, member);
    }
    checkHook(ctx, member, kind, interfaces);
  }
}

function level(setting) {
  return Array.isArray(setting) ? setting[0] : setting;
}

export function checkSource(
  source,
  { rules = recommended, checkTemplate, checker, warn = console.warn } = {},
) {
  const errors = [];
  const report = (node, rule, message) => {
    const severity = level(rules[rule]);
    if (!severity || severity === 'off') {
      return;
    }
    const { line, character } = source.getLineAndCharacterOfPosition(node.getStart(source));
    const text =
      source.fileName + ':' + (line + 1) + ':' + (character + 1) + ' ' + rule + ' ' + message;
    if (severity === 'warn' || severity === 1) {
      warn(text);
    } else {
      errors.push(text);
    }
  };
  const ctx = { source, rules, checkTemplate, report, errors };
  const signals = level(rules['no-uncalled-signals']);
  if (signals && signals !== 'off' && !checker) {
    throw new Error('no-uncalled-signals needs a TypeChecker');
  }
  function visit(node) {
    if (ts.isClassDeclaration(node) || ts.isClassExpression(node)) {
      const call = calls(node).find((d) => contexts.has(d.expression.getText(source)));
      checkClass(ctx, node, call);
    }
    if (signals && signals !== 'off') {
      checkSignalReads(node, checker, report);
    }
    ts.forEachChild(node, visit);
  }
  visit(source);
  return errors;
}
