# Vocabulary provenance

The MIT licence for Alpha's core does not replace the terms of the
third-party vocabulary. Keep the [original notices](licenses/) with the
word lists and derived vocabulary data when redistributing them.

Alpha's initial English lexicon merges these four redistributable sources. These are spelling lists, not a curated database of meanings; overlap between sources is expected.

| Source | Normalized unique spellings | New spellings in merge order |
|---|---:|---:|
| SCOWL / Debian Hunspell en_US | 76,226 | 76,226 |
| CMU Pronouncing Dictionary | 117,493 | 81,457 |
| ENABLE1 | 172,823 | 94,753 |
| Letterpress via an-array-of-english-words | 274,937 | 94,114 |
| **Merged** | **346,550** | **346,550** |

The 26 text shards occupy 3,388,955 bytes. They contain one uppercase A–Z spelling on each line. Case variants are intentionally identical. Inflected forms supplied by the sources are retained; the Hunspell affix rules are not expanded. Apostrophes, hyphens, accents, numerals and multi-word expressions are excluded rather than conflated with other spellings. CMU's pronunciation-alternate suffixes are removed. The merge preserves proper names and rare words, so the list is not an assertion that every entry is a contemporary English common word.

## Source references and notices

- SCOWL / Hunspell en_US: Debian's installed `/usr/share/hunspell/en_US.dic` (SCOWL-derived, permissive with attribution). [SCOWL](http://wordlist.sourceforge.net/). The complete Debian copyright and upstream notices are preserved in [SCOWL.txt](licenses/SCOWL.txt).
- CMU: [cmusphinx/cmudict](https://github.com/cmusphinx/cmudict), `cmudict.dict`. [Copyright and redistribution notice](licenses/CMU.txt).
- ENABLE1: [dolph/dictionary](https://github.com/dolph/dictionary/blob/master/enable1.txt), sourced from the ENABLE public-domain word list by Alan Beale and M. Cooper. See [original ENABLE notice](https://sources.debian.org/src/scowl/6-2/r/enable/README/) and the ENABLE section in [SCOWL.txt](licenses/SCOWL.txt). The ENABLE source remains public domain.
- Letterpress: [words/an-array-of-english-words](https://github.com/words/an-array-of-english-words/blob/master/index.json), derived from [lorenbrichter/Words](https://github.com/lorenbrichter/Words). [MIT notice](licenses/Array.txt) and [CC0 notice](licenses/Letterpress.txt).

All exact raw input Git blob digests and counts are in [stats.json](stats.json). The Python one-time normalization script checks these digests and reproducibly creates the shards; Python is not part of Alpha's compiler or runtime. This repository includes the merged spellings instead of keeping redundant copies of each source. Third-party rights and notices are retained; no exclusivity is claimed over imported words.

## Rebuild

Provide the exact raw source files corresponding to the blob IDs in stats.json:

```sh
python tools/prepare_dictionary.py --scowl /path/en_US.dic --cmu /path/cmudict.dict --enable /path/enable1.txt --letterpress /path/index.json
cargo run --release -- dictionary build dictionary/words words.abv
cargo run --release -- dictionary verify words.abv
```

The precomputed index `words.abv` is included alongside the shards and occupies 2,741,761 bytes. The Rust index is portable and dependency-free. Its format is documented in the [language specification](../docs/specification.md). For runtime command lookup, a separate small semantic index maps only recognized keyword identities to their computational categories. Changes to the compiler's keyword set do not require rebuilding this spelling index.
