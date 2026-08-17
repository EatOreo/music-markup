/**
 * @file music markup
 * @author Lukas
 * @license MIT
 */

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

export default grammar({
  name: "muke",

  rules: {
    source_file: $ => optional($._expression),

    _expression: $ => choice($.sequence),

    sequence: $ => seq('|', repeat(seq($.bar, token.immediate('|')))),
    bar: $ => seq($._beat, $._beat, $._beat, $._beat),
    _beat: $ => choice($.hit, $.pause),
    hit: _ => token.immediate('x'),
    pause: _ => token.immediate(' '),
  }
});
