// Adapted from angular-eslint 22.6.0, MIT. See LICENSE.

export const keys = {
    ASTWithSource: ['ast'],
    Binary: ['left', 'right'],
    BoundAttribute: ['value'],
    BoundEvent: ['handler'],
    BoundText: ['value'],
    Call: ['receiver', 'args'],
    SafeCall: ['receiver', 'args'],
    Conditional: ['condition', 'trueExp', 'falseExp'],
    Element: ['children', 'inputs', 'outputs', 'attributes'],
    Interpolation: ['expressions'],
    KeyedRead: ['receiver', 'key'],
    SafeKeyedRead: ['receiver', 'key'],
    NonNullAssert: ['expression'],
    PrefixNot: ['expression'],
    Program: ['templateNodes'],
    PropertyRead: ['receiver'],
    SafePropertyRead: ['receiver'],
    Template: ['templateAttrs', 'children', 'inputs'],
    BindingPipe: ['exp', 'args'],
    DeferredBlock: [
        'children',
        'placeholder',
        'loading',
        'error',
        'triggers',
        'prefetchTriggers',
        'hydrateTriggers',
    ],
    DeferredBlockLoading: ['children'],
    DeferredBlockError: ['children'],
    DeferredBlockPlaceholder: ['children'],
    Object: ['when'],
    BoundDeferredTrigger: ['value'],
    IfBlock: ['branches'],
    IfBlockBranch: ['children', 'expression'],
    SwitchBlock: ['groups', 'expression'],
    SwitchBlockCaseGroup: ['cases', 'children'],
    SwitchBlockCase: ['expression'],
    ForLoopBlock: ['children', 'empty', 'expression', 'trackBy'],
    ForLoopBlockEmpty: ['children'],
    Content: ['children'],
    LetDeclaration: ['value'],
    ParenthesizedExpression: ['expression'],
    // Angular v22 expression syntax. Without these entries traversal falls back
    // to `getFallbackKeys`, whose filter drops single-object children that do not
    // yet have a `.type` string at preprocess time, silently dropping entire
    // subtrees nested inside these positions.
    // NOTE: `ArrowFunction.parameters` are name-only
    // `ArrowFunctionIdentifierParameter` nodes with no nested expressions, so they
    // intentionally do not need traversal.
    ArrowFunction: ['body'],
    SpreadElement: ['expression'],
    TaggedTemplateLiteral: ['tag', 'template'],
};
import * as compiler from "@angular/compiler";

// convert-source-span-to-loc
const module0 = (() => {
const exports = {};
exports.convertNodeSourceSpanToLoc = convertNodeSourceSpanToLoc;
exports.convertElementSourceSpanToLoc = convertElementSourceSpanToLoc;
const bundled_angular_compiler_1 = compiler;
function convertNodeSourceSpanToLoc(sourceSpan) {
    return {
        start: {
            line: sourceSpan.start.line + 1,
            column: sourceSpan.start.col,
        },
        end: {
            line: sourceSpan.end.line + 1,
            column: sourceSpan.end.col,
        },
    };
}
function convertElementSourceSpanToLoc(context, node) {
    if (node.type !== 'Element') {
        // We explicitly throw an exception since this function should not be used
        // with non-element nodes, e.g. `TextAttribute` or `MethodDefinition`, etc.
        throw new Error('convertElementSourceSpanToLoc is intended to be used only with elements.');
    }
    // Void elements are "self-closed" elements, e.g. `<img />` or `<area />`.
    // The Angular compiler explicitly doesn't set the end source span for void
    // elements, but we still have to find its location to be able to report failures.
    if ((0, bundled_angular_compiler_1.getHtmlTagDefinition)(node.name).isVoid) {
        // Fallback to the original `node` if the
        // `tryToFindTheVoidNodeThatMatchesTheSourceSpan` returns nothing.
        node = (tryToFindTheVoidNodeThatMatchesTheSourceSpan(context, node) ||
            node);
    }
    return convertNodeSourceSpanToLoc(node.sourceSpan);
}
function tryToFindTheVoidNodeThatMatchesTheSourceSpan(context, node) {
    // Previously, `codelyzer` used `TemplateParser` to parse a template into an AST tree.
    // The `TemplateParser` used `HtmlParser`, because `HtmlParser` still sets the end span
    // for void elements.
    const { rootNodes } = getHtmlParser().parse(context.sourceCode.getText(), context.filename);
    return lookupTheVoidNode(rootNodes, node.sourceSpan);
}
function lookupTheVoidNode(rootNodes, sourceSpan) {
    for (const node of rootNodes) {
        if (
        // We can't compare by `node.sourceSpan == sourceSpan` since references
        // will differ. But comparing `line` and` offset` is the
        // correct way, because they will not differ.
        node.sourceSpan.start.line === sourceSpan.start.line &&
            node.sourceSpan.start.offset === sourceSpan.start.offset) {
            return node;
        }
        // `HtmlParser` will return a list of root nodes, these nodes
        // can be either text or elements. Elements might have child elements.
        if (node instanceof bundled_angular_compiler_1.Element) {
            const voidNodeBeingLookedUp = lookupTheVoidNode(node.children, sourceSpan);
            if (voidNodeBeingLookedUp !== null) {
                return voidNodeBeingLookedUp;
            }
        }
    }
    return null;
}
let htmlParser = null;
// Initialize the `HtmlParser` class lazily only when the function is
// invoked for the first time.
function getHtmlParser() {
    return htmlParser || (htmlParser = new bundled_angular_compiler_1.HtmlParser());
}
return exports;
})();
export const services = module0;

// banana-in-box
const module1 = (() => {
const exports = {};
exports.RULE_NAME = 'banana-in-box';
const INVALID_PATTERN = /\[(.*)\]/;
const VALID_CLOSE_BOX = ')]';
const VALID_OPEN_BOX = '[(';
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            bananaInBox: 'Invalid binding syntax. Use [(expr)] instead',
        },
        defaultOptions: [],
    },
    create(context) {
        const parserServices = context.services;
        const sourceCode = context.sourceCode;
        return {
            BoundEvent({ name, sourceSpan }) {
                const matches = name.match(INVALID_PATTERN);
                if (!matches)
                    return;
                const loc = parserServices.convertNodeSourceSpanToLoc(sourceSpan);
                context.report({
                    messageId: 'bananaInBox',
                    loc,
                    fix: (fixer) => {
                        const [, textInTheBox] = matches;
                        const textToReplace = `${VALID_OPEN_BOX}${textInTheBox}${VALID_CLOSE_BOX}`;
                        const startIndex = sourceCode.getIndexFromLoc(loc.start);
                        return fixer.replaceTextRange([startIndex, startIndex + name.length + 2], textToReplace);
                    },
                });
            },
        };
    },
});
return exports;
})();

// get-nearest-node-from
const module3 = (() => {
const exports = {};
exports.getNearestNodeFrom = getNearestNodeFrom;
const types_1 = { AST_NODE_TYPES: { Program: "Program" } };
function isProgram(node) {
    return node.type === types_1.AST_NODE_TYPES.Program;
}
function getNearestNodeFrom({ parent }, predicate) {
    while (parent && !isProgram(parent)) {
        if (predicate(parent)) {
            return parent;
        }
        parent = parent.parent;
    }
    return null;
}
return exports;
})();

// literal-primitive
const module4 = (() => {
const exports = {};
exports.isLiteralPrimitive = isLiteralPrimitive;
exports.isStringLiteralPrimitive = isStringLiteralPrimitive;
exports.getLiteralPrimitiveStringValue = getLiteralPrimitiveStringValue;
const bundled_angular_compiler_1 = compiler;
function isLiteralPrimitive(node) {
    // The template parser stamps `type` from `constructor.name`. `instanceof`
    // fails when more than one copy of `@angular-eslint/bundled-angular-compiler`
    // is installed (version mismatches, Yarn `hoistingLimits`, etc.).
    return (!!node &&
        (node.type === 'LiteralPrimitive' ||
            node instanceof bundled_angular_compiler_1.LiteralPrimitive));
}
function isStringLiteralPrimitive(node) {
    return isLiteralPrimitive(node) && typeof node.value === 'string';
}
function getLiteralPrimitiveStringValue(node, quote) {
    return typeof node.value === 'string'
        ? `${node.value.replaceAll(quote, `\\${quote}`)}`
        : String(node.value);
}
return exports;
})();

// eqeqeq
const module2 = (() => {
const exports = {};
const bundled_angular_compiler_1 = compiler;


const get_nearest_node_from_1 = module3;
const literal_primitive_1 = module4;
exports.RULE_NAME = 'eqeqeq';
const DEFAULT_OPTIONS = { allowNullOrUndefined: false };
exports.default = ({
    name: 'eqeqeq',
    meta: {
        messages: {
            eqeqeq: 'Expected `{{expectedOperation}}` but received `{{actualOperation}}`',
            suggestStrictEquality: 'Replace `{{actualOperation}}` with `{{expectedOperation}}`',
        },
        defaultOptions: [DEFAULT_OPTIONS],
    },
    create(context, [{ allowNullOrUndefined }]) {

        const sourceCode = context.sourceCode;
        return {
            'Binary[operation=/^(==|!=)$/]'(node) {
                const { left, operation, right, sourceSpan: { start, end }, } = node;
                if (allowNullOrUndefined && (isNilValue(left) || isNilValue(right))) {
                    return;
                }
                const data = {
                    actualOperation: operation,
                    expectedOperation: `${operation}=`,
                };
                context.report({
                    loc: {
                        start: sourceCode.getLocFromIndex(start),
                        end: sourceCode.getLocFromIndex(end),
                    },
                    messageId: 'eqeqeq',
                    data,
                    ...(isStringNonNumericValue(left) || isStringNonNumericValue(right)
                        ? {
                            fix: (fixer) => getFix({ node, right, end, sourceCode, fixer }),
                        }
                        : {
                            suggest: [
                                {
                                    messageId: 'suggestStrictEquality',
                                    fix: (fixer) => getFix({ node, right, end, sourceCode, fixer }),
                                    data,
                                },
                            ],
                        }),
                });
            },
        };
    },
});
function getSpanLength({ span: { start, end } }) {
    return end - start;
}
const getFix = ({ node, right, end, sourceCode, fixer, }) => {
    const result = (0, get_nearest_node_from_1.getNearestNodeFrom)(node, isASTWithSource);
    if (!result?.source)
        return null;
    const { source, ast } = result;
    let startOffset = 0;
    while (!isInterpolation(ast) && isLeadingTriviaChar(source[startOffset])) {
        startOffset++;
    }
    const endRange = end - startOffset - getSpanLength(right) - 1;
    let eqOffset = 0;
    while (sourceCode.text[endRange - eqOffset] !== '=') {
        eqOffset++;
    }
    return fixer.insertTextAfterRange([endRange - eqOffset, endRange - eqOffset], '=');
};
function isLeadingTriviaChar(char) {
    return char === '\n' || char === ' ';
}
function isASTWithSource(node) {
    return node instanceof bundled_angular_compiler_1.ASTWithSource;
}
function isInterpolation(node) {
    return node instanceof bundled_angular_compiler_1.Interpolation;
}
function isNumeric(value) {
    return (!Number.isNaN(Number.parseFloat(String(value))) &&
        Number.isFinite(Number(value)));
}
function isStringNonNumericValue(ast) {
    return (0, literal_primitive_1.isStringLiteralPrimitive)(ast) && !isNumeric(ast.value);
}
function isNilValue(ast) {
    return ((0, literal_primitive_1.isLiteralPrimitive)(ast) && (ast.value === null || ast.value === undefined));
}
return exports;
})();

// no-negated-async
const module5 = (() => {
const exports = {};
const bundled_angular_compiler_1 = compiler;


exports.RULE_NAME = 'no-negated-async';
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            noNegatedAsync: 'Async pipe results should not be negated. Use `(observable | async) === false`, `(observable | async) === null`, or `(observable | async) === undefined` to check its value instead',
            noNegatedValueForAsync: 'Values used with the async pipe should not be negated.',
            suggestFalseComparison: 'Compare with `false`',
            suggestNullComparison: 'Compare with `null`',
            suggestUndefinedComparison: 'Compare with `undefined`',
            suggestUsingNonNegatedValue: 'Use non-negated value',
        },
        defaultOptions: [],
    },
    create(context) {

        const sourceCode = context.sourceCode;
        function reportNegatedAsync(prefixNotNode) {
            const { start, end } = prefixNotNode.sourceSpan;
            context.report({
                messageId: 'noNegatedAsync',
                loc: {
                    start: sourceCode.getLocFromIndex(start),
                    end: sourceCode.getLocFromIndex(end),
                },
                suggest: getSuggestionsSchema().map(({ messageId, textToInsert }) => ({
                    messageId,
                    fix: (fixer) => [
                        fixer.removeRange([start, start + 1]),
                        fixer.insertTextAfterRange([end, end], textToInsert),
                    ],
                })),
            });
        }
        return {
            'BindingPipe[name="async"]'(bindingPipe) {
                if (bindingPipe.exp instanceof bundled_angular_compiler_1.PrefixNot) {
                    const sourceSpanStart = bindingPipe.sourceSpan.start;
                    const sourceSpanEnd = bindingPipe.sourceSpan.end;
                    context.report({
                        messageId: 'noNegatedValueForAsync',
                        loc: {
                            start: sourceCode.getLocFromIndex(sourceSpanStart),
                            end: sourceCode.getLocFromIndex(sourceSpanEnd),
                        },
                        suggest: [
                            {
                                messageId: 'suggestUsingNonNegatedValue',
                                fix: (fixer) => fixer.removeRange([sourceSpanStart, sourceSpanStart + 1]),
                            },
                        ],
                    });
                }
            },
            ':not(PrefixNot) > PrefixNot > BindingPipe[name="async"]'({ parent, }) {
                reportNegatedAsync(parent);
            },
            ':not(PrefixNot) > PrefixNot > ParenthesizedExpression > BindingPipe[name="async"]'({ parent: { parent }, }) {
                reportNegatedAsync(parent);
            },
        };
    },
});

function getSuggestionsSchema() {
    return [
        { messageId: 'suggestFalseComparison', textToInsert: ' === false' },
        { messageId: 'suggestNullComparison', textToInsert: ' === null' },
        {
            messageId: 'suggestUndefinedComparison',
            textToInsert: ' === undefined',
        },
    ];
}
return exports;
})();

// prefer-control-flow
const module6 = (() => {
const exports = {};
exports.RULE_NAME = 'prefer-control-flow';
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            preferControlFlow: 'Use built-in control flow instead of directive {{name}}.',
        },
        defaultOptions: [],
    },
    create(context) {
        const parserServices = context.services;
        return {
            'BoundAttribute[name=/^(ngForOf|ngIf|ngSwitch)$/]'({ sourceSpan, name, }) {
                const loc = parserServices.convertNodeSourceSpanToLoc(sourceSpan);
                context.report({
                    messageId: 'preferControlFlow',
                    loc,
                    data: { name },
                });
            },
        };
    },
});
return exports;
})();

// constants
const module9 = (() => {
const exports = {};
/**
 * A representation of a property read.
 * @example
 * ```html
 * <input [disabled]="disabled">
 * ```
 */
exports.PROPERTY_READ = Symbol('PROPERTY_READ');
return exports;
})();

// get-original-attribute-name
const module10 = (() => {
const exports = {};
exports.getOriginalAttributeName = getOriginalAttributeName;
const bundled_angular_compiler_1 = compiler;
/**
 * Returns the original attribute name.
 * @example
 * ```html
 * <div [style.display.none]="test"></div> <!-- Instead of "display", "style.display.none" -->
 * <div [attr.role]="'none'"></div> <!-- Instead of "attr.role", "role" -->
 * <div ([ngModel])="test"></div> <!-- Instead of "ngModel", "ngModelChange" -->
 * <div (@fade.start)="handle()"></div> <!-- Instead of "fade", "@fade.start" -->
 * ```
 */
function getOriginalAttributeName(attribute) {
    const { details } = attribute.keySpan ?? {};
    if (!details) {
        return attribute.name;
    }
    if (attribute instanceof bundled_angular_compiler_1.TmplAstBoundEvent) {
        return isTwoWayDataBinding(attribute) ? attribute.name : details;
    }
    return details.replace('attr.', '');
}
function isTwoWayDataBinding({ keySpan: { details }, name, }) {
    return name === `${details}Change`;
}
return exports;
})();

// get-attribute-value
const module8 = (() => {
const exports = {};
exports.getAttributeValue = getAttributeValue;
const bundled_angular_compiler_1 = compiler;
const constants_1 = module9;
const get_original_attribute_name_1 = module10;
/**
 * Extracts the attribute value.
 * @example
 * ```ts
 * getAttributeValue(Element(`<div property="test"></div>`), 'nonExistent'); // null
 * getAttributeValue(Element(`<div aria-role="none"></div>`), 'role'); // 'none'
 * getAttributeValue(Element(`<div [attr.aria-checked]="true"></div>`), 'aria-checked'); // true
 * getAttributeValue(Element(`<button [variant]="variant"></button>`), 'variant'); // PROPERTY
 * ```
 */
function getAttributeValue({ attributes, inputs }, attributeName) {
    const attributeOrInput = [...attributes, ...inputs].find((attrOrInput) => (0, get_original_attribute_name_1.getOriginalAttributeName)(attrOrInput) === attributeName);
    if (typeof attributeOrInput?.value === 'string') {
        return attributeOrInput.value;
    }
    if (!(attributeOrInput?.value instanceof bundled_angular_compiler_1.ASTWithSource)) {
        return null;
    }
    if (attributeOrInput.value.ast instanceof bundled_angular_compiler_1.LiteralArray) {
        return attributeOrInput.value.ast.expressions;
    }
    if (attributeOrInput.value.ast instanceof bundled_angular_compiler_1.LiteralMap) {
        const { keys, values } = attributeOrInput.value.ast;
        return keys.reduce((current, next, index) => {
            // Skip spread keys as they don't have a key property
            if (next.kind === 'spread') {
                return current;
            }
            return current.set(next.key, values[index]);
        }, new Map());
    }
    if (attributeOrInput.value.ast instanceof bundled_angular_compiler_1.LiteralPrimitive) {
        return attributeOrInput.value.ast.value;
    }
    return constants_1.PROPERTY_READ;
}
return exports;
})();

// alt-text
const module7 = (() => {
const exports = {};
const get_attribute_value_1 = module8;
exports.RULE_NAME = 'alt-text';
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            altText: '<{{element}}/> element must have a text alternative.',
        },
        defaultOptions: [],
    },
    create(context) {
        const parserServices = context.services;
        return {
            'Element[name=/^(img|area|object|input)$/i]'(node) {
                const isValid = isValidNode(node);
                if (!isValid) {
                    const loc = parserServices.convertElementSourceSpanToLoc(context, node);
                    context.report({
                        loc,
                        messageId: 'altText',
                        data: {
                            element: node.name,
                        },
                    });
                }
            },
        };
    },
});
function isValidNode(node) {
    const tagName = node.name.toLowerCase();
    if (tagName === 'img') {
        return isValidImgNode(node);
    }
    else if (tagName === 'object') {
        return isValidObjectNode(node);
    }
    else if (tagName === 'area') {
        return isValidAreaNode(node);
    }
    else {
        return isValidInputNode(node);
    }
}
/**
 * In this case, we check that the `<img>` element has an `alt` attribute or `attr.alt` binding.
 */
function isValidImgNode(node) {
    return (node.attributes.some(({ name }) => isAlt(name)) ||
        node.inputs.some(({ name }) => isAlt(name)));
}
/**
 * In this case, we check that the `<object>` element has a `title` or `aria-label` attribute.
 * Otherwise, we check for the presence of `attr.title` or `attr.aria-label` bindings.
 */
function isValidObjectNode(node) {
    let hasTitleAttribute = false, hasAriaLabelAttribute = false;
    for (const attribute of node.attributes) {
        hasTitleAttribute = hasTitleAttribute || attribute.name === 'title';
        hasAriaLabelAttribute =
            hasAriaLabelAttribute || isAriaLabel(attribute.name);
    }
    // Note that we return "early" before looping through `element.inputs`.
    // Because if the element has an attribute, then we don't need to iterate
    // over the inputs unnecessarily.
    if (hasTitleAttribute || hasAriaLabelAttribute) {
        return true;
    }
    let hasTitleBinding = false, hasAriaLabelBinding = false;
    for (const input of node.inputs) {
        hasTitleBinding = hasTitleBinding || input.name === 'title';
        hasAriaLabelBinding = hasAriaLabelBinding || isAriaLabel(input.name);
    }
    if (hasTitleBinding || hasAriaLabelBinding) {
        return true;
    }
    return (node.children.length > 0 &&
        !!node.children[0].value);
}
/**
 * In this case, we check that the `<area>` element has an `alt` or `aria-label` attribute.
 * Otherwise, we check for the presence of `attr.alt` or `attr.aria-label` bindings.
 */
function isValidAreaNode(node) {
    let hasAltAttribute = false, hasAriaLabelAttribute = false;
    for (const attribute of node.attributes) {
        hasAltAttribute = hasAltAttribute || isAlt(attribute.name);
        hasAriaLabelAttribute =
            hasAriaLabelAttribute || isAriaLabel(attribute.name);
    }
    // Note that we return "early" before looping through `element.inputs`.
    // Because if the element has an attribute, then we don't need to iterate
    // over the inputs unnecessarily.
    if (hasAltAttribute || hasAriaLabelAttribute) {
        return true;
    }
    let hasAltBinding = false, hasAriaLabelBinding = false;
    for (const input of node.inputs) {
        hasAltBinding = hasAltBinding || isAlt(input.name);
        hasAriaLabelBinding = hasAriaLabelBinding || isAriaLabel(input.name);
    }
    return hasAltBinding || hasAriaLabelBinding;
}
/**
 * In this case, we check that the `<input>` element has an `alt` or `aria-label` attribute.
 * Otherwise, we check for the presence of `attr.alt` or `attr.aria-label` bindings.
 */
function isValidInputNode(node) {
    const type = (0, get_attribute_value_1.getAttributeValue)(node, 'type');
    // We are only interested in the `<input type="image">` elements.
    if (type !== 'image') {
        return true;
    }
    else {
        return isValidAreaNode(node);
    }
}
function isAriaLabel(name) {
    return name === 'aria-label' || name === 'aria-labelledby';
}
function isAlt(name) {
    return name === 'alt';
}
return exports;
})();

// has-ignored-directive
const module12 = (() => {
const exports = {};
exports.createIgnoredDirectiveMatcher = createIgnoredDirectiveMatcher;
const REGEX_LITERAL_PATTERN = /^\/(.+)\/([a-z]*)$/;
/**
 * Compiles an `ignoreWithDirectives` option into a predicate that reports
 * whether an element carries one of the ignored directives.
 *
 * Entries wrapped in slashes, e.g. `/^tui/`, are treated as regular
 * expressions (an optional flags suffix is supported, e.g. `/^tui/i`).
 * All other entries are matched exactly against the directive name.
 */
function createIgnoredDirectiveMatcher(ignoreWithDirectives) {
    if (!ignoreWithDirectives || ignoreWithDirectives.length === 0) {
        return () => false;
    }
    const matchers = ignoreWithDirectives.map((entry) => {
        const regexLiteral = REGEX_LITERAL_PATTERN.exec(entry);
        if (regexLiteral) {
            const pattern = new RegExp(regexLiteral[1], regexLiteral[2]);
            return (name) => pattern.test(name);
        }
        return (name) => name === entry;
    });
    const isIgnoredName = (name) => matchers.some((matcher) => matcher(name));
    return ({ inputs, attributes }) => inputs.some(({ name }) => isIgnoredName(name)) ||
        attributes.some(({ name }) => isIgnoredName(name));
}
return exports;
})();

// get-dom-elements
const module13 = (() => {
const exports = {};
exports.getDomElements = getDomElements;
const aria_query_1 = require("aria-query");
const nonAriaElements = [
    'slot',
    'rb',
    'template',
    'selectedcontent',
    // The Angular compiler has special handling for math and svg as namespaces. Their children have the namespace in the node name too.
    ':svg:svg',
    ':math:math',
];
let domElements = null;
function getDomElements() {
    return (domElements ?? (domElements = new Set([...aria_query_1.dom.keys(), ...nonAriaElements])));
}
return exports;
})();

// is-hidden-from-screen-reader
const module14 = (() => {
const exports = {};
exports.isHiddenFromScreenReader = isHiddenFromScreenReader;
const bundled_angular_compiler_1 = compiler;
const get_attribute_value_1 = module8;
const get_nearest_node_from_1 = module3;
/**
 * Whether an element content cannot be read by a screen reader. It can happen in the following situations:
 * - It has `display: none` or `visibility: hidden` style;
 * - It has `aria-hidden` or `hidden` attribute;
 * - It's an `<input type="hidden">`;
 * - One of its ancestors met one of the following situations above.
 */
function isHiddenFromScreenReader(node) {
    if ((0, get_nearest_node_from_1.getNearestNodeFrom)(node, isElementHiddenFromScreenReader) ||
        hasHiddenStaticStyles(node) ||
        hasHiddenStaticNgStyles(node) ||
        hasHiddenDynamicStylesWithLiteralValues(node) ||
        /**
         * We can't know if the element is hidden from screen reader if the value of `aria-hidden` or `hidden`
         * is set dynamically via an Angular property binding, so we just check for raw HTML truthiness here.
         */
        isHtmlTruthy(node, 'aria-hidden') ||
        isHtmlTruthy(node, 'hidden')) {
        return true;
    }
    if (node.name.toUpperCase() !== 'INPUT') {
        return false;
    }
    const typeAttributeValue = (0, get_attribute_value_1.getAttributeValue)(node, 'type');
    return (typeof typeAttributeValue === 'string' &&
        typeAttributeValue.toUpperCase() === 'HIDDEN');
}
/**
 * Whether an element has hidden static styles.
 * @example
 * ```html
 * <div style="display: none;"></div>
 * <div [style]="'visibility: hidden; color: red'"></div>
 * <div ngStyle="{ 'display': 'none' }"></div>
 * ```
 */
function hasHiddenStaticStyles(node) {
    const styleAttributeValue = (0, get_attribute_value_1.getAttributeValue)(node, 'style');
    if (typeof styleAttributeValue !== 'string') {
        return false;
    }
    const rawStyleAttributeValue = styleAttributeValue.replace(/[\s'"]/g, '');
    return (rawStyleAttributeValue.includes('display:none') ||
        rawStyleAttributeValue.includes('visibility:hidden'));
}
/**
 * Whether an element has hidden dynamic styles with literal values.
 * @example
 * ```html
 * <div [style.display]="'none'"></div>
 * <div [visibility.hidden]="true"></div>
 * ```
 */
function hasHiddenDynamicStylesWithLiteralValues(node) {
    return ((0, get_attribute_value_1.getAttributeValue)(node, 'style.display') === 'none' ||
        String((0, get_attribute_value_1.getAttributeValue)(node, 'style.display.none')) === 'true' ||
        (0, get_attribute_value_1.getAttributeValue)(node, 'style.visibility') === 'hidden' ||
        String((0, get_attribute_value_1.getAttributeValue)(node, 'style.visibility.hidden')) === 'true');
}
/**
 * Whether an element has `ngStyle` attribute containing `display: none` or `visibility: hidden`.
 * @example
 * ```html
 * <div [ngStyle]="{ 'display': 'none' }"></div>
 * <div [ngStyle]="{ 'visibility': 'hidden' }"></div>
 * ```
 */
function hasHiddenStaticNgStyles(node) {
    const ngStyleAttributeValue = (0, get_attribute_value_1.getAttributeValue)(node, 'ngStyle');
    return (ngStyleAttributeValue instanceof Map &&
        (ngStyleAttributeValue.get('display') === 'none' ||
            ngStyleAttributeValue.get('visibility') === 'hidden'));
}
/**
 * Whether an attribute is equals to empty string, `'true'` or `true`.
 * @example
 * ```html
 * <div hidden></div>
 * <div [hidden]="true"></div>
 * <div aria-hidden=""></div>
 * <div aria-hidden="true"></div>
 * ```
 */
function isHtmlTruthy(node, attributeName) {
    const attributeValue = (0, get_attribute_value_1.getAttributeValue)(node, attributeName);
    return attributeValue === '' || String(attributeValue) === 'true';
}
function isElementHiddenFromScreenReader(node) {
    return node instanceof bundled_angular_compiler_1.TmplAstElement && isHiddenFromScreenReader(node);
}
return exports;
})();

// attributes-comparator
const module16 = (() => {
const exports = {};
exports.attributesComparator = attributesComparator;
const get_attribute_value_1 = module8;
function attributesComparator(ariaRoleRelationConceptAttributes, node) {
    const attributesInputs = [...node.attributes, ...node.inputs];
    return ariaRoleRelationConceptAttributes.every((ariaRoleRelationConceptAttribute) => attributesInputs.some(({ name }) => {
        if (node.name === 'a' && name === 'routerLink') {
            return true;
        }
        if (ariaRoleRelationConceptAttribute.name !== name) {
            return false;
        }
        return (!ariaRoleRelationConceptAttribute.value ||
            ariaRoleRelationConceptAttribute.value ===
                (0, get_attribute_value_1.getAttributeValue)(node, ariaRoleRelationConceptAttribute.name));
    }));
}
return exports;
})();

// get-interactive-element-ax-object-schemas
const module17 = (() => {
const exports = {};
exports.getInteractiveElementAXObjectSchemas = getInteractiveElementAXObjectSchemas;
let interactiveElementAXObjectSchemas = null;
// This function follows the lazy initialization pattern.
// Since this is a top-level module (it will be included via `require`), we do not need to
// initialize the `interactiveElementAXObjectSchemas` until the function is called
// for the first time, so we will not take up the memory.
function getInteractiveElementAXObjectSchemas() {
    if (interactiveElementAXObjectSchemas === null) {
        // This package doesn't have type definitions.
        const { AXObjects, elementAXObjects } = require('axobject-query');
        // This set will contain all possible roles in ARIA, which are
        // type of `structure` or `window` (since we filter out `widget` type).
        const interactiveAXObjects = new Set(Array.from(AXObjects.keys()).filter((name) => AXObjects.get(name).type === 'widget'));
        // This will contain all schemas that are related to ARIA roles
        // listed in the above set `interactiveAXObjects`.
        interactiveElementAXObjectSchemas = [...elementAXObjects.entries()].reduce((accumulator, [elementSchema, AXObjectSet]) => {
            return accumulator.concat([...AXObjectSet].every((role) => interactiveAXObjects.has(role))
                ? // summary element should not have required attributes
                    elementSchema.name === 'summary'
                        ? { ...elementSchema, attributes: [] }
                        : elementSchema
                : []);
        }, []);
    }
    return interactiveElementAXObjectSchemas;
}
return exports;
})();

// get-interactive-element-role-schemas
const module18 = (() => {
const exports = {};
exports.getInteractiveElementRoleSchemas = getInteractiveElementRoleSchemas;
const aria_query_1 = require("aria-query");
let interactiveElementRoleSchemas = null;
// This function follows the lazy initialization pattern.
// Since this is a top-level module (it will be included via `require`), we do not need to
// initialize the `interactiveElementRoleSchemas` until the function is called
// for the first time, so we will not take up the memory.
function getInteractiveElementRoleSchemas() {
    if (interactiveElementRoleSchemas === null) {
        const roleKeys = [...aria_query_1.roles.keys()];
        const elementRoleEntries = [...aria_query_1.elementRoles.entries()];
        // This set will contain all possible values for the `role` attribute,
        // e.g. `button`, `navigation` or `presentation`.
        const interactiveRoles = new Set(roleKeys
            .filter((name) => {
            const role = aria_query_1.roles.get(name);
            return (role &&
                !role.abstract &&
                // The `progressbar` is descended from `widget`, but in practice, its
                // value is always `readonly`, so we treat it as a non-interactive role.
                name !== 'progressbar' &&
                role.superClass.some((classes) => classes.includes('widget')));
        })
            .concat(
        // 'toolbar' does not descend from widget, but it does support
        // aria-activedescendant, thus in practice we treat it as a widget.
        'toolbar'));
        interactiveElementRoleSchemas = elementRoleEntries.reduce((accumulator, [elementSchema, roleSet]) => {
            return accumulator.concat([...roleSet].every((role) => interactiveRoles.has(role))
                ? elementSchema
                : []);
        }, []);
    }
    return interactiveElementRoleSchemas;
}
return exports;
})();

// get-non-interactive-element-role-schemas
const module19 = (() => {
const exports = {};
exports.getNonInteractiveElementRoleSchemas = getNonInteractiveElementRoleSchemas;
exports.getNonInteractiveRoles = getNonInteractiveRoles;
const aria_query_1 = require("aria-query");
let nonInteractiveElementRoleSchemas = null;
let nonInteractiveRoles = null;
// These functions follow the lazy initialization pattern.
// Since this is a top-level module (it will be included via `require`),
// we do not need to initialize the `nonInteractiveElementRoleSchemas` or
// `nonInteractiveRoles` until the functions are called for the first time,
// so we will not take up the memory.
function getNonInteractiveElementRoleSchemas() {
    if (nonInteractiveElementRoleSchemas === null) {
        const elementRoleEntries = [...aria_query_1.elementRoles.entries()];
        nonInteractiveElementRoleSchemas = elementRoleEntries.reduce((accumulator, [elementSchema, roleSet]) => {
            return accumulator.concat([...roleSet].every((role) => getNonInteractiveRoles().has(role))
                ? elementSchema
                : []);
        }, []);
    }
    return nonInteractiveElementRoleSchemas;
}
function getNonInteractiveRoles() {
    if (nonInteractiveRoles === null) {
        const roleKeys = [...aria_query_1.roles.keys()];
        nonInteractiveRoles = new Set(roleKeys
            .filter((name) => {
            const role = aria_query_1.roles.get(name);
            return (role &&
                !role.abstract &&
                // 'toolbar' does not descend from widget, but it does support
                // aria-activedescendant, thus in practice we treat it as a widget.
                name !== 'toolbar' &&
                !role.superClass.some((classes) => classes.includes('widget')));
        })
            .concat(
        // The `progressbar` is descended from `widget`, but in practice, its
        // value is always `readonly`, so we treat it as a non-interactive role.
        'progressbar'));
    }
    return nonInteractiveRoles;
}
return exports;
})();

// index
const module15 = (() => {
const exports = {};
exports.isInherentlyInteractiveElement = isInherentlyInteractiveElement;
exports.isNonInteractiveRole = isNonInteractiveRole;
const attributes_comparator_1 = module16;
const get_attribute_value_1 = module8;
const get_dom_elements_1 = module13;
const get_interactive_element_ax_object_schemas_1 = module17;
const get_interactive_element_role_schemas_1 = module18;
const get_non_interactive_element_role_schemas_1 = module19;
function checkIsInteractiveElement(node) {
    function elementSchemaMatcher({ attributes, name }) {
        return (node.name.toLowerCase() === name &&
            (0, attributes_comparator_1.attributesComparator)(attributes ?? [], node));
    }
    // Check in elementRoles for inherent interactive role associations for
    // this element.
    const isInherentInteractiveElement = (0, get_interactive_element_role_schemas_1.getInteractiveElementRoleSchemas)().some(elementSchemaMatcher);
    if (isInherentInteractiveElement) {
        return true;
    }
    // Check in elementRoles for inherent non-interactive role associations for
    // this element.
    const isInherentNonInteractiveElement = (0, get_non_interactive_element_role_schemas_1.getNonInteractiveElementRoleSchemas)().some(elementSchemaMatcher);
    if (isInherentNonInteractiveElement) {
        return false;
    }
    // Check in elementAXObjects for AX Tree associations for this element.
    return (0, get_interactive_element_ax_object_schemas_1.getInteractiveElementAXObjectSchemas)().some(elementSchemaMatcher);
}
function checkIsNonInteractiveRole(node) {
    return (0, get_non_interactive_element_role_schemas_1.getNonInteractiveRoles)().has((0, get_attribute_value_1.getAttributeValue)(node, 'role'));
}
/**
 * Returns boolean indicating whether the given element is
 * interactive on the DOM or not. Usually used when an element
 * has a dynamic handler on it and we need to discern whether or not
 * it's intention is to be interacted with on the DOM.
 */
function isInherentlyInteractiveElement(node) {
    return ((0, get_dom_elements_1.getDomElements)().has(node.name.toLowerCase()) &&
        checkIsInteractiveElement(node));
}
function isNonInteractiveRole(node) {
    return checkIsNonInteractiveRole(node);
}
return exports;
})();

// is-presentation-role
const module20 = (() => {
const exports = {};
exports.isPresentationRole = isPresentationRole;
const get_attribute_value_1 = module8;
const presentationRoles = new Set([
    'none',
    'presentation',
]);
function isPresentationRole(node) {
    const roleAttributeValue = (0, get_attribute_value_1.getAttributeValue)(node, 'role');
    return (typeof roleAttributeValue === 'string' &&
        presentationRoles.has(roleAttributeValue));
}
return exports;
})();

// click-events-have-key-events
const module11 = (() => {
const exports = {};
const has_ignored_directive_1 = module12;
const get_dom_elements_1 = module13;
const is_hidden_from_screen_reader_1 = module14;
const is_interactive_element_1 = module15;
const is_presentation_role_1 = module20;
const get_attribute_value_1 = module8;
exports.RULE_NAME = 'click-events-have-key-events';
const DEFAULT_OPTIONS = {
    ignoreWithDirectives: [],
    requireKeyCode: false,
    allowedKeyCodes: [],
};
const KEY_EVENTS = ['keyup', 'keydown', 'keypress'];
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            clickEventsHaveKeyEvents: 'click must be accompanied by either keyup, keydown or keypress event for accessibility.',
            clickEventsHaveKeyCode: 'click must be accompanied by a keyup, keydown or keypress event that specifies a key (e.g. `(keydown.enter)`) for accessibility.',
            clickEventsHaveAllowedKeyCode: 'click must be accompanied by a keyup, keydown or keypress event for one of the allowed keys ({{allowedKeyCodes}}) for accessibility.',
        },
        defaultOptions: [DEFAULT_OPTIONS],
    },
    create(context, [{ ignoreWithDirectives, requireKeyCode, allowedKeyCodes }]) {
        const normalizedAllowedKeyCodes = (allowedKeyCodes ?? []).map((keyCode) => keyCode.toLowerCase());
        const hasIgnoredDirective = (0, has_ignored_directive_1.createIgnoredDirectiveMatcher)(ignoreWithDirectives);
        return {
            Element(node) {
                if (!(0, get_dom_elements_1.getDomElements)().has(node.name.toLowerCase())) {
                    return;
                }
                if (hasIgnoredDirective(node) ||
                    (0, is_presentation_role_1.isPresentationRole)(node) ||
                    (0, is_hidden_from_screen_reader_1.isHiddenFromScreenReader)(node) ||
                    (0, is_interactive_element_1.isInherentlyInteractiveElement)(node)) {
                    return;
                }
                // The final case that should be ignored is element which is not inherently interactive, but which has an interactive role.
                // TODO: extend utils with this check (and make it include all interactive roles)
                const role = (0, get_attribute_value_1.getAttributeValue)(node, 'role');
                if (role === 'button') {
                    return;
                }
                let hasClick = false, hasKeyEvent = false, hasSatisfyingKeyEvent = false;
                for (const output of node.outputs) {
                    hasClick = hasClick || output.name === 'click';
                    if (!isKeyEvent(output)) {
                        continue;
                    }
                    hasKeyEvent = true;
                    const keyCode = getKeyCode(output);
                    if (normalizedAllowedKeyCodes.length > 0) {
                        hasSatisfyingKeyEvent =
                            hasSatisfyingKeyEvent ||
                                (keyCode !== undefined &&
                                    normalizedAllowedKeyCodes.includes(keyCode));
                    }
                    else if (requireKeyCode) {
                        hasSatisfyingKeyEvent =
                            hasSatisfyingKeyEvent || keyCode !== undefined;
                    }
                    else {
                        hasSatisfyingKeyEvent = true;
                    }
                }
                if (!hasClick || hasSatisfyingKeyEvent) {
                    return;
                }
                const parserServices = context.services;
                const loc = parserServices.convertNodeSourceSpanToLoc(node.sourceSpan);
                if (!hasKeyEvent) {
                    context.report({
                        loc,
                        messageId: 'clickEventsHaveKeyEvents',
                    });
                }
                else if (normalizedAllowedKeyCodes.length > 0) {
                    context.report({
                        loc,
                        messageId: 'clickEventsHaveAllowedKeyCode',
                        data: { allowedKeyCodes: normalizedAllowedKeyCodes.join(', ') },
                    });
                }
                else {
                    context.report({
                        loc,
                        messageId: 'clickEventsHaveKeyCode',
                    });
                }
            },
        };
    },
});
function isKeyEvent({ name }) {
    return KEY_EVENTS.some((keyEvent) => name === keyEvent || name.startsWith(`${keyEvent}.`));
}
/**
 * Returns the key targeted by a key pseudo-event, e.g. `enter` for
 * `(keydown.shift.enter)`, or `undefined` for a bare `(keydown)`.
 */
function getKeyCode({ name }) {
    const segments = name.split('.');
    if (segments.length < 2) {
        return undefined;
    }
    const keyCode = segments[segments.length - 1].toLowerCase();
    return keyCode.length > 0 ? keyCode : undefined;
}
return exports;
})();

// elements-content
const module21 = (() => {
const exports = {};
const is_hidden_from_screen_reader_1 = module14;
exports.RULE_NAME = 'elements-content';
const DEFAULT_SAFELIST_ATTRIBUTES = [
    'aria-label',
    'innerHtml',
    'innerHTML',
    'innerText',
    'outerHTML',
    'textContent',
    'title',
];
const DEFAULT_OPTIONS = {
    allowList: DEFAULT_SAFELIST_ATTRIBUTES,
};
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            elementsContent: '<{{element}}> should have content',
        },
        defaultOptions: [DEFAULT_OPTIONS],
    },
    create(context, [{ allowList }]) {
        const parserServices = context.services;
        return {
            'Element[name=/^(a|button|h1|h2|h3|h4|h5|h6)$/i][children.length=0]'(node) {
                if ((0, is_hidden_from_screen_reader_1.isHiddenFromScreenReader)(node))
                    return;
                const { attributes, inputs, name: element, sourceSpan } = node;
                const safelistAttributes = new Set([
                    ...DEFAULT_SAFELIST_ATTRIBUTES,
                    ...(allowList ?? []),
                ]);
                const hasAttributeSafelisted = [...attributes, ...inputs]
                    .map(({ name }) => name)
                    .some((inputName) => safelistAttributes.has(inputName));
                if (hasAttributeSafelisted)
                    return;
                const loc = parserServices.convertNodeSourceSpanToLoc(sourceSpan);
                context.report({
                    loc,
                    messageId: 'elementsContent',
                    data: { element },
                });
            },
        };
    },
});
return exports;
})();

// is-content-editable
const module23 = (() => {
const exports = {};
exports.isContentEditable = isContentEditable;
const get_original_attribute_name_1 = module10;
const get_attribute_value_1 = module8;
function isContentEditable(node) {
    const attributesInputs = [...node.attributes, ...node.inputs];
    const contentEditableAttr = attributesInputs.find((attr) => (0, get_original_attribute_name_1.getOriginalAttributeName)(attr) === 'contenteditable');
    const contentEditableValue = (0, get_attribute_value_1.getAttributeValue)(node, 'contenteditable');
    return (!!contentEditableAttr &&
        (contentEditableValue === '' ||
            String(contentEditableValue).toLowerCase() === 'true'));
}
return exports;
})();

// is-disabled-element
const module24 = (() => {
const exports = {};
exports.isDisabledElement = isDisabledElement;
const get_original_attribute_name_1 = module10;
const get_attribute_value_1 = module8;
function isDisabledElement(node) {
    const attributesInputs = [...node.attributes, ...node.inputs];
    const disabledAttr = attributesInputs.find((attr) => (0, get_original_attribute_name_1.getOriginalAttributeName)(attr) === 'disabled');
    const disabledValue = (0, get_attribute_value_1.getAttributeValue)(node, 'disabled');
    const isHTML5Disabled = disabledAttr && disabledValue !== undefined;
    if (isHTML5Disabled) {
        return true;
    }
    const isAriaDisabled = String((0, get_attribute_value_1.getAttributeValue)(node, 'aria-disabled')).toLowerCase() === 'true';
    if (isAriaDisabled) {
        return true;
    }
    return false;
}
return exports;
})();

// interactive-supports-focus
const module22 = (() => {
const exports = {};
const get_dom_elements_1 = module13;
const is_hidden_from_screen_reader_1 = module14;
const is_interactive_element_1 = module15;
const is_content_editable_1 = module23;
const is_disabled_element_1 = module24;
const is_presentation_role_1 = module20;
exports.RULE_NAME = 'interactive-supports-focus';
const DEFAULT_ALLOW_LIST = ['form'];
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            interactiveSupportsFocus: 'Elements with interaction handlers must be focusable.',
        },
        defaultOptions: [{ allowList: DEFAULT_ALLOW_LIST }],
    },
    create(context, [{ allowList }]) {
        return {
            Element(node) {
                const elementType = node.name.toLowerCase();
                if (!(0, get_dom_elements_1.getDomElements)().has(elementType)) {
                    return;
                }
                const interactiveOutput = node.outputs.find((output) => output.name === 'click' ||
                    output.name.startsWith('keyup') ||
                    output.name.startsWith('keydown') ||
                    output.name.startsWith('keypress'));
                if (isElementInAllowList(elementType, allowList))
                    return;
                if (!interactiveOutput ||
                    (0, is_disabled_element_1.isDisabledElement)(node) ||
                    (0, is_hidden_from_screen_reader_1.isHiddenFromScreenReader)(node) ||
                    (0, is_presentation_role_1.isPresentationRole)(node)) {
                    // Presentation is an intentional signal from the author
                    // that this element is not meant to be perceivable.
                    // For example, a click screen overlay to close a dialog.
                    return;
                }
                const tabIndex = [...node.attributes, ...node.inputs].find((attr) => attr.name === 'tabindex');
                if (interactiveOutput &&
                    !tabIndex &&
                    !(0, is_interactive_element_1.isInherentlyInteractiveElement)(node) &&
                    !(0, is_interactive_element_1.isNonInteractiveRole)(node) &&
                    !(0, is_content_editable_1.isContentEditable)(node)) {
                    const parserServices = context.services;
                    const loc = parserServices.convertNodeSourceSpanToLoc(node.sourceSpan);
                    const messageId = 'interactiveSupportsFocus';
                    context.report({
                        loc,
                        messageId,
                    });
                }
            },
        };
    },
});
function isElementInAllowList(elementType, allowList) {
    return (allowList && allowList.length > 0 && allowList.indexOf(elementType) > -1);
}
return exports;
})();

// is-child-node-of
const module26 = (() => {
const exports = {};
exports.isChildNodeOf = isChildNodeOf;
const bundled_angular_compiler_1 = compiler;
function isChildNodeOf(ast, childNodeName) {
    function traverseChildNodes({ children }) {
        return children.some((child) => child instanceof bundled_angular_compiler_1.TmplAstElement &&
            (child.name === childNodeName || traverseChildNodes(child)));
    }
    return traverseChildNodes(ast);
}
return exports;
})();

// label-has-associated-control
const module25 = (() => {
const exports = {};
const is_child_node_of_1 = module26;
exports.RULE_NAME = 'label-has-associated-control';
const DEFAULT_CONTROL_COMPONENTS = [
    'input',
    'meter',
    'output',
    'progress',
    'select',
    'textarea',
];
const DEFAULT_LABEL_COMPONENTS = [
    { inputs: ['for', 'htmlFor'], selector: 'label' },
];
const DEFAULT_OPTIONS = {
    controlComponents: DEFAULT_CONTROL_COMPONENTS,
    labelComponents: DEFAULT_LABEL_COMPONENTS,
    checkIds: false,
};
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            labelHasAssociatedControl: 'A label component must be associated with a form element',
        },
        defaultOptions: [DEFAULT_OPTIONS],
    },
    create(context, [{ checkIds, controlComponents, labelComponents }]) {
        const parserServices = context.services;
        const allControlComponents = new Set([
            ...DEFAULT_CONTROL_COMPONENTS,
            ...(controlComponents ?? []),
        ]);
        const labelMap = new Map(DEFAULT_LABEL_COMPONENTS.map((comp) => [comp.selector, comp]));
        // Add custom components, overriding defaults with same selector
        if (labelComponents) {
            labelComponents.forEach((comp) => labelMap.set(comp.selector, comp));
        }
        const allLabelComponents = Array.from(labelMap.values());
        let inputItems = [];
        let labelItems = [];
        return {
            [`Element`](node) {
                const tagName = node.name.toLowerCase();
                if (allControlComponents.has(tagName)) {
                    inputItems.push(node);
                }
                const element = allLabelComponents.find(({ selector }) => selector === tagName);
                if (element) {
                    labelItems.push(node);
                }
            },
            onCodePathEnd() {
                for (const node of labelItems) {
                    const element = allLabelComponents.find(({ selector }) => selector === node.name.toLowerCase());
                    if (!element)
                        continue;
                    const attributesInputs = new Map([...node.attributes, ...node.inputs].map(({ name, value }) => [
                        name,
                        value,
                    ]));
                    const inputValues = (element.inputs?.map((input) => attributesInputs.get(input)) ?? []).filter(filterUndefined);
                    let hasFor = inputValues.length > 0;
                    if (hasFor && checkIds) {
                        const value = inputValues[0];
                        hasFor = hasControlComponentWithId(inputItems, value);
                    }
                    if (hasFor || hasControlComponentIn(allControlComponents, node)) {
                        continue;
                    }
                    const loc = parserServices.convertNodeSourceSpanToLoc(node.sourceSpan);
                    context.report({
                        loc,
                        messageId: 'labelHasAssociatedControl',
                    });
                }
                inputItems = [];
                labelItems = [];
            },
        };
    },
});
function hasControlComponentIn(controlComponents, element) {
    return Boolean([...controlComponents].some((controlComponent) => (0, is_child_node_of_1.isChildNodeOf)(element, controlComponent)));
}
function hasControlComponentWithId(controlComponents, id) {
    return Boolean([...controlComponents].some((node) => {
        return !![...node.attributes, ...node.inputs].find((input) => input.name === 'id' && input.value === id);
    }));
}
function filterUndefined(value) {
    return value !== undefined && value !== null;
}
return exports;
})();

// to-pattern
const module28 = (() => {
const exports = {};
exports.toPattern = toPattern;
function toPattern(value) {
    return RegExp(`^(${value.join('|')})$`);
}
return exports;
})();

// mouse-events-have-key-events
const module27 = (() => {
const exports = {};
const get_dom_elements_1 = module13;
const to_pattern_1 = module28;
exports.RULE_NAME = 'mouse-events-have-key-events';
const STYLE_GUIDE_LINK = 'https://www.w3.org/WAI/WCAG21/Understanding/keyboard';
var KeyEvents;
(function (KeyEvents) {
    KeyEvents["Blur"] = "blur";
    KeyEvents["Focus"] = "focus";
})(KeyEvents || (KeyEvents = {}));
var MouseEvents;
(function (MouseEvents) {
    MouseEvents["MouseOut"] = "mouseout";
    MouseEvents["MouseOver"] = "mouseover";
})(MouseEvents || (MouseEvents = {}));
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            mouseEventsHaveKeyEvents: `\`{{mouseEvent}}\` must be accompanied by \`{{keyEvent}}\` for accessibility (${STYLE_GUIDE_LINK})`,
        },
        defaultOptions: [],
    },
    create(context) {
        const parserServices = context.services;
        const domElementsPattern = (0, to_pattern_1.toPattern)([...(0, get_dom_elements_1.getDomElements)()]);
        const eventPairs = [
            [KeyEvents.Blur, MouseEvents.MouseOut],
            [KeyEvents.Focus, MouseEvents.MouseOver],
        ];
        return eventPairs.reduce((accumulator, [keyEvent, mouseEvent]) => ({
            ...accumulator,
            [`Element[name=${domElementsPattern}]:has(BoundEvent[name='${mouseEvent}']):not(:has(BoundEvent[name='${keyEvent}']))`]({ sourceSpan, }) {
                const loc = parserServices.convertNodeSourceSpanToLoc(sourceSpan);
                context.report({
                    loc,
                    messageId: 'mouseEventsHaveKeyEvents',
                    data: { keyEvent, mouseEvent },
                });
            },
        }), {});
    },
});
return exports;
})();

// no-autofocus
const module29 = (() => {
const exports = {};
const get_dom_elements_1 = module13;
const to_pattern_1 = module28;
exports.RULE_NAME = 'no-autofocus';
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            noAutofocus: 'The `autofocus` attribute should not be used, as it reduces usability and accessibility for users',
        },
        defaultOptions: [],
    },
    create(context) {
        const parserServices = context.services;
        const elementNamePattern = (0, to_pattern_1.toPattern)([...(0, get_dom_elements_1.getDomElements)()]);
        return {
            [`Element[name=${elementNamePattern}] > :matches(BoundAttribute, TextAttribute)[name="autofocus"]`](node) {
                // Allow autofocus on dialog elements and their descendants
                // per MDN accessibility guidelines:
                // https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/dialog
                if (isInDialogElement(node)) {
                    return;
                }
                const loc = parserServices.convertNodeSourceSpanToLoc(node.sourceSpan);
                context.report({
                    loc,
                    messageId: 'noAutofocus',
                    fix: (fixer) => fixer.removeRange([
                        node.sourceSpan.start.offset - 1,
                        node.sourceSpan.end.offset,
                    ]),
                });
            },
        };
    },
});
function isInDialogElement(attribute) {
    let current = attribute.parent;
    while (current) {
        if (current.name?.toLowerCase() === 'dialog') {
            return true;
        }
        current = current.parent;
    }
    return false;
}
return exports;
})();

// no-distracting-elements
const module30 = (() => {
const exports = {};
exports.RULE_NAME = 'no-distracting-elements';
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            noDistractingElements: 'Do not use <{{element}}> elements as they can create visual accessibility issues and are deprecated',
        },
        defaultOptions: [],
    },
    create(context) {
        const parserServices = context.services;
        return {
            'Element[name=/^(blink|marquee)$/i]'({ name: element, sourceSpan, }) {
                const loc = parserServices.convertNodeSourceSpanToLoc(sourceSpan);
                context.report({
                    loc,
                    messageId: 'noDistractingElements',
                    data: { element },
                    fix: (fixer) => fixer.removeRange([sourceSpan.start.offset, sourceSpan.end.offset]),
                });
            },
        };
    },
});
return exports;
})();

// is-semantic-role-element
const module32 = (() => {
const exports = {};
exports.isSemanticRoleElement = isSemanticRoleElement;
// The axobject-query package doesn't have type definitions, but this is what we're using from it here
let axElements = null;
let axRoles = null;
// This function follows the lazy initialization pattern.
// Since this is a top-level module (it will be included via `require`), we do not need to
// initialize the `nonInteractiveElementRoleSchemas` until the function is called
// for the first time, so we will not take up the memory.
function isSemanticRoleElement(element, role, elementAttributes) {
    if (axElements === null || axRoles === null) {
        const { AXObjectRoles, elementAXObjects } = require('axobject-query');
        axElements = elementAXObjects;
        axRoles = AXObjectRoles;
    }
    // elementAXObjects: HTML elements are mapped to their related AXConcepts concepts
    return Array.from(axElements?.keys() ?? []).some((htmlElement) => htmlElement.name === element &&
        (htmlElement.attributes ?? []).every((htmlElemAttr) =>
        // match every axElement html attributes to given elementAttributes
        elementAttributes.find((elemAttr) => htmlElemAttr.name === elemAttr.name &&
            htmlElemAttr.value === elemAttr.value)) &&
        // aria- properties are covered by the element's semantic role
        axElements?.get(htmlElement)?.find((roleName) =>
        // AXObjectRoles: AXObjects are mapped to their related ARIA concepts
        axRoles
            ?.get(roleName)
            ?.find((semanticRole) => semanticRole.name === role)));
}
return exports;
})();

// role-has-required-aria
const module31 = (() => {
const exports = {};
const aria_query_1 = require("aria-query");

const get_dom_elements_1 = module13;
const to_pattern_1 = module28;
const is_semantic_role_element_1 = module32;
exports.RULE_NAME = 'role-has-required-aria';
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            roleHasRequiredAria: 'The {{element}} with role="{{role}}" does not have required ARIA properties: {{missingProps}}',
            suggestRemoveRole: 'Remove role `{{role}}`',
        },
        defaultOptions: [],
    },
    create(context) {
        const parserServices = context.services;
        const domElements = [...(0, get_dom_elements_1.getDomElements)()];
        const uppercaseDomElements = domElements.map((element) => element.toUpperCase());
        const elementNamePattern = (0, to_pattern_1.toPattern)([
            ...domElements,
            ...uppercaseDomElements,
        ]);
        return {
            [`Element[name=${elementNamePattern}] > TextAttribute[name='role']`](node) {
                const { value: role, sourceSpan } = node;
                const { attributes, inputs, name: element } = node.parent;
                const props = [...attributes, ...inputs];
                const roleDef = aria_query_1.roles.get(role);
                const requiredProps = Object.keys(roleDef?.requiredProps || {});
                if (!requiredProps.length)
                    return;
                if ((0, is_semantic_role_element_1.isSemanticRoleElement)(element, role, props))
                    return;
                const missingProps = requiredProps
                    .filter((requiredProp) => !props.find((prop) => prop.name === requiredProp))
                    .join(', ');
                if (missingProps) {
                    const loc = parserServices.convertNodeSourceSpanToLoc(sourceSpan);
                    context.report({
                        loc,
                        messageId: 'roleHasRequiredAria',
                        data: {
                            element,
                            role,
                            missingProps,
                        },
                        suggest: [
                            {
                                messageId: 'suggestRemoveRole',
                                data: {
                                    element,
                                    role,
                                    missingProps,
                                },
                                fix: (fixer) => fixer.removeRange([
                                    sourceSpan?.start.offset - 1,
                                    sourceSpan?.end.offset,
                                ]),
                            },
                        ],
                    });
                }
            },
        };
    },
});
return exports;
})();

// table-scope
const module33 = (() => {
const exports = {};
const get_dom_elements_1 = module13;
const to_pattern_1 = module28;
exports.RULE_NAME = 'table-scope';
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            tableScope: 'The `scope` attribute should only be on the `<th>` element',
        },
        defaultOptions: [],
    },
    create(context) {
        const parserServices = context.services;
        const domElements = [...(0, get_dom_elements_1.getDomElements)()].filter((domElement) => domElement !== 'th');
        const uppercaseDomElements = domElements.map((element) => element.toUpperCase());
        const domElementsPattern = (0, to_pattern_1.toPattern)([
            ...domElements,
            ...uppercaseDomElements,
        ]);
        return {
            [`Element[name=${domElementsPattern}] > :matches(BoundAttribute, TextAttribute)[name='scope']`]({ sourceSpan, }) {
                const loc = parserServices.convertNodeSourceSpanToLoc(sourceSpan);
                context.report({
                    loc,
                    messageId: 'tableScope',
                    fix: (fixer) => fixer.removeRange([
                        sourceSpan.start.offset - 1,
                        sourceSpan.end.offset,
                    ]),
                });
            },
        };
    },
});
return exports;
})();

// valid-aria
const module34 = (() => {
const exports = {};
const bundled_angular_compiler_1 = compiler;

const aria_query_1 = require("aria-query");

const get_dom_elements_1 = module13;
const to_pattern_1 = module28;
exports.RULE_NAME = 'valid-aria';
exports.default = ({
    name: exports.RULE_NAME,
    meta: {
        messages: {
            validAria: 'The `{{attribute}}` is an invalid ARIA attribute',
            validAriaValue: 'The `{{attribute}}` has an invalid value. Check the valid values at https://raw.githack.com/w3c/aria/stable/#roles',
            suggestRemoveInvalidAria: 'Remove attribute `{{attribute}}`',
        },
        defaultOptions: [],
    },
    create(context) {
        const parserServices = context.services;
        const domElements = [...(0, get_dom_elements_1.getDomElements)()];
        const uppercaseDomElements = domElements.map((element) => element.toUpperCase());
        const elementNamePattern = (0, to_pattern_1.toPattern)([
            ...domElements,
            ...uppercaseDomElements,
        ]);
        return {
            [`Element[name=${elementNamePattern}] > :matches(BoundAttribute, TextAttribute)[name=/^aria-.+/]`](node) {
                const { name: attribute, sourceSpan } = node;
                const ariaPropertyDefinition = aria_query_1.aria.get(attribute);
                const loc = parserServices.convertNodeSourceSpanToLoc(sourceSpan);
                if (!ariaPropertyDefinition) {
                    context.report({
                        loc,
                        messageId: 'validAria',
                        data: { attribute },
                        suggest: [
                            {
                                messageId: 'suggestRemoveInvalidAria',
                                data: { attribute },
                                fix: (fixer) => fixer.removeRange([
                                    sourceSpan.start.offset - 1,
                                    sourceSpan.end.offset,
                                ]),
                            },
                        ],
                    });
                    return;
                }
                const ast = extractASTFrom(node);
                if (canIgnoreNode(ast) ||
                    isValidAriaPropertyValue(ariaPropertyDefinition, ast.value)) {
                    return;
                }
                context.report({
                    loc,
                    messageId: 'validAriaValue',
                    data: { attribute },
                });
            },
        };
    },
});
function isLiteralCollection(ast) {
    return ast instanceof bundled_angular_compiler_1.LiteralArray || ast instanceof bundled_angular_compiler_1.LiteralMap;
}
function isPrimitive(ast) {
    return ast instanceof bundled_angular_compiler_1.LiteralPrimitive || ast instanceof bundled_angular_compiler_1.TmplAstTextAttribute;
}
function canIgnoreNode(ast) {
    return !isLiteralCollection(ast) && !isPrimitive(ast);
}
function extractASTFrom(attribute) {
    return attribute instanceof bundled_angular_compiler_1.TmplAstBoundAttribute &&
        attribute.value instanceof bundled_angular_compiler_1.ASTWithSource
        ? attribute.value.ast
        : attribute;
}
function isBooleanLike(value) {
    return typeof value === 'boolean' || value === 'false' || value === 'true';
}
function isInteger(value) {
    return (!Number.isNaN(value) &&
        parseInt(Number(value)) == value &&
        !Number.isNaN(parseInt(value, 10)));
}
function isNumeric(value) {
    return (!Number.isNaN(Number.parseFloat(value)) &&
        Number.isFinite(Number(value)));
}
function isNil(value) {
    return value == null;
}
function isString(value) {
    return typeof value == 'string';
}
function isMixed(value) {
    return isString(value) && value === 'mixed';
}
function isTristate(value) {
    return isMixed(value) || isBooleanLike(value) || isNil(value);
}
function isValidAriaPropertyValue({ allowundefined, type, values }, attributeValue) {
    if (allowundefined && isNil(attributeValue))
        return true;
    switch (type) {
        case 'boolean':
            return isBooleanLike(attributeValue);
        case 'tristate':
            return isTristate(attributeValue);
        case 'id':
        case 'idlist':
            return true;
        case 'integer':
            return isInteger(attributeValue);
        case 'number':
            return isNumeric(attributeValue);
        case 'string':
            return isString(attributeValue);
        case 'token': {
            const parsedAttributeValue = isBooleanLike(attributeValue)
                ? JSON.parse(attributeValue)
                : attributeValue;
            return Boolean(values?.includes(parsedAttributeValue));
        }
        case 'tokenlist': {
            // A token list is whitespace-separated, so each token is looked up on its own.
            if (!isString(attributeValue))
                return false;
            const tokens = attributeValue.trim().split(/\s+/);
            return tokens.every((token) => Boolean(values?.includes(token)));
        }
    }
}
return exports;
})();
export const rules = [module1.default, module2.default, module5.default, module6.default, module7.default, module11.default, module21.default, module22.default, module25.default, module27.default, module29.default, module30.default, module31.default, module33.default, module34.default];
