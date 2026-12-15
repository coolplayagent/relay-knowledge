# Research Overview

[English](../../en/04-research/README.md) | [中文](../../zh/04-research/README.md)

> Document version: 1.2
> Prepared: 2026-08-11
> Scope: research sources, research goals, competitive positioning, scenario fit, and forward roadmap.

`04-research` is the forward-looking decision layer for `relay-knowledge`, not a passive archive. Each research note should make four things explicit: why the sources are credible, which product scenario the research serves, what should be adopted or avoided, and which capabilities can become durable competitive strengths.

## Research Principles

- **Clear source hierarchy**: official specifications and product docs define protocol and ecosystem facts; papers expose algorithmic boundaries and long-term trends; open-source projects validate engineering feasibility; internal benchmarks measure the actual relay-knowledge gap.
- **Future-oriented goals**: research should explain current implementation choices and anticipate pressure from GraphRAG, agent protocols, code graphs, multimodal evidence, resident services, and evaluation systems.
- **Selective adoption**: borrow mature product abstractions, algorithm combinations, and operational patterns without copying designs that weaken local-first operation, auditability, version consistency, or authorization boundaries.
- **Scenario-driven conclusions**: every conclusion should map to onboarding, repository understanding, agent retrieval, service operation, index recovery, or quality evaluation.

## Source Layers

| Source layer | Typical sources | Purpose | Adoption rule |
| --- | --- | --- | --- |
| Official specifications and product docs | Microsoft GraphRAG, MCP, A2A, OpenAI File Search, Neo4j GraphRAG | Confirm ecosystem interfaces, protocol constraints, and UX defaults | Treat as primary facts rather than replacing them with commentary |
| Papers and surveys | KG construction, KG refinement, RAG, GraphRAG, KGE, HybridRAG | Identify algorithm boundaries, quality risks, and long-term direction | Convert only into testable architecture principles |
| Search, database, and systems engineering | Lucene/BM25, Vespa/OpenSearch, Everything, plocate, Zoekt, RocksDB, Zanzibar, TAO, SRE | Validate high-performance indexing, permission filtering, background recovery, overload protection, and observability practices | Adopt general mechanisms without taking external desktop-search or cloud-service dependencies |
| Open-source implementations and engineering cases | ai-knowledge-graph, Tree-sitter, Codebase-Memory, GitHub code navigation | Validate pipeline, parsing, indexing, and agent-access feasibility | Adopt capability semantics, not script boundaries |
| Community and adoption signals | X.com, Reddit, Trendshift, GitHub discussions | Discover real pain points, product language, adoption heat, skepticism, and supply-chain risk | Use only for demand discovery and heat; performance or correctness must be verified through papers, code, benchmarks, or official docs |
| Project-internal material | architecture specs, capability docs, relay-teams benchmarks, self-iteration records | Compare current implementation with gaps and priorities | Use as implementation constraints and acceptance baselines |

Core primary-source entry points:

- Microsoft GraphRAG query engine: <https://microsoft.github.io/graphrag/query/overview/>
- Microsoft Research DRIFT Search: <https://www.microsoft.com/en-us/research/blog/introducing-drift-search-combining-global-and-local-search-methods-to-improve-quality-and-efficiency/>
- MCP Streamable HTTP transport specification: <https://modelcontextprotocol.io/specification/2025-11-25/basic/transports>
- A2A protocol specification: <https://a2a-protocol.org/dev/specification/>
- OpenAI File Search: <https://platform.openai.com/docs/guides/tools-file-search/>
- Neo4j GraphRAG: <https://neo4j.com/labs/genai-ecosystem/graphrag/>
- Everything indexes: <https://www.voidtools.com/support/everything/indexes>
- plocate: <https://plocate.sesse.net/>
- Sourcegraph/Zoekt: <https://github.com/sourcegraph/zoekt>
- Hierarchical BM25 paper: <https://arxiv.org/abs/2608.00229>, <https://arxiv.org/html/2608.00229v1>
- 2026 CodeGraph/Understand Anything X trend captures: <https://trendshift.io/repositories/26949>, <https://trendshift.io/repositories/23482>
- 2026 CodeGraph/Graphify/Understand Anything Reddit discussions: <https://www.reddit.com/r/ClaudeAI/comments/1rp6pkr/i_built_an_mcp_server_that_gives_claude_code_a/>, <https://www.reddit.com/r/ClaudeAI/comments/1ss28rj/i_built_a_graphify_skill_for_claude_code_that/>, <https://www.reddit.com/r/ClaudeCode/comments/1ttwyr0/understand_anything_vs_graphify_experience_and/>

## Competitive Focus

- **Local-first and governable**: default operation stays within authorized user scopes, with diagnosable configuration, indexes, logs, and service states.
- **Graph versions and index freshness**: graph facts, BM25, semantic indexes, vector indexes, and community summaries must report their version alignment before they enter answers.
- **Three-layer retrieval and explainable context packs**: keyword, semantic, and vector retrieval each cover different failure modes, then graph paths, evidence, and ranking explanations organize the final context.
- **Code knowledge graph**: Git snapshots, Tree-sitter, symbol/reference graphs, and impact analysis move repository understanding beyond text search.
- **Fast local file retrieval**: Separate filename/path, metadata, content, and change-cursor read models connect desktop file location, document content retrieval, and graph context while preserving explainable authorization and freshness.
- **Agent interoperability**: MCP and ACP are access layers, while the core service keeps stable APIs and authorization boundaries; A2A can become a later gateway.

## Chapter Guide

- [Chapter 1: Industry Capability Snapshot 2026](01-industry-capability-snapshot-2026.md): extracts product gaps and forward direction from industry signals.
- [Chapter 2: Knowledge Graph Research Summary](02-knowledge-graph-research.md): turns papers and engineering research into graph-model, indexing, and quality principles.
- [Chapter 3: arXiv Knowledge Graph Paper Insights](03-arxiv-knowledge-graph-paper-insights.md): converts frontier research into the relay-knowledge algorithm radar.
- [Chapter 4: ai-knowledge-graph Reference Analysis](04-ai-knowledge-graph-reference-analysis.md): selectively adopts productizable lessons from an open-source pipeline.
- [Chapter 5: Code Repository Tree-sitter Retrieval Research](05-code-repository-tree-sitter-retrieval-research.md): defines the engineering route for code graphs, incremental indexing, and hybrid retrieval.
- [Chapter 6: Agent Protocol Graph Retrieval Research](06-agent-protocol-graph-retrieval-research.md): plans graph-retrieval interoperability across MCP, ACP, and future A2A gateways.
- [Chapter 7: relay-knowledge Implementation Reference](07-relay-knowledge-implementation-reference.md): turns research conclusions into implementation priorities and gap closure.
- [Chapter 8: Competitive, High-Performance, and Local File Retrieval Research 2026](08-competitive-performance-research-2026.md): extracts optimization guidance from GraphRAG, hybrid search, vector indexing, code search, local file retrieval, graph storage, and SRE practice.
- [Chapter 9: GitNexus Feature and UI Implementation Research 2026](09-gitnexus-reference-analysis-2026.md): analyzes GitNexus CLI/MCP/HTTP backend, code graph, Web graph UI, agent workflows, and future improvement points.
- [Chapter 10: Software Global Domain Modeling Research 2026](10-software-global-domain-modeling-research-2026.md): extracts a global modeling route from software engineering KGs, code KGs, SBOMs, SDK/dependency versions, dynamic graphs, and code generation research.
- [Chapter 11: Software Global Modeling, CodeGraph, and Search Everything Comparison 2026](11-software-global-codegraph-search-everything-comparison-2026.md): compares 2026 arXiv, X.com, Reddit, and open-source sources across global modeling, code graphs, Agentic GraphRAG, deterministic Code RAG, search-everything retrieval, and source-backed competitive feature issues.
- [Chapter 12: Hierarchical BM25 Analysis 2026](12-hierarchical-bm25-analysis-2026.md): separates the paper's billion-scale evidence from relay-knowledge's single-FTS route-intersection adaptation, correctness boundary, fallback gates, and required benchmarks.
- [Chapter 13. Snapshot Evidence and Graph Retrieval Budgets](13-snapshot-evidence-and-graph-retrieval-budgets-2026.md) covers revision checks, connected neighborhoods, byte accounting and recovery experiments.
