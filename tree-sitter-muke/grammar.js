/// <reference types="tree-sitter-cli/dsl" />

// tree-sitter generate && tree-sitter test
export default grammar({
  name: "muke",

  rules: {
    source_file: $ => optional($._expression),

    _expression: $ => choice($.sequence),

    sequence: $ => seq('|', repeat(seq($.bar, token.immediate('|')))),
    bar: $ => repeat1($._beat),
    _beat: $ => choice($.hit, $.pause),
    hit: _ => choice(token.immediate('k'), token.immediate('s'), token.immediate('h')),
    pause: _ => token.immediate(' '),
  }
});
