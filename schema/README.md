# Manifest schema

`schema/plugin.schema.json` is a verbatim copy of the canonical Manifest v2 JSON Schema from the
DevOsd core repository:

- Canonical copy: <https://github.com/milanpasic92/dev-osd/blob/main/spec/plugin.schema.json>
- Canonical contract: <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md>
- Author guide: <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md>

Do not edit the copy here independently. If the canonical schema changes in the core repository,
update this file to match it at the same commit (verify the file hashes match). The `cargo devosd`
CLI embeds and validates WASM and web manifests against this copy (draft 2020-12 JSON Schema) plus
host-level ABI 2.0.0 rules (SemVer range compatibility, unique keys/option values, declared secret
keys, select/multiselect default membership). ABI v1 manifests and legacy `refreshSeconds` are
rejected.
