/// <reference types="tree-sitter-cli/dsl" />

// tree-sitter generate && tree-sitter test
export default grammar({
  name: "muke",

  rules: {
    source_file: $ => optional($._expression),

    _expression: $ => choice(
      $.sequence,
      $.seq_list, // TODO: grammar tests for this
      $.instrument, // TODO: grammar tests for this
      $.sequence_application, // TODO: grammar tests for this
    ),

    sequence: $ => seq('|', repeat(seq($.bar, token.immediate('|')))),
    bar: $ => repeat1($._beat),
    _beat: $ => choice($.hit, $.pause),
    hit: _ => choice(token.immediate(/[\p{Ll}\p{Nd}]/u)),
    pause: _ => token.immediate(' '),
    seq_list: $ => seq('Seq', '{', repeat(seq($._expression, ',')), '}'),

    instrument: _ => 'kit',

    sequence_application: $ => prec.left(1, seq($._expression, '!', $._expression)),
  }
});
