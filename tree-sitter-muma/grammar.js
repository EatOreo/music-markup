/**
 * @file markup language for music compositions
 * @author Lukas Hjelmstrand
 * @license MIT
 */

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

// tree-sitter generate && tree-sitter test
export default grammar({
  name: "muma",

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
    
    _term: $ => choice($._term_body, seq("(", $._term_body, ")")),

    _term_body: $ => choice(
      $.sequence,
      $.seq_mix,
      $.instrument,
      $.sequence_application,
      $.float,
      $.file_path,
      $.ext_application,
      $.function_application,
      $.plus_op,
      $.mult_op,
    ),

    sequence: $ => seq('[', repeat(seq($.bar, token.immediate('|'))), $.bar, ']'),
    // sequence: $ => seq('[', repeat(seq($.bar, token.immediate('|'), optional(seq(token.immediate('>'), '>|')))), $.bar, ']'),
    bar: $ => repeat1($._beat),
    _beat: $ => choice($.hit, $.pause, $.sustain),
    hit: _ => token.immediate(/[a-z0-9]/),
    pause: _ => token.immediate(' '),
    sustain: _ => token.immediate('_'),
    seq_mix: $ => seq('Seq', '{', repeat(seq($._term, optional(','))), '}'),

    instrument: $ => seq('Inst', '{', repeat(seq($.instrument_key, optional(','))), '}'),
    instrument_key: $ => seq($.key, '=>', $._term),
    key: _ => /[a-z0-9]/,

    float: _ => /-?[0-9]+(\.[0-9]+)?/,
    file_path: $ => seq('@', $.file_path_str), // TODO: this doesnt accepts paths with spaces, maybe change syntax to: file"..."
    file_path_str: _ => token.immediate(/[a-zA-Z0-9_./-]+/),

    sequence_application: $ => prec.left(1, seq($._term, '!', $._term)),

    ext_application: $ => seq($._term, '.', $.ext_name, token.immediate('('), optional($.function_args), ')'),
    ext_name: _ => token.immediate(/[a-z_][a-z0-9_]*/),

    function_args: $ => seq($._term, repeat(seq(',', $._term))),

    function_application: $ => seq($.function_name, token.immediate('('), optional($.function_args), ')'),
    function_name: _ => /[a-z_][a-z0-9_]*/,

    plus_op: $ => prec.left(4, seq($._term, '+', $._term)),
    mult_op: $ => prec.left(5, seq($._term, '*', $._term)),
  }
});