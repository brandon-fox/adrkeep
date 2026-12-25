# Changelog

## [0.1.3](https://github.com/brandon-fox/adrkeep/compare/v0.1.2...v0.1.3) (2026-12-25)


### Bug Fixes

* repair contributor setup and stop quoting audit rule ranges ([#211](https://github.com/brandon-fox/adrkeep/issues/211)) ([33c57cc](https://github.com/brandon-fox/adrkeep/commit/33c57cc3121ef66acb3268423f36bbbdbbddc110))

## [0.1.2](https://github.com/brandon-fox/adrkeep/compare/v0.1.1...v0.1.2) (2026-12-15)


### Features

* **agents:** Claude Code plugin and Gemini CLI extension ([#195](https://github.com/brandon-fox/adrkeep/issues/195)) ([2762663](https://github.com/brandon-fox/adrkeep/commit/2762663ccb0305b7e06ec7a83de30aaf74d07a31))
* **init:** wire Gemini CLI and Claude Code in init --agents ([#192](https://github.com/brandon-fox/adrkeep/issues/192)) ([df1ff53](https://github.com/brandon-fox/adrkeep/commit/df1ff53f06d61bc64769286c9fdd26b3a83d9d65))

## [0.1.1](https://github.com/brandon-fox/adrkeep/compare/v0.1.0...v0.1.1) (2026-12-14)


### Features

* **agents:** ADR skill pack for init --agents ([#174](https://github.com/brandon-fox/adrkeep/issues/174)) ([cbc741b](https://github.com/brandon-fox/adrkeep/commit/cbc741bbe5fa8a275062944f0537edde820aaf01))
* **audit:** ADR014 template drift and ADR015 empty required sections ([#129](https://github.com/brandon-fox/adrkeep/issues/129)) ([#189](https://github.com/brandon-fox/adrkeep/issues/189)) ([f5464c5](https://github.com/brandon-fox/adrkeep/commit/f5464c59476ffc08fe03c242553c07bd1dc70076))
* **cli:** capabilities reports each command's ADR-0008 tier ([#171](https://github.com/brandon-fox/adrkeep/issues/171)) ([dd699b8](https://github.com/brandon-fox/adrkeep/commit/dd699b8854132f4aef4523d98bee6d9e393be506))
* **cli:** inspect --impact shows what a decision governs ([#181](https://github.com/brandon-fox/adrkeep/issues/181)) ([6d3ef85](https://github.com/brandon-fox/adrkeep/commit/6d3ef85fedc25b4b310a125c6437a96c7c6a23f7))
* **core:** axiomatic init and template changes as ADRs ([#128](https://github.com/brandon-fox/adrkeep/issues/128)) ([#188](https://github.com/brandon-fox/adrkeep/issues/188)) ([89feba3](https://github.com/brandon-fox/adrkeep/commit/89feba3138c3af8c8478515fd240f43c484a1a04))
* **core:** context shows what each active decision superseded ([#187](https://github.com/brandon-fox/adrkeep/issues/187)) ([2b876ed](https://github.com/brandon-fox/adrkeep/commit/2b876ed605898b307037c5bdc6249a56205ec080))
* **core:** decision lineage graph as data and Mermaid ([#178](https://github.com/brandon-fox/adrkeep/issues/178)) ([e7e7cc1](https://github.com/brandon-fox/adrkeep/commit/e7e7cc1c58b22bacc235592a49004cbb6577236b))
* **core:** status-styled, size-scoped lineage graph in index --mermaid ([#180](https://github.com/brandon-fox/adrkeep/issues/180)) ([7bb27c4](https://github.com/brandon-fox/adrkeep/commit/7bb27c4ffbce75154c7d13ed94ce6e9e7964edf6))
* **packaging:** Homebrew tap formula, winget manifest and mise install docs ([#177](https://github.com/brandon-fox/adrkeep/issues/177)) ([48f3af6](https://github.com/brandon-fox/adrkeep/commit/48f3af671f9d7a57df95f2aaed43c9bd286a8efb))
* **skills:** Gherkin issue to OpenSpec change and pending test ([#113](https://github.com/brandon-fox/adrkeep/issues/113)) ([e5fd7ad](https://github.com/brandon-fox/adrkeep/commit/e5fd7adb02a6806f8753f9bc8ea6c3eac4794e60))
* **templates:** MADR 2/3/4 archetypes and init --template ([#172](https://github.com/brandon-fox/adrkeep/issues/172)) ([8c18dcb](https://github.com/brandon-fox/adrkeep/commit/8c18dcbcd7893b560993bc90d006a26803a6a532))


### Bug Fixes

* **audit:** a superseded record must name its successor ([#184](https://github.com/brandon-fox/adrkeep/issues/184)) ([badaf44](https://github.com/brandon-fox/adrkeep/commit/badaf442f824f1511c373c8558aa9555e2fb60dd)), closes [#119](https://github.com/brandon-fox/adrkeep/issues/119)
* **audit:** ADR010 sees affects globs under dot-directories ([#164](https://github.com/brandon-fox/adrkeep/issues/164)) ([c034365](https://github.com/brandon-fox/adrkeep/commit/c0343658fe4693333cbedc9f9d1e1d0add004825)), closes [#95](https://github.com/brandon-fox/adrkeep/issues/95)
* **audit:** flag in-place edits to accepted ADRs against --base (ADR013) ([#186](https://github.com/brandon-fox/adrkeep/issues/186)) ([f185ce0](https://github.com/brandon-fox/adrkeep/commit/f185ce0c97f5381571276636a0437eab4583fbf4)), closes [#119](https://github.com/brandon-fox/adrkeep/issues/119)
* **audit:** flag index.md that no longer matches the records (ADR012) ([#185](https://github.com/brandon-fox/adrkeep/issues/185)) ([049aa82](https://github.com/brandon-fox/adrkeep/commit/049aa82c02066b6e2b0feca122d2c0fd2997b69d)), closes [#119](https://github.com/brandon-fox/adrkeep/issues/119)
* **cli:** accept pyadr global options (-n, -q, -v, --ansi, --no-ansi) ([73b2766](https://github.com/brandon-fox/adrkeep/commit/73b27665bae66e6b9a42236bebbbfb25c1e88410))
* **cli:** accept pyadr global options (-n, -q, -v, --ansi, --no-ansi) ([62bf3cd](https://github.com/brandon-fox/adrkeep/commit/62bf3cd69f674d3896716770a48324b002a79d2c))
* **cli:** commit only literal ADR paths ([#161](https://github.com/brandon-fox/adrkeep/issues/161)) ([930c5e0](https://github.com/brandon-fox/adrkeep/commit/930c5e0a7db692a2f02e08c5c5d5fa6454cb2dc0)), closes [#77](https://github.com/brandon-fox/adrkeep/issues/77)
* **cli:** find the repository root from a subfolder ([#156](https://github.com/brandon-fox/adrkeep/issues/156)) ([c59b8d8](https://github.com/brandon-fox/adrkeep/commit/c59b8d8091c1e9979640006f3407aaae0af047c2)), closes [#105](https://github.com/brandon-fox/adrkeep/issues/105)
* **cli:** parse global options after helper title words ([ca5d256](https://github.com/brandon-fox/adrkeep/commit/ca5d25693af92b56ee90bf6182b165f44f974752))
* **cli:** propose --branch uses the real default branch when main is absent ([#166](https://github.com/brandon-fox/adrkeep/issues/166)) ([206a4d2](https://github.com/brandon-fox/adrkeep/commit/206a4d2fcee8ddd07bcce1045b608cf3828d8fa9)), closes [#57](https://github.com/brandon-fox/adrkeep/issues/57)
* **compat:** accept MADR 2 one-sided superseded by like pyadr ([#159](https://github.com/brandon-fox/adrkeep/issues/159)) ([6d37a78](https://github.com/brandon-fox/adrkeep/commit/6d37a78e9cdd2e8d10d1d86349458aaa47b7c723)), closes [#78](https://github.com/brandon-fox/adrkeep/issues/78)
* **core:** context fails closed when ADR IDs collide ([#170](https://github.com/brandon-fox/adrkeep/issues/170)) ([4751f69](https://github.com/brandon-fox/adrkeep/commit/4751f69f761b12f6a9c542afa1ffca0f91144091))
* **core:** honest audit gate for sequential ids and a missing records_dir ([#155](https://github.com/brandon-fox/adrkeep/issues/155)) ([c97702a](https://github.com/brandon-fox/adrkeep/commit/c97702a89764946b214ae47e3dad5a1fa7e2e6ae)), closes [#146](https://github.com/brandon-fox/adrkeep/issues/146) [#104](https://github.com/brandon-fox/adrkeep/issues/104)
* **core:** keep file modes, refuse read-only files, serialize ID allocation ([#160](https://github.com/brandon-fox/adrkeep/issues/160)) ([a94a7cc](https://github.com/brandon-fox/adrkeep/commit/a94a7cc734101395e0895d36c031de017c0956c0)), closes [#75](https://github.com/brandon-fox/adrkeep/issues/75) [#76](https://github.com/brandon-fox/adrkeep/issues/76)
* **core:** let --records-dir override an unsafe stored records_dir; refuse dangling symlinks ([52d3efa](https://github.com/brandon-fox/adrkeep/commit/52d3efa5a17c0410d3ffc13ca19552055f76096f))
* **core:** numbered H1s, non-Latin titles and helper files in records_dir ([#158](https://github.com/brandon-fox/adrkeep/issues/158)) ([d6639bd](https://github.com/brandon-fox/adrkeep/commit/d6639bd0225d844205fd3af5a7f1b4407e2e2072)), closes [#148](https://github.com/brandon-fox/adrkeep/issues/148) [#149](https://github.com/brandon-fox/adrkeep/issues/149) [#145](https://github.com/brandon-fox/adrkeep/issues/145)
* **core:** parse BOM-prefixed files and MADR 3/4 status spellings ([#157](https://github.com/brandon-fox/adrkeep/issues/157)) ([96a5b18](https://github.com/brandon-fox/adrkeep/commit/96a5b188768ad9f7b3bedf2302eafc5a526cc656)), closes [#80](https://github.com/brandon-fox/adrkeep/issues/80) [#147](https://github.com/brandon-fox/adrkeep/issues/147)
* **core:** re-check records_dir containment right before each write ([#169](https://github.com/brandon-fox/adrkeep/issues/169)) ([ef744b6](https://github.com/brandon-fox/adrkeep/commit/ef744b6512c8121cd18a4ccce9e305de21006f1a)), closes [#85](https://github.com/brandon-fox/adrkeep/issues/85)
* **core:** read git-adr config in worktrees and submodules ([#167](https://github.com/brandon-fox/adrkeep/issues/167)) ([b543a26](https://github.com/brandon-fox/adrkeep/commit/b543a26bca3fcda63e77d4de02b222543bd53780)), closes [#81](https://github.com/brandon-fox/adrkeep/issues/81)
* **core:** refuse oversized or deeply nested YAML frontmatter ([#165](https://github.com/brandon-fox/adrkeep/issues/165)) ([a2d3990](https://github.com/brandon-fox/adrkeep/commit/a2d3990f7aeaf076befea90c02ae1aa85bd044da)), closes [#74](https://github.com/brandon-fox/adrkeep/issues/74)
* **core:** refuse records_dir outside the repository root ([8af798b](https://github.com/brandon-fox/adrkeep/commit/8af798bfe54f2adf320442f2be7e5ce971c02a13))
* **core:** refuse records_dir outside the repository root ([30b0e58](https://github.com/brandon-fox/adrkeep/commit/30b0e58e60fc919f7d5fb27cc90dcb95938adadf)), closes [#72](https://github.com/brandon-fox/adrkeep/issues/72)
* **core:** reject control characters, print ADR text inert, refuse unknown MCP arguments ([#162](https://github.com/brandon-fox/adrkeep/issues/162)) ([5a71298](https://github.com/brandon-fox/adrkeep/commit/5a71298d456783e72e096eb86753ffee9002baaf)), closes [#73](https://github.com/brandon-fox/adrkeep/issues/73)
* **core:** reject dangling records_dir symlinks; validate after CLI overrides ([f8c8616](https://github.com/brandon-fox/adrkeep/commit/f8c86166b323eed3075b28cda085419e9357a78f))
* **core:** repair main after the axiomatic-init and bug-fix merges ([#190](https://github.com/brandon-fox/adrkeep/issues/190)) ([9bf1fdb](https://github.com/brandon-fox/adrkeep/commit/9bf1fdb1bfead6e02a84c375d1f2d05f73291da3))
* **core:** stop sync and v1 writes from losing ADR content; accept XXXX ([c3fb632](https://github.com/brandon-fox/adrkeep/commit/c3fb632714a2256c2a59379cff8ca68ce420d527)), closes [#51](https://github.com/brandon-fox/adrkeep/issues/51) [#52](https://github.com/brandon-fox/adrkeep/issues/52) [#53](https://github.com/brandon-fox/adrkeep/issues/53)
* **core:** wait out a Windows delete-pending lock file instead of failing ([#191](https://github.com/brandon-fox/adrkeep/issues/191)) ([f518770](https://github.com/brandon-fox/adrkeep/commit/f5187700b740d3748b9fb6d720df835805ea998b))
* **docs:** keep the Mermaid lineage graph in the regenerated ADR index ([5f3de4f](https://github.com/brandon-fox/adrkeep/commit/5f3de4fcb944d04965aed5a6b5331645206cb70a))
* **docs:** make README links absolute so they resolve on PyPI ([3e410a9](https://github.com/brandon-fox/adrkeep/commit/3e410a923780fe4ee0b2768959a9e30c8476270c))
* **docs:** make README links absolute so they resolve on PyPI ([8dd776d](https://github.com/brandon-fox/adrkeep/commit/8dd776d482788b4ad2a46aad8f9add1f5107ad74))
* remove lint suppressions and fix the findings instead ([f82d085](https://github.com/brandon-fox/adrkeep/commit/f82d0853876b77803a74415444427d9f76c2ee2d))
* remove lint suppressions and fix the findings instead ([acc5721](https://github.com/brandon-fox/adrkeep/commit/acc57219032023c4d2c76604c1fbfb3a9dba9192))
* **scripts:** check only the repo README; wheel_smoke imports the check for METADATA ([46657e4](https://github.com/brandon-fox/adrkeep/commit/46657e462931d69a715198a94a3111a26f7f0521))
* **scripts:** close code fences per CommonMark so nested examples are not scanned ([671baf9](https://github.com/brandon-fox/adrkeep/commit/671baf9d9dcda9d8afc8813d7bb9a16121f98e1c))
* stop sync and v1 writes losing ADR content, accept XXXX, gate PyPI publish ([e14158b](https://github.com/brandon-fox/adrkeep/commit/e14158baa0a41af065a156256957d6cdfe9b2a67))

## [0.1.0](https://github.com/brandon-fox/adrkeep/compare/v0.1.0...v0.1.0) (2026-12-12)


### Features

* **m0:** initialize SDD/BDD/TDD foundation, Rust multi-bin CLI, and zero-dep maturin wheel ([a512ee5](https://github.com/brandon-fox/adrkeep/commit/a512ee536b162ce05fe322ea8f1f66b310cfacaf))
* **m0:** SDD/BDD/TDD foundation, Rust multi-bin CLI, and zero-dep maturin wheel ([b4e3fb7](https://github.com/brandon-fox/adrkeep/commit/b4e3fb707a7f925896b873af511d48672f3717a8))
* **m1:** dual Format v1/v2 parser, format-preserving atomic writer, and ADR003 ([190b254](https://github.com/brandon-fox/adrkeep/commit/190b254e8db87f8203bc62bea45b1b23a4ae7fab))
* **m1:** implement dual Format v1/v2 parser, format-preserving atomic writer, and ADR003 ([71a1fe6](https://github.com/brandon-fox/adrkeep/commit/71a1fe68ac93f80788f8b870e8a93a5a305418b5))
* **m2:** implement lifecycle state machine, DAG supersede, index renderer, and pyadr/git-adr shims ([3368cfd](https://github.com/brandon-fox/adrkeep/commit/3368cfd9aafdd06e4f65a698f504e31e0e185f05))
* **m2:** lifecycle state machine, DAG supersede, and pyadr/git-adr shims ([5762285](https://github.com/brandon-fox/adrkeep/commit/576228531c8bb4bf3edd3dba4ea70c1d4510d4c6))
* **m3:** 3-tier sandboxed minijinja templates, ADR001-ADR011 audit engine, and SARIF/GitHub reporters ([0adccdc](https://github.com/brandon-fox/adrkeep/commit/0adccdc06fe408f4969613e4416515bdb093bcd1))
* **m3:** implement 3-tier sandboxed minijinja templates, ADR001-ADR011 audit engine, and SARIF/GitHub reporters ([3dd44ac](https://github.com/brandon-fox/adrkeep/commit/3dd44ac289b768cd1c353dc940d9f05cf846c9fa))
* **m4:** implement scoped adr context, full stdio MCP, and init --agents bootstrapper ([3ac1cce](https://github.com/brandon-fox/adrkeep/commit/3ac1cceb82a1c3aec7fc3551dcb5166635bea153))
* **m4:** scoped adr context, full stdio MCP server, and init --agents bootstrapper ([aa775a3](https://github.com/brandon-fox/adrkeep/commit/aa775a365594ffa713195ccc65ab64f75e5ce4fd))
* **release:** add changelog fragments, release gates REL001-REL010, cut tooling and release pipeline ([1db1c17](https://github.com/brandon-fox/adrkeep/commit/1db1c1768c6191ebca5edcb35f1aaafd4c9cb50b))
* **release:** changelog, release gates, cut tooling and release pipeline ([a1f6098](https://github.com/brandon-fox/adrkeep/commit/a1f6098f6a34431e7bc931f2dcdb8711255796b3))
* rename project to adrkeep, drop bare adr binary, and harden CLI/MCP security ([b61461b](https://github.com/brandon-fox/adrkeep/commit/b61461b0992f30e033bb5e5ffd2f7270e7a3fcbd))
* rename project to adrkeep, drop bare adr binary, and harden CLI/MCP security ([c0c5c51](https://github.com/brandon-fox/adrkeep/commit/c0c5c51741ad47b6f215e5de2a3bc56f2f35a7cf))
* **sdd:** adopt OpenSpec living specifications, agent skills, and ADR-0005 ([d11bd3f](https://github.com/brandon-fox/adrkeep/commit/d11bd3f907e9668af60202f2041b895c53f9d7da))
* **sdd:** adopt OpenSpec SDD framework, living capability specs, and ADR-0005 ([8e8611e](https://github.com/brandon-fox/adrkeep/commit/8e8611e83a7b96a8eba9be2b15909a93816d8682))


### Bug Fixes

* **ci,core:** resolve SonarCloud workflow security findings and eliminate code duplication ([a2ce043](https://github.com/brandon-fox/adrkeep/commit/a2ce043e711d90c50c224b51b94e1a454fc83296))
* **core:** compare canonical paths in sync so symlinked repo roots don't lose swapped files ([c5c3652](https://github.com/brandon-fox/adrkeep/commit/c5c3652eb6360a16352db29a162bdb67da4d235e))
* **core:** stop sync and v1/v2 writers from destroying ADR content ([fce1ac6](https://github.com/brandon-fox/adrkeep/commit/fce1ac68cdb78f70c13a1f6f34e1bde5acf7b12c))
* **core:** stop sync and v1/v2 writers from destroying ADR content ([0e80e37](https://github.com/brandon-fox/adrkeep/commit/0e80e37db4be112671bac878682863bb712addf8)), closes [#6](https://github.com/brandon-fox/adrkeep/issues/6)
* **core:** transliterate after NFKD so decomposed letters are mapped ([981fce8](https://github.com/brandon-fox/adrkeep/commit/981fce88d41ed9015671398c0aeb6390b920dda6))
* **core:** transliterate capital sharp S in slugs ([e9d148a](https://github.com/brandon-fox/adrkeep/commit/e9d148a76806e08bd897f77ea344fe835a89a667))
* **core:** transliterate dotless i in slugs ([851a28c](https://github.com/brandon-fox/adrkeep/commit/851a28cea2effe1e435c2acca153c3dc294173e1))
* **core:** transliterate non-decomposing Latin letters in slugs like pyadr ([10f3a5b](https://github.com/brandon-fox/adrkeep/commit/10f3a5b9ac94abad887818a734a1457800f5962b))
* **core:** transliterate ß, ø, ł, æ, œ, đ, þ in slugs like pyadr ([9c00a5d](https://github.com/brandon-fox/adrkeep/commit/9c00a5d8835c583a717d9d0dfb6560baf3e6700c)), closes [#7](https://github.com/brandon-fox/adrkeep/issues/7)
* **deps:** replace unmaintained chrono with jiff ([df10e18](https://github.com/brandon-fox/adrkeep/commit/df10e18af705cf172eaa2c389216a8d2f420a7bb))
* **deps:** replace unmaintained chrono with jiff, version path deps, ignore dev-only humantime advisory ([bd7402b](https://github.com/brandon-fox/adrkeep/commit/bd7402be13e799cec4f4341bad67ee58e807d0c5))
* **env:** enforce HTTPS redirects on curl and use bash [[ ]] tests ([0f4e8ad](https://github.com/brandon-fox/adrkeep/commit/0f4e8adfe959dff07dc835b4c282b7ff90ba6cb0))
* **release:** address PR 34 review findings still present on main ([b6de844](https://github.com/brandon-fox/adrkeep/commit/b6de84441f5fd14cc8e9c52a4b679440de586088))
* **release:** address PR 34 review findings still present on main ([cd4910f](https://github.com/brandon-fox/adrkeep/commit/cd4910f2a036b8b473fdc7dd6e76df8d463139a9))
* **release:** restore local path for the reusable release-verify workflow ([4e6b85b](https://github.com/brandon-fox/adrkeep/commit/4e6b85b9d31aadbc9d4e6c70fed44f3867f5872b))
