# JACQUES generic skill distribution fixture

This is a repository-local fixture contract for hosts that consume standalone
skill folders rather than a Codex plugin. Its source is the checked-in plugin
skill tree, which must match the canonical repository skills byte-for-byte.

`scripts/validate-plugin-distribution-fixture.mjs` creates an isolated,
temporary fixture-host workspace from that source, then proves discovery and
capability resolution with the compiled JACQUES CLI. It does not inspect or write
any user, host, marketplace, network, or external configuration.
