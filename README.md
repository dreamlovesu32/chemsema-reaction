# chemcore-reaction

ChemCore plugin for turning chemical documents into structured reaction data.
It reads ChemDraw objects directly from PPTX/OLE containers, or accepts CDX,
CDXML and CCJS inputs, then emits the stable `chemcore.reaction-batch.v1`
protocol.

The repository owns the complete reaction import domain: file decoding, page
objects, molecule molblocks, text/structure layout, tables, condition parsing,
matcher 1-4 semantics, carry-over pages, result parsing, diagnostics, and final
`chemcore.reaction-record.v1` drafts. ChemCore remains the chemical document
kernel. Database applications such as ChemRecords consume the final record DTO
and own only identity mapping and persistence transactions.

```bash
cargo run -- parse input.cdx --out reaction.json --pretty
cargo run -- parse input.cdxml --pretty
cargo run -- parse input.ccjs --pretty
cargo run --release -- parse notebook.pptx --out reaction.json
```

## ChemCore plugin installation

Build and package on Linux/WSL:

```bash
cargo build --release
scripts/package-linux-plugin.sh --version 0.1.0
```

Extract the archive and run `install.sh`. The installer requires an existing
ChemCore CLI installation and installs into:

```text
<chemcore-prefix>/plugins/chemcore-reaction/
  plugin.json
  bin/chemcore-reaction
  uninstall.sh
```

No additional PATH entry is created. Consumers discover the executable through
the ChemCore prefix. Set `CHEMCORE_HOME` or pass `--chemcore-prefix` when the
CLI is not discoverable on `PATH`.

During development this repository links the neighboring ChemCore checkout at
`../chemcore/crates/chemcore-engine`.
