import ts from 'typescript';

const signalTypes = new Set([
  'InputSignal',
  'ModelSignal',
  'Signal',
  'WritableSignal',
  'InputSignalWithTransform',
]);
const factories = new Set([
  'computed',
  'contentChild',
  'contentChildren',
  'input',
  'linkedSignal',
  'model',
  'signal',
  'toSignal',
  'viewChild',
  'viewChildren',
]);
const functionMembers = new Set(['arguments', 'caller', 'length', 'name', 'toString']);

export function isSignalProperty(member, source) {
  if (!ts.isPropertyDeclaration(member)) {
    return false;
  }
  if (member.type) {
    return (
      ts.isTypeReferenceNode(member.type) && signalTypes.has(member.type.typeName.getText(source))
    );
  }
  let value = member.initializer;
  if (!value || !ts.isCallExpression(value)) {
    return false;
  }
  if (
    ts.isPropertyAccessExpression(value.expression) &&
    value.expression.name.text === 'asReadonly'
  ) {
    value = value.expression.expression;
  }
  if (!ts.isCallExpression(value)) {
    return false;
  }
  return factories.has(value.expression.getText(source).replace(/\.required$/, ''));
}

const expressionKinds = new Set([
  ts.SyntaxKind.IfStatement,
  ts.SyntaxKind.DoStatement,
  ts.SyntaxKind.WhileStatement,
  ts.SyntaxKind.CaseClause,
  ts.SyntaxKind.TypeOfExpression,
  ts.SyntaxKind.VoidExpression,
]);

function operands(node) {
  if (ts.isConditionalExpression(node)) {
    return [node.condition];
  }
  if (ts.isForStatement(node)) {
    return node.condition ? [node.condition] : [];
  }
  if (expressionKinds.has(node.kind)) {
    return [node.expression];
  }
  if (
    ts.isPrefixUnaryExpression(node) &&
    ![ts.SyntaxKind.PlusPlusToken, ts.SyntaxKind.MinusMinusToken].includes(node.operator)
  ) {
    return [node.operand];
  }
  if (
    ts.isBinaryExpression(node) &&
    !ts.isAssignmentOperator(node.operatorToken.kind) &&
    node.operatorToken.kind !== ts.SyntaxKind.CommaToken
  ) {
    return [node.left, node.right];
  }
  if (ts.isPropertyAccessExpression(node) && functionMembers.has(node.name.text)) {
    return [node.expression];
  }
  return [];
}

export function checkSignalReads(node, checker, report) {
  for (const operand of operands(node)) {
    const type = checker.getTypeAtLocation(operand);
    if (signalTypes.has(type.getSymbol()?.name) || signalTypes.has(type.aliasSymbol?.name)) {
      report(operand, 'no-uncalled-signals', 'Call the signal to read its value.');
    }
  }
}
