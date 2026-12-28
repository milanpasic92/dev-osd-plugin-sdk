# Manifest schema

`schema/plugin.schema.json` is a verbatim copy of the canonical manifest schema from the DevOsd
core repository:

- Canonical copy: <https://github.com/milanpasic92/dev-osd/blob/main/spec/plugin.schema.json>
- Canonical contract: <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md>

Do not edit the copy here independently. If the canonical schema changes in the core repository,
update this file to match it at the same commit. The `cargo devosd` CLI embeds and validates
against this copy.
