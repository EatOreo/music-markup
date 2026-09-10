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
    hit: _ => choice(token.immediate(/[\p{Ll}\p{Nd}]/u)),
    pause: _ => token.immediate(' '),
  }
});
