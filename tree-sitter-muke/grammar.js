/// <reference types="tree-sitter-cli/dsl" />

// tree-sitter generate && tree-sitter test
export default grammar({
  name: "muke",

  rules: {
    source_file: $ => optional($._expression),

    _expression: $ => choice(
      $.sequence,
      $.seq_mix, // TODO: grammar tests for this
      $.instrument, // TODO: grammar tests for this
      $.sequence_application, // TODO: grammar tests for this
    ),

    sequence: $ => seq('|', repeat(seq($.bar, token.immediate('|')))),
    bar: $ => repeat1($._beat),
    _beat: $ => choice($.hit, $.pause),
    hit: _ => token.immediate(/[\p{Ll}\p{Nd}]/u),
    pause: _ => token.immediate(' '),
    seq_mix: $ => seq('Seq', '{', repeat(seq($._expression, ',')), '}'),

    instrument: $ => seq('Inst', '{', repeat(seq($.instrument_key, ',')), '}'),
    instrument_key: $ => seq($.key, '=>', choice($.file, $.sine)),
    key: _ => token(/[\p{Ll}\p{Nd}]/u),
    file: $ => seq('file(', $.file_path, ')'),
    file_path: _ => token(/[a-zA-Z0-9_./-]+/),
    sine: $ => seq('sine(', $.frequency, ')'),
    frequency: _ => token(/[0-9]+/),

    sequence_application: $ => prec.left(1, seq($._expression, '!', $._expression)),
  }
});
