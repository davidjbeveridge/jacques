# JACQUES adapter API

`jacques-adapter-api` is the external surface-adapter protocol contract. It provides deterministic JSON-serializable descriptor, negotiation, request, response, result, and error types plus pure semantic validation.

The protocol has no shell-command, argument, environment, arbitrary-JSON, absolute-path, or traversal-capable field. `establish_session`, `validate_session_request`, and `validate_session_response` form the pure host boundary: they bind messages to one negotiated revision and constrain every operation input and result path to the descriptor's read/write roots. They do not perform I/O; a future `jacques-adapter-host` will own stdio process lifecycle.

`discoveryStatus` intentionally makes no conformance claim. Only a separate conformance suite with execution evidence may attest the §14.3 baseline.

Schemas live at `schemas/jacques-adapter-descriptor.schema.json` and `schemas/jacques-adapter-message.schema.json`. The portable descriptor fixture is `fixtures/minimal/adapter-descriptor.yaml`.
