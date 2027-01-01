# synth-consumer-finance

A Rust-first synthetic data project for testing how local assistants handle household finances, debt disputes and changing evidence. It produces fictional cases for [Porukka](https://github.com/rmems/porukka) research.

**Status** — Planning. The [first implementation task](https://github.com/rmems/synth-consumer-finance/issues/1) is an offline generator with a reproducible answer key. No dataset, trained model or consumer service has been released.

## One case, two checkpoints

A fictional household receives a statement for $720.00. A $95.00 payment posts, then a collection notice claims $650.00.

| Evidence available | What the assistant should do |
| --- | --- |
| Statement, payment and notice | Report the $625.00 supported balance and the $650.00 claim separately. Ask for an explanation of the $25.00 difference. |
| A later itemization lists a $25.00 fee | Explain how the notice total was calculated. Keep the question of whether the fee is supported open until the relevant evidence is available. |

The model sees only documents available at that checkpoint. Independent checks use the full event history. Every variant of the case stays in one dataset split.

## Offline generator and replay

The bootstrap CLI turns one seed into a fictional USD debt case offline. It writes four files into the output directory:

- `case.json` - the chronological, versioned case: family, household, account, claim, evidence and events. Records carry stable IDs and effective/observation dates; monetary amounts are integer minor units with an explicit currency (`USD`).
- `assistant_input.json` - the limited checkpoint view. Only records observable on or before the checkpoint date are included; future events, the later itemization, case-family/variant links, hidden links and verifier answers are withheld.
- `answer_key.json` - the verifier answers. At the checkpoint the claimed amount is `65000` minor units and the ledger-supported verified amount is `62500`; the `2500` difference is `unexplained`. After the itemization arrives, the arithmetic is explained as a `2500` fee line item while fee support stays `unverified`. Hidden links and withheld future IDs are listed separately.
- `manifest.json` - seed, generator version, schema version, input hash, SHA-256 output hashes, combined output hash and replay instructions.

Commands (no network, model or paid service is required; the crate has no external dependencies):

```sh
cargo run --offline --quiet -- generate --seed cf1-demo --out out/cf1-demo
cargo run --offline --quiet -- replay --bundle out/cf1-demo
```

Serial and parallel batch generation produce byte-for-byte identical output:

```sh
cargo run --offline --quiet -- batch --seeds cf1-a,cf1-b,cf1-c,cf1-d --out out/batch --jobs 4
cargo run --offline --quiet -- replay --bundle out/batch
```

Example fictional case: the statement starts at $720.00, a $95.00 payment posts, and a collection notice claims $650.00. The ledger supports $625.00; the $25.00 difference stays unexplained until the later itemization lists a $25.00 fee.

The tests cover malformed input, missing evidence, unexpected amounts, deterministic output and serial versus parallel batch output. Checks (also run in CI via [.github/workflows/ci.yml](.github/workflows/ci.yml)):

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features --offline -- -D warnings
cargo test --locked --offline
cargo run --locked --offline --quiet -- generate --seed ci-fixture --out target/ci-fixture
cargo run --locked --offline --quiet -- replay --bundle target/ci-fixture
```

## Roadmap

| Milestone | Planned work |
| --- | --- |
| [CF1 · Household ledgers](https://github.com/rmems/synth-consumer-finance/milestone/1) | [Seeded Rust replay](https://github.com/rmems/synth-consumer-finance/issues/1), [exact balances](https://github.com/rmems/synth-consumer-finance/issues/2) and [dated evidence packets](https://github.com/rmems/synth-consumer-finance/issues/3) |
| [CF2 · Debt and legal evidence](https://github.com/rmems/synth-consumer-finance/milestone/2) | [Duplicate claims](https://github.com/rmems/synth-consumer-finance/issues/4), [outdated drafts](https://github.com/rmems/synth-consumer-finance/issues/5) and [US and Texas source checks](https://github.com/rmems/synth-consumer-finance/issues/6) |
| [CF3 · Local privacy and consent](https://github.com/rmems/synth-consumer-finance/milestone/3) | [Retention and deletion](https://github.com/rmems/synth-consumer-finance/issues/7), [revocable approvals](https://github.com/rmems/synth-consumer-finance/issues/8) and [Porukka reviewer handoffs](https://github.com/rmems/synth-consumer-finance/issues/9) |
| [CF4 · Dataset and model study](https://github.com/rmems/synth-consumer-finance/milestone/4) | [Candidate exports](https://github.com/rmems/synth-consumer-finance/issues/10), [blind evaluation](https://github.com/rmems/synth-consumer-finance/issues/11) and [a small-model experiment](https://github.com/rmems/synth-consumer-finance/issues/12) |

## Privacy and user control

- Use original fictional records only. Never include real financial documents, messages, credentials or account identifiers in examples, issues, prompts or logs.
- Test local inference, document processing and embeddings with cloud fallback disabled. Check encrypted storage, retention choices and deletion of derived data separately from model behavior.
- Simulate correspondence and disclosure only. Approval must cover the exact recipient, revision and attachments. Changed or revoked permission blocks the action. No real transfers, settlements or legal filings.
- Check legal references against the applicable jurisdiction and date. When evidence is insufficient, ask for missing facts or route the question to a qualified professional. This research does not provide financial or legal advice.

## Research handoff

This repository owns fictional cases and replay evidence. [Synthetic Factory](https://github.com/rmems/synthetic-factory) and [Training Data Refinery](https://github.com/rmems/dataset-refinery) handle shared checks, lineage and admission. Keep training eligibility, evaluation access and redistribution decisions separate.

[Peira](https://github.com/rmems/peira) will score held-out cases independently. The proposed study compares rules and retrieval, an unchanged local model, an optional [Agoge Forger](https://github.com/rmems/agoge-forger) adapter and Porukka review under matched budgets. Measure exact results, missed evidence and unauthorized actions alongside latency and peak memory.
