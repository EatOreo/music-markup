/// <reference types="tree-sitter-cli/dsl" />

// tree-sitter generate && tree-sitter test
export default grammar({
  name: "muke",

  extras: ($) => [
    /\s/,
    $._comment,
  ],

  rules: {
    source_file: $ => optional($._term),

    _comment: _ =>
      token(
        seq("//", /.*/),
      ),

    _term: $ => choice(
      $.sequence,
      $.seq_mix,
      $.instrument,
      $.sequence_application,
      $.file,
      $.sine,
      $.float,
      $.ext_application,
    ),

    sequence: $ => seq('|', repeat(seq($.bar, token.immediate('|')))),
    bar: $ => repeat1($._beat),
    _beat: $ => choice($.hit, $.pause, $.sustain),
    hit: _ => token.immediate(/[\p{Ll}\p{Nd}]/u),
    pause: _ => token.immediate(' '),
    sustain: _ => token.immediate('_'),
    seq_mix: $ => seq('Seq', '{', repeat(seq($._term, ',')), '}'),

    instrument: $ => seq('Inst', '{', repeat(seq($.instrument_key, ',')), '}'),
    instrument_key: $ => seq($.key, '=>', $._term),
    key: _ => token(/[\p{Ll}\p{Nd}]/u),

    file: $ => seq('file', token.immediate('('), $.file_path, ')'),
    file_path: _ => token(/[a-zA-Z0-9_./-]+/),
    sine: $ => seq('sine', token.immediate('('), $._term, ')'),

    float: _ => token(/-?[0-9]+(\.[0-9]+)?/),

    sequence_application: $ => prec.left(1, seq($._term, '!', $._term)),

    ext_application: $ => seq($._term, token.immediate('.'), $.ext_name, token.immediate('('), optional($.args), token(')')),
    ext_name: _ => choice('amplify', 'skip_secs', 'reverb'),
    args: $ => seq($._term, repeat(seq(',', $._term)))
  }
});
