# ADR-0002: licence

Status: accepted, 2026-12

## Decision

- The project is open source, under **MIT-0**: anybody may use it for anything, without credit. It can be combined
  with LGPL code.
- No GPL code goes in without the maintainers' explicit agreement.
- Code ported from libbluray, which is LGPL 2.1 or later, keeps its notices and stays in a place of its own, so that
  the boundary can be checked.
- Dependencies are permissive.
- The default fonts are a free set that ships with the code: Liberation, under the SIL Open Font License.

## Constraints

- Decrypted discs only. No AACS, no BD+, nothing that circumvents protection.
- The BD-ROM specification is not public. Sources are the public GEM, MHP, HAVi and JSR documents and the behaviour of
  libbluray.
