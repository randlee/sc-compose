# Phase af: hot-fix for the sc-error trial findings

A team tried sc-error 0.2.0 at `1394ff79` before the 1.11.0 release. They found one fault that must be fixed before publishing
and several smaller ones. The full review is in [PR 1330](https://github.com/randlee/sc-compose/pull/1330) (comments 8076563715
and 8076596734). The decision record is ADR-0029 D11, items 7 and 8.

The complete change is built and tested on `scratch/phase-af-trial-fixes` at `39287be048c5d83f5d172df19545c9d9c677260c`.
Three beads merge it: the main change, a test from the wave review, and a fix from the final review.

## Fixed

| Finding | Cause | Change |
|---|---|---|
| JSON and schema disagree: `from_code` can write no hints, and the schema demands one | Nothing compared the writer with the schema | `hints` can be empty in the schema |
| A row with an empty hint writes `[""]` | The row hint was added without a check for empty text | Every empty hint is left out, whether it comes from the row, from its values or from `with_hint` |
| A value that only programs need, such as a status, must be shown in the text | Every parameter had to be in the message or the hint | `#[detail]` before a typed parameter: stored, in the details and in `Name::of`, never in the text |
| `#[derive(Eq, Hash)]` on an enum with `kind` does not compile | All attributes were copied to the kind enum, which has its own derives | The kind enum takes only documentation, `non_exhaustive` and `allow` |
| A class named like a constructor gives a compiler error about generated code | The clash check looked at the code name only | Error at the code name, with the remedy |
| An `enum` line after the rows, or `///` on a row, gives an unhelpful message | They were read as code names | The message says what to write instead |
| Gaps in the guide | | Guide and README corrected |

The wider tests found more, also fixed:

- A class named `ROW`, `error`, `code` or `wire`, or with the name of a parameter, did not compile, because a class is a constant
  and the generated code used those names for its own items and variables.
- A class named `ALL`, `CLASSES` or `CATALOG` gave a compiler error about generated code; it is now a clear message.
- A parameter `r#type` could not be used as `{type}`, and its details key was `r#type`.
- With an enum, a row whose parameter has the name of its code, such as `SLOT(slot: usize)`, did not compile. The final review
  found it. The generated variable now gets another name.
- A code such as `SELF_`, whose variant would be the keyword `Self`, now gives a clear message.

## Why the tests missed the main fault

Every way to build an error was tested, but only one hand-picked document, which had a hint, was checked against the schema.
Two tests even expected `[""]`. Now `error_documents.rs` builds an error in each of 26 ways and compares the results with
`documents.sample.json`, and `test_error_schemas.py` checks every one of those documents against the schema. With the old schema, 16 of
the schema checks fail; with the old writer, the Rust test fails.

`documents.sample.json` replaces `document.sample.json`. The removed Rust test is covered by
`the_sample_documents_are_what_the_library_writes`, the removed Python test by
`test_every_way_to_build_an_error_gives_a_valid_document`. The schema also accepted a faulty error document as a cause; a new
test covers that.

## Replaces an earlier decision

Finding comp-phase-ad.3 (an empty entry in the hints) was declined in phase ad. That decision is replaced by ADR-0029 D11 item 7.
D9 item 2a still applies: every sc-compose code has a hint.

## Not changed

| Request | Reason |
|---|---|
| Name the missing code when `covers` fails | A compile-time assertion has a fixed text; the error already points at the group |
| Make `Field` non-exhaustive | It holds every JSON value, so no variant will be added |
