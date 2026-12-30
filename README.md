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
