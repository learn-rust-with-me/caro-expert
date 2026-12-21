# P008 — Windows/Linux packaging and independent verification

Status: P008_PACKAGE_TECHNICAL_PASS / P009_RUNTIME_UAT_PENDING / NO_RELEASE.

## Frozen acceptance and scope

P007.2 technical PASS at dfc26332c9934bc8fd761e3bb1a03fd6e092e85a, CI 49489477219 attempt 1 (2/2 Windows/Linux, 392 test executions each including 11 provider tests). Final evidence parent 6e1682db82fbe16ee6444a1f6f5aab94cb6fe9ce. P008 branch candidate/p008-packaging. All src/ files, Cargo.toml and Cargo.lock must be byte-identical to the tested application tree. Expert remains 12 ply, 1700 ms, one worker. P006.8c deferred by user; no attribution or strength promotion. No merge or release.

P008.1 creates native x86-64 portable candidate archives: Windows MSVC ZIP and Ubuntu 24.04 GNU/Linux tar.gz, not installers. No new Rust dependency or app behavior. Use the Rust packaging tools in `tools/src/bin`, explicit native release target with cargo --locked, exact HEAD and source pin checks. Include app binary, BUILD.json, DEPENDENCIES.json, RUNTIME.txt, QUICKSTART.md, MANIFEST.json and external SHA-256 sidecar. Fixed archive entry metadata reduces avoidable variance; no reproducible binary-build claim. Dependency inventory is Cargo resolved metadata, not a complete notice/SBOM or license clearance. Repo has no root LICENSE; public distribution, signing and release are blocked pending owner decision and complete license/notice review. Internal CI artifacts for authorized testing only. No bundled Ollama/model/installer.

## Acceptance gates

- [x] Exact packaging head ordinary Windows/Linux CI passes, all target tests and locked release build. 
- [x] Two native package jobs pass; verify exact source tree and lock, artifact membership and manifest, archive SHA-256, binary SHA-256, native architecture (PE32+ AMD64 GUI / ELF64 x86-64), permission bits, fresh extraction and rehash.
- [x] Negative verifier regressions for traversal/duplicate/link/missing members, malformed metadata, bad archive digest and wrong architecture pass on both OS.
- [x] Independent Linux review downloads original Actions artifact ZIP bytes for both platforms, compares GitHub SHA-256 and run/head/attempt metadata, rejects unsafe outer paths and verifies both inner packages. Keep both original artifacts and summary. No mixing attempts.
- [x] Native Linux loader dependency report (ldd, readelf version info) has no missing libs on the builder. This is not older distro compatibility. Windows clean-machine DLL closure remains unverified.
- [x] Review and store final exact-head package evidence with original artifact IDs/digests, package and binary hashes, size, architecture and frozen pins. 
- [ ] Actual clean-machine Windows/Linux GUI and real provider UAT, existing performance gates and license/notice clearance remain separate. No release without evidence/authorization.

Workflow .github/workflows/p008-packaging.yml triggers only on packaging candidate changes; ordinary locked CI remains separate. Artifacts are per-attempt (30-day retention). CI verifier extracts only known files, rejects links/duplicates/traversal, checks SHA-256 and headers without launching the GUI. Independent verifier does not import packaging producer. Unit fixtures only exercise rejection paths and are not package/runtime evidence. The CI build produces actual binaries. A real physical launch and interaction is not covered by this phase. Packaging workflow unverified until its exact-head logs and artifacts are reviewed.

## P008.2

Inspect both workflows and all job logs; download exact original artifact ZIPs (two native packages and independent summary), rehash independently and check actual member manifests/binary formats and pinned app source. Fix only evidenced packaging defects; retain failed attempts. Record final technical acceptance only if all package gates pass. Then P009 operator runtime acceptance and distribution/license decision; no automatic release.

## P008.2 first attempt and targeted remediation

Exact source 0b1c6bb2c98f10d7256bc5f917f7152f2d975380; ordinary CI 49494400775 attempt 1 passed 2/2 jobs, 392 tests per OS. Packaging run 49494400889 attempt 1 passed both native package jobs and seven verifier negative regression tests per OS, but independent cross-platform review failed at lock SHA-256 mismatch. [First-attempt evidence](evidence/P008.2-first-attempt-0b1c6bb.md). Both original archives remain immutable. Independently calculated committed LF lock SHA-256 0546ad58300f46e7097843a1b3a897c748b0c93a135f03cfc19ddb38b85e68e0, exact CRLF transformation c12651f01437a3557f45a3b2f882eee710f2ed2f0252c0715d867d533992ad87; these match Linux and Windows recorded raw lock digests respectively. QUICKSTART likewise differs exactly by its 29 line endings. Git tree pins were identical but Git checkout transformed the bytes. Do not weaken the hash gate or retrofit old metadata. Added explicit eol=lf attributes for the pinned app, lock, and quickstart; producer compares every frozen application file and quickstart to raw Git blob bytes before building, rechecks app source after build and metadata, embeds per-file SHA-256 and exact lock digest. Independent verifier compares raw Git objects and checks dependency identities against frozen lock, not review-host checkout bytes. Added actual Git regression for autocrlf and rejection of a modified CRLF working file. Require complete new exact-head CI and both new packages plus independent review. No cherry-picking attempt 1 artifacts. Runtime and distribution/license clearance remain pending. P009 only after full package technical acceptance (now satisfied below).

## P008.2b final acceptance

Exact `53dbe31517e7b5b7e60859946e7fe6a073b27f91`; CI 49496358034 and packaging 49496358146, both attempt 1, 5/5 jobs PASS. 392 Rust tests per OS, 8 verifier tests per OS including Git EOL. Independently downloaded and hashed all three new original ZIPs; checked both inner archives, 10 manifest entries, 491 dependency memberships, native architecture, canonical Git source and lock digests, and fresh extraction. No mixing previous artifacts. [Final evidence](evidence/P008.2b-final-53dbe315.md) and [machine-readable evidence](evidence/p008-53dbe315/technical.json). Technical package acceptance PASS, physical GUI and real-provider UAT, Windows DLL closure, performance measurements and license clearance pending. P009 may proceed on a separate tooling branch. No app or lock changes; no release.
