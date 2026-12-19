# Reference documentation

These links guide implementation. The kit itself needs no external connection. Check the current documentation before pinning a toolchain, schema or API. Keep dependencies and observations reproducible.

## Coding assistant discovery

- [Codex repository instructions](https://developers.openai.com/codex/guides/agents-md/) and [project skills](https://developers.openai.com/codex/skills/).
- [Antigravity rules](https://antigravity.google/docs/rules/) and [skill locations](https://antigravity.google/docs/skills/).
- [Claude Code project memory and imports](https://code.claude.com/docs/en/memory) and [skills](https://code.claude.com/docs/en/skills).
- [Agent Skills specification](https://agentskills.io/specification).

## Dependency evidence

- [npm lockfile documentation](https://docs.npmjs.com/cli/v11/configuring-npm/package-lock-json/) and [npm explain](https://docs.npmjs.com/cli/v11/commands/npm-explain/). Compare with saved output from trusted examples only.
- [OSV API](https://google.github.io/osv.dev/api/), [batch response and pagination](https://google.github.io/osv.dev/post-v1-querybatch/), [advisory detail](https://google.github.io/osv.dev/get-v1-vulns/), [data downloads](https://google.github.io/osv.dev/data/) and [OSV schema](https://ossf.github.io/osv-schema/).
- [CISA KEV data](https://github.com/cisagov/kev-data), [FIRST EPSS interpretation](https://www.first.org/epss/) and [data formats](https://www.first.org/epss/data.html).
- [Advisory used in the isolated demo](https://github.com/advisories/GHSA-35jh-r3h4-6jhm). Use its npm lodash entry. Its patched version is specific to this advisory.
- [CycloneDX](https://cyclonedx.org/specification/overview/) and [SARIF](https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html). Pin the schema version in tests.

## Platform and providers

- [Tauri 2 distribution](https://v2.tauri.app/distribute/), [Debian](https://v2.tauri.app/distribute/debian/), [AppImage](https://v2.tauri.app/distribute/appimage/), [Windows](https://v2.tauri.app/distribute/windows-installer/) and [DMG](https://v2.tauri.app/distribute/dmg/).
- [VS Code Workspace Trust](https://code.visualstudio.com/api/extension-guides/workspace-trust), [secret storage](https://code.visualstudio.com/api/extension-capabilities/common-capabilities), [VSIX packaging](https://code.visualstudio.com/api/working-with-extensions/publishing-extension) and [Cursor distribution discussion](https://forum.cursor.com/t/extension-marketplace-changes-transition-to-openvsx/109138).
- [OpenAI Responses](https://developers.openai.com/api/reference/resources/responses/methods/create), [Anthropic Messages](https://platform.claude.com/docs/en/api/http/messages), [DeepSeek](https://api-docs.deepseek.com/), [Gemini](https://ai.google.dev/gemini-api/docs), [OpenRouter](https://openrouter.ai/docs), [Ollama](https://docs.ollama.com/) and [LM Studio](https://lmstudio.ai/docs).
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/) and [accessible tree patterns](https://www.w3.org/WAI/ARIA/apg/patterns/treeview/).
