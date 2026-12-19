---
name: radar-parse
description: "Implement a dependency parser or repair resolution of aliases, workspaces, hoisting, platform variants and dependency paths."
---

# Parse

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Identify the actual format and its version with representative samples. Write the supported/partial/unsupported table before coding. Preserve package source, reference, workspace, platform, relative location and ecosystem-specific version.
2. Separate installation instances, relationships and normalized query keys. Resolve declared names to precise targets using that format’s rules. Keep unresolved references visible. Never guess a direct edge from file order.
3. Walk from every relevant root with a path-local visited set. Bound displayed paths and count unique nodes independently. Propagate scope per route, including mixed dev/runtime routes.
4. Use offline golden fixtures for nested, shared, aliased, private, missing, cyclic and malformed inputs. Compare with a trusted saved package-manager result where available. Never run it against a user target.

## Evidence to leave

Update docs/SUPPORT.md. Include an expected graph, a negative case, version semantics, origin mapping and a reason for each unsupported mode.
